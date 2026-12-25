// SPDX-License-Identifier: Apache-2.0
//! Who calls: the seat a principal acts as, a call that shows no credential, and one that names
//! another host.

use machine::{Case, Failed, Refuses};
use munus_api_a2a::{Callers, Facing, Others};
use wire::Reason;

use crate::edge::{BO, Edge, TOKEN, development, text};
use crate::scripted::Scripted;

/// A principal acts as the seat its host's settings give it, or, in development, a seat under
/// `a2a` at its own name; one with none is refused, the answer naming no setting and the host told
/// who it was.
///
/// Scenario: an edge whose `app:agent:7` is named `client/7`, every other principal acting under
/// `a2a`; called by `app:agent:7`, by `ana` and by a call that states nobody. Then an edge where
/// `app:agent:7` is named and nobody else has a seat, called by each of the first two.
///
/// Expected behavior:
/// - the machine is asked, in order, as `client/7`, `a2a/ana` and `a2a/guest`, each by its
///   principal;
/// - the second edge asks as `client/7`, and answers ana 403, asking nothing, with no word of a
///   setting in its answer and her name told to the host.
#[test]
fn a_principal_acts_as_the_seat_it_is_given() {
    let callers = |others| Callers {
        named: [(text("app:agent:7"), text("client/7"))].into(),
        others,
    };
    let first = Edge::start(
        Scripted::default(),
        Facing {
            callers: callers(Others::Under(text("a2a"))),
            ..development()
        },
    );
    let second = Edge::start(
        Scripted::default(),
        Facing {
            callers: callers(Others::Nobody),
            ..development()
        },
    );
    let read = |edge: &Edge, who: Option<&str>| {
        let call = edge.call("GET", &format!("{BO}/tasks/task-1"));
        match who {
            Some(who) => call.with("munus-principal", who).send(),
            None => call.send(),
        }
    };

    let answers = [Some("app:agent:7"), Some("ana"), None].map(|who| read(&first, who).status());
    let seven = read(&second, Some("app:agent:7")).status();
    let ana = read(&second, Some("ana"));

    let asked = |who: &str, seat: &str| {
        let read = format!(r#"{{"as":{{"seat":"{seat}"}},"of":{{"task":"task-1"}}}}"#);
        (who.to_owned(), read)
    };
    assert_eq!(answers, [404; 3]);
    assert_eq!(
        first.machine.asked(),
        [
            asked("app:agent:7", "client/7"),
            asked("ana", "a2a/ana"),
            asked("guest", "a2a/guest"),
        ]
    );
    assert_eq!((seven, ana.status()), (404, 403));
    assert_eq!(second.machine.asked(), [asked("app:agent:7", "client/7")]);
    assert_eq!(ana.json()["error"]["status"], "PERMISSION_DENIED");
    assert!(!ana.body().contains("callers"), "{ana:?}");
    assert_eq!(second.told(), ["unseated ana"]);
}

/// A call the seam refuses learns nothing of the space it names, as `/v1` answers it: only a caller
/// let in is told that no agent of that space is here, where cards are not anyone's.
///
/// Scenario: an edge that serves `dev`, whose cards are for callers let in; a task and a card read
/// in the space `acme`, which it does not serve, and in `dev`, each with no token and with the
/// token.
///
/// Expected behavior:
/// - with no token, the four are answered alike, 401, the same bytes;
/// - with the token, the two of `acme` are answered 404, as no agent at that path, and the
///   machine is asked of neither.
#[test]
fn a_space_not_served_is_told_only_to_a_caller_let_in() {
    let facing = munus_api_a2a::Facing {
        cards: munus_api_a2a::Cards::LetIn,
        ..development()
    };
    let edge = Edge::start(Scripted::default(), facing);
    let paths = ["/a2a/acme/agent/bo", BO].map(|agent| {
        ["/tasks/task-1", "/.well-known/agent-card.json"].map(|path| format!("{agent}{path}"))
    });

    let unknown: Vec<_> = (paths.iter().flatten())
        .map(|path| edge.call("GET", path).without("authorization").send())
        .collect();
    let asked = edge.machine.asked();
    let elsewhere = paths[0].clone().map(|path| edge.call("GET", &path).send());

    for answer in &unknown {
        assert_eq!(answer, &unknown[0]);
    }
    assert_eq!(unknown[0].status(), 401);
    assert_eq!(elsewhere.map(|answer| answer.status()), [404; 2]);
    assert_eq!((asked, edge.machine.asked()), (Vec::new(), Vec::new()));
}

/// A call that shows no credential learns nothing more, whatever it asks but a card, and one that
/// names another host learns nothing at all.
///
/// Scenario: calls with no token, and with another, that read a task, call JSON-RPC, send, and
/// name a task of another version; then a call with the token that states two principals; then the
/// card and a task, named by the host `evil.example`.
///
/// Expected behavior:
/// - each of the first is answered 401, with `www-authenticate: Bearer`, the same bytes but at the
///   agent's JSON-RPC URL, where the same bytes are a JSON-RPC error with no id, as
///   `application/json`;
/// - the one that states two principals is answered 400, saying so;
/// - each of the last is answered 421;
/// - the machine is asked nothing.
#[test]
fn a_call_with_no_credential_learns_nothing() {
    let edge = Edge::start(Scripted::default(), development());
    let calls = [
        edge.call("GET", &format!("{BO}/tasks/task-1")),
        edge.rpc(BO, "GetTask", &serde_json::json!({ "id": "task-1" })),
        edge.call("POST", &format!("{BO}/message:send")),
        edge.call("GET", &format!("{BO}/tasks/task-1"))
            .with("a2a-version", "0.3"),
    ];

    let refused: Vec<_> = (calls.iter())
        .flat_map(|call| {
            let other = call.clone().with("authorization", "Bearer dev_99");
            [call.clone().without("authorization").send(), other.send()]
        })
        .collect();
    let twice = edge
        .call("GET", &format!("{BO}/tasks/task-1"))
        .with(
            "authorization",
            &format!("Bearer {TOKEN}\r\nmunus-principal: ana\r\nmunus-principal: bo"),
        )
        .send();
    let elsewhere = ["/.well-known/agent-card.json", "/tasks/task-1"].map(|path| {
        edge.call("GET", &format!("{BO}{path}"))
            .with("host", "evil.example")
            .send()
    });

    for (at, answer) in refused.iter().enumerate() {
        let alike = if (2..4).contains(&at) {
            &refused[2]
        } else {
            &refused[0]
        };
        assert_eq!(answer, alike);
    }
    for answer in [&refused[0], &refused[2]] {
        assert_eq!(
            (answer.status(), answer.header("www-authenticate")),
            (401, Some("Bearer"))
        );
    }
    let rpc = refused[2].json();
    assert_eq!(refused[2].header("content-type"), Some("application/json"));
    assert_eq!(
        (&rpc["jsonrpc"], &rpc["id"]),
        (&serde_json::json!("2.0"), &serde_json::Value::Null)
    );
    assert_eq!(twice.status(), 400);
    assert!(twice.body().contains("twice"), "{twice:?}");
    assert_eq!(elsewhere.map(|answer| answer.status()), [421; 2]);
    assert_eq!(edge.machine.asked(), []);
}

/// What the machine took to no answer is answered by what it says: not built in its own words, and a
/// fault with no word of it, its words told to the host.
///
/// Scenario: edges over machines that fail every call, as not built and with a fault; a task read
/// and a card read of each.
///
/// Expected behavior:
/// - the reads are answered 400 and 500, and the cards alike;
/// - the first carries the stop's words, and no answer carries the fault's;
/// - the host is told of the second, twice, and not of the first.
#[test]
fn what_the_machine_fails_is_answered_by_what_it_says() {
    let failures = [
        Failed::NotBuilt("a set is not read".to_owned()),
        Failed::Fault("the seam tore".to_owned()),
    ];

    let came = failures.map(|failed| {
        let edge = Edge::start(Scripted::failing(failed), development());
        let answers = ["/tasks/task-1", "/.well-known/agent-card.json"]
            .map(|path| edge.call("GET", &format!("{BO}{path}")).send());
        (answers, edge.told())
    });

    let statuses = (came.iter()).map(|(answers, _)| answers.clone().map(|answer| answer.status()));
    assert_eq!(statuses.collect::<Vec<_>>(), [[400; 2], [500; 2]]);
    assert!(came[0].0[0].body().contains("a set is not read"));
    assert!(!came[1].0[0].body().contains("the seam tore"));
    assert_eq!(came[0].1, Vec::<String>::new());
    assert_eq!(came[1].1.len(), 2);
    assert!(came[1].1[0].contains("the seam tore"), "{:?}", came[1].1);
}

/// A check that refuses, where the act it stopped does not word it yet, is answered as what the
/// plane has not built is, in the stop's own words, whatever its case, and the host is told
/// nothing of it.
///
/// Scenario: for each case of a check that refuses, worded as not built, an edge over a machine
/// that stops every call at it, in the words `a seat is not written so`; a task read of each.
///
/// Expected behavior:
/// - each read is answered 400, carrying the stop's words, as a stop not built is;
/// - the host is told of none.
#[test]
fn a_refusal_the_plane_has_not_built_is_answered_as_not_built() {
    let words = "a seat is not written so";
    let refuses = |case| Failed::Refuses(Refuses::new(case, words.to_owned()));
    for failed in [
        refuses(Case::Task),
        refuses(Case::Set),
        refuses(Case::Message),
        refuses(Case::Thread),
        refuses(Case::Form),
        refuses(Case::Owner),
    ] {
        let said = format!("{failed:?}");
        let edge = Edge::start(Scripted::failing(failed), development());

        let answer = edge.call("GET", &format!("{BO}/tasks/task-1")).send();

        assert_eq!(answer.status(), 400, "{said}");
        assert!(answer.body().contains(words), "{said}");
        assert_eq!(edge.told(), Vec::<String>::new(), "{said}");
    }
}

/// A store put back under the running machine is answered `unavailable`, exactly as registered,
/// carrying no word of what the machine says of it, and the edge tells the host nothing of it: the
/// machine tells its host itself.
///
/// Scenario: an edge over a machine that finds its store put back at every call, in words that
/// name both eras; a task read and a card read.
///
/// Expected behavior:
/// - each is answered 503, the reason `unavailable` with its registered message and fix;
/// - no answer carries the eras' words, and the host is told nothing.
#[test]
fn a_store_put_back_under_the_machine_is_answered_unavailable() {
    let words = "the store reads at the era 5, and the anchor holds the era 0";
    let edge = Edge::start(
        Scripted::failing(Failed::PutBack(words.to_owned())),
        development(),
    );

    let answers = ["/tasks/task-1", "/.well-known/agent-card.json"]
        .map(|path| edge.call("GET", &format!("{BO}{path}")).send());

    let registered = format!(
        "{} {}",
        Reason::Unavailable.message(),
        Reason::Unavailable.fix()
    );
    for answer in &answers {
        assert_eq!(answer.status(), 503, "{answer:?}");
        assert!(answer.body().contains("\"unavailable\""), "{answer:?}");
        assert!(answer.body().contains(&registered), "{answer:?}");
        assert!(!answer.body().contains(words), "{answer:?}");
    }
    assert_eq!(edge.told(), Vec::<String>::new());
}
