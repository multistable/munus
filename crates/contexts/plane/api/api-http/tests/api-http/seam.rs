// SPDX-License-Identifier: Apache-2.0
//! The identity seam at the edge: what a call presents is handed to the seam whole; the principal
//! the seam names is the one the machine is asked by, and what it asserts the act carries; each refusal of an issuer's token is
//! answered before the route with its status and its check; a wait is held no longer than the
//! credential it came with; and a production server takes any host and says its mode.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use machine::{Check, Identified, Identifying, Identity, Presented, Unidentified};
use munus_api_http::{Clock, Mode};
use wire::{Open, Reason, Waited};

use crate::routes::{ACT, READ, a_seat, answering};
use crate::scripted::{Holds, Scripted as Machine};
use crate::served::{Call, QUICK, Served};

/// An adapter of the seam that answers every call one way, and keeps what each presented.
struct Scripted {
    /// What it answers.
    answer: Result<Identified, Unidentified>,
    /// What each call presented, in order.
    presented: Mutex<Vec<Presented>>,
}

impl Identity for Scripted {
    fn identify<'a>(&'a self, presented: &'a Presented) -> Identifying<'a> {
        self.presented.lock().unwrap().push(presented.clone());
        Box::pin(std::future::ready(self.answer.clone()))
    }
}

/// Returns a server over a machine that answers every call, in `mode`, whose seam answers
/// `answer`, and the seam.
fn served(answer: Result<Identified, Unidentified>, mode: Mode) -> (Served, Arc<Scripted>) {
    served_over(answering(a_seat()), answer, mode)
}

/// Returns a server over `machine`, in `mode`, whose seam answers `answer`, and the seam.
fn served_over(
    machine: Machine,
    answer: Result<Identified, Unidentified>,
    mode: Mode,
) -> (Served, Arc<Scripted>) {
    let seam = Arc::new(Scripted {
        answer,
        presented: Mutex::new(Vec::new()),
    });
    let identity: Arc<dyn Identity> = seam.clone();
    let served = Served::over(machine, QUICK, Clock::System, (identity, mode));
    (served, seam)
}

/// Returns the identity named `principal`, for which nothing is asserted.
fn named(principal: &str) -> Identified {
    Identified {
        principal: principal.to_owned(),
        asserted: BTreeMap::new(),
        lasts: None,
    }
}

/// What the seam asserts for a call is what the machine is asked an act with: the run a token
/// asserts reaches the act it makes, and a read carries none.
///
/// Scenario: a server whose seam names every call `pf:agent:acme/desk/researcher` with `run`
/// asserted as `run-42`; an act of `dev`, then a read.
///
/// Expected behavior:
/// - each is answered 200;
/// - the machine is asked the act by the agent with `run` `run-42`, and the read by the agent with
///   nothing asserted.
#[test]
fn the_run_the_seam_asserts_reaches_the_act() {
    let run = BTreeMap::from([("run".to_owned(), "run-42".to_owned())]);
    let identified = Identified {
        principal: "pf:agent:acme/desk/researcher".to_owned(),
        asserted: run.clone(),
        lasts: None,
    };
    let (served, _) = served(Ok(identified), Mode::Development);

    let answers = [
        served.post("acts", ACT).send(),
        served.post("reads", READ).send(),
    ];

    assert_eq!(answers.map(|answer| answer.status), [200, 200]);
    let asked: Vec<(&str, String, BTreeMap<String, String>)> = (served.machine.asked().into_iter())
        .map(|asked| (asked.call, asked.principal, asked.asserted))
        .collect();
    let agent = "pf:agent:acme/desk/researcher".to_owned();
    assert_eq!(
        asked,
        [
            ("act", agent.clone(), run),
            ("viewed", agent, BTreeMap::new())
        ]
    );
}

/// The principal the seam names is the one the machine is asked by, whatever the call states; and
/// the seam is handed each `authorization` and each stated principal, as they came.
///
/// Scenario: a server whose seam names every call `pl:operator:7`; a read of `dev` that carries the
/// served token and states `ana`, then one carrying two `authorization` headers and stating
/// nothing.
///
/// Expected behavior:
/// - each is answered 200, and the machine is asked each read by `pl:operator:7`;
/// - the seam was presented one `authorization` and `ana`, then two and none.
#[test]
fn the_principal_the_seam_names_is_the_one_the_machine_is_asked_by() {
    let (served, seam) = served(Ok(named("pl:operator:7")), Mode::Development);
    let read = served.post("reads", READ);

    let answers = [
        read.clone().send(),
        read.clone()
            .also("authorization", "Bearer another")
            .without("munus-principal")
            .send(),
    ];

    assert_eq!(answers.map(|answer| answer.status), [200, 200]);
    let principals: Vec<String> = (served.machine.asked().into_iter())
        .map(|asked| asked.principal)
        .collect();
    assert_eq!(principals, ["pl:operator:7", "pl:operator:7"]);
    let presented = seam.presented.lock().unwrap().clone();
    assert_eq!(
        presented.iter().map(Presented::states).collect::<Vec<_>>(),
        [true, false]
    );
    assert_eq!(presented[0].stated(), Ok("ana"));
    assert_eq!(
        format!("{:?}", presented[1]),
        "Presented { authorization: 2, stated: 0 }"
    );
}

/// A token the seam refuses is answered `token_refused`, 401, naming its check, before the route
/// is read; one whose issuer's keys cannot be read `keys_unavailable`, 503, naming the issuer.
///
/// Scenario: a server whose seam refuses every call for its audience, and one whose seam cannot
/// read the keys of `https://platform.example/auth`; each asked an act of `dev`, a read of a space not served,
/// a path no route has, and health.
///
/// Expected behavior:
/// - each call but health of the first is answered 401, `token_refused` of the code
///   `unauthenticated`, its `check` `audience`, with `www-authenticate: Bearer`;
/// - each but health of the second is answered 503, `keys_unavailable` of the code `transient`,
///   its `issuer` `https://platform.example/auth`;
/// - health is answered 200 by each; the machine is asked nothing.
#[test]
fn a_refused_token_is_answered_before_the_route_with_its_check() {
    let cases = [
        (
            Unidentified::Refused(Check::Audience),
            401,
            Reason::TokenRefused,
            ("check", "audience"),
        ),
        (
            Unidentified::Unavailable("https://platform.example/auth".to_owned()),
            503,
            Reason::KeysUnavailable,
            ("issuer", "https://platform.example/auth"),
        ),
    ];

    for (unidentified, status, reason, (key, value)) in cases {
        let (served, _) = served(Err(unidentified), Mode::Development);
        let calls: [Call; 3] = [
            served.post("acts", ACT),
            served.call("POST", "/v1/spaces/elsewhere/reads", READ),
            served.call("POST", "/nowhere", ""),
        ];
        for call in &calls {
            let answer = call.send();
            let problem = answer.problem();
            assert_eq!(answer.status, status, "{answer:?}");
            assert_eq!(problem.refusal().reason(), &Open::Known(reason));
            assert_eq!(problem.refusal().details()[key], value);
            assert_eq!(
                answer.header("www-authenticate"),
                (status == 401).then_some("Bearer")
            );
        }
        assert_eq!(served.call("GET", "/livez", "").send().status, 200);
        assert_eq!(served.machine.asked(), []);
    }
}

/// A production server takes a call naming any host, and says its mode on every answer; a
/// development server refuses it.
///
/// Scenario: a server in production and one in development, each whose seam names every call
/// `pl:operator:7`; each asked a read of `dev` naming the host `munus.example`, and health.
///
/// Expected behavior:
/// - production answers the read 200 and health 200, each with `munus-mode: production`;
/// - development answers the read 421, `foreign_host`, with `munus-mode: development`.
#[test]
fn a_production_server_takes_any_host_and_says_its_mode() {
    let (production, _) = served(Ok(named("pl:operator:7")), Mode::Production);
    let (development, _) = served(Ok(named("pl:operator:7")), Mode::Development);
    let elsewhere = |served: &Served| served.post("reads", READ).with("host", "munus.example");

    let read = elsewhere(&production).send();
    let health = production.call("GET", "/livez", "").send();
    let refused = elsewhere(&development).send();

    assert_eq!((read.status, health.status), (200, 200));
    for answer in [&read, &health] {
        assert_eq!(answer.header("munus-mode"), Some("production"));
    }
    assert_eq!(refused.status, 421);
    assert_eq!(
        refused.problem().refusal().reason(),
        &Open::Known(Reason::ForeignHost)
    );
    assert_eq!(refused.header("munus-mode"), Some("development"));
}

/// A wait is held no longer than its caller's credential: once it stops holding, the wait is
/// answered as it then stands, as a wait of no length on the same read is.
///
/// Scenario: a server over a machine that holds every wait but one of no length, which it answers
/// `nothing` at once, whose seam names every call `ana`, her credential holding for 300 ms more;
/// ana waits sixty seconds on `t1`.
///
/// Expected behavior:
/// - the wait is answered 200, `nothing`, the answer of a wait of no length;
/// - the machine was asked the wait for 60 seconds, then for 0.
#[test]
fn a_wait_is_held_no_longer_than_its_caller_s_credential() {
    let machine = answering(a_seat()).waiting(Ok(Waited::Nothing), Holds::Held);
    let identified = Identified {
        lasts: Some(Duration::from_millis(300)),
        ..named("ana")
    };
    let (served, _) = served_over(machine, Ok(identified), Mode::Development);
    let wait = r#"{"as":{"seat":"agent/ana"},"of":{"task":"t1"}}"#;

    let answered = served
        .call("POST", "/v1/spaces/dev/waits?seconds=60", wait)
        .send();

    assert_eq!(
        (
            answered.status,
            String::from_utf8_lossy(&answered.raw).ends_with(r#"{"waited":"nothing","seen":[]}"#)
        ),
        (200, true),
        "{answered:?}"
    );
    let asked: Vec<String> = (served.machine.asked().into_iter())
        .filter(|asked| asked.call == "waited")
        .map(|asked| {
            asked
                .value
                .rsplit(" for ")
                .next()
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    assert_eq!(asked, ["60", "0"]);
}
