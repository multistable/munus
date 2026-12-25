// SPDX-License-Identifier: Apache-2.0
//! Each refusal of a call is a problem whose status is its line's: of its route, its method, its
//! space and its form; the plane's, carrying its reason and its rule; and what the machine took to
//! no answer, as it says it, never saying that nothing changed of an act.

use machine::{Acted, Case, Failed, Heard, Refuses, Worded};
use wire::{Open, Problem, Reason, Refusal, Text};

use crate::routes::{ACT, PULL, READ, a_seat, answering};
use crate::scripted::Scripted;
use crate::served::{Answer, Call, QUICK, Served};

/// The status of `answer` and the reason of its problem, which says that same status.
fn refused(answer: &Answer) -> (u16, Open<Reason>) {
    (answer.status, answer.problem().refusal().reason().clone())
}

/// A call is refused by its route, its method, its space and its form, each a problem of its own
/// status, and the machine is asked nothing.
///
/// Scenario: a server over a machine that answers every call. Ana, with the token: posts to a
/// path no route has, of version 1 and of another; `GET`s `acts`; posts to `readyz`; posts a read
/// to a space not served; posts an act that is no JSON, one that is not an act, and one made as
/// `plane`; and posts a read that does not say what it is made as.
///
/// Expected behavior:
/// - the two paths are answered 404 `unknown_route`, each echoing its path;
/// - the `GET` is answered 405 `wrong_method`, echoing `GET`, with `Allow: POST`; the post to
///   `readyz` 405, with `Allow: GET`;
/// - the space is answered 404 `unknown_space`, echoing `elsewhere`;
/// - the four bodies are answered 400 `malformed`, each saying what the reader said: that the
///   read is made as a seat or `owner`, among them;
/// - the machine is asked nothing.
#[test]
fn a_call_is_refused_by_its_route_method_space_and_form_each_a_problem_of_its_status() {
    let served = Served::start(answering(a_seat()), QUICK);
    let calls = [
        served.call("POST", "/v1/spaces/dev/posts", ACT),
        served.call("POST", "/v2/spaces/dev/acts", ACT),
        served.call("GET", "/v1/spaces/dev/acts", ""),
        served.call("POST", "/readyz", ""),
        served.call("POST", "/v1/spaces/elsewhere/reads", READ),
        served.post("acts", "{"),
        served.post("acts", READ),
        served.post(
            "acts",
            &ACT.replace(r#"{"seat":"agent/ana"}"#, r#""plane""#),
        ),
        served.post("reads", r#"{"of":{"task":"t1"}}"#),
    ];

    let answers: Vec<Answer> = calls.iter().map(Call::send).collect();

    let known = |reason| Open::Known(reason);
    let refusals: Vec<_> = answers.iter().map(refused).collect();
    assert_eq!(
        refusals,
        [
            (404, known(Reason::UnknownRoute)),
            (404, known(Reason::UnknownRoute)),
            (405, known(Reason::WrongMethod)),
            (405, known(Reason::WrongMethod)),
            (404, known(Reason::UnknownSpace)),
            (400, known(Reason::Malformed)),
            (400, known(Reason::Malformed)),
            (400, known(Reason::Malformed)),
            (400, known(Reason::Malformed)),
        ]
    );
    let detail = |at: usize, key: &str| answers[at].problem().refusal().details()[key].clone();
    assert_eq!(detail(0, "path"), "/v1/spaces/dev/posts");
    assert_eq!(detail(1, "path"), "/v2/spaces/dev/acts");
    assert_eq!(detail(2, "method"), "GET");
    assert_eq!(
        (answers[2].header("allow"), answers[3].header("allow")),
        (Some("POST"), Some("GET"))
    );
    assert_eq!(detail(4, "space"), "elsewhere");
    let said = detail(8, "said");
    assert!(
        said.as_str().unwrap().contains("missing field `as`"),
        "{said}"
    );
    assert_eq!(served.machine.asked(), []);
}

/// A pull and a cursor made as the owner are refused at the door, before the machine is asked: a
/// signal is made as an agent's seat, and the scope's owner holds none.
///
/// Scenario: a server over a machine that answers every call. Ana, with the token, posts to
/// `signals` a pull and a cursor, each made as `"owner"`, as a client of the wire could write
/// them.
///
/// Expected behavior:
/// - each is answered 400 `malformed`, saying that a signal is never made as `"owner"`, since
///   only a runtime at an agent's seat signals;
/// - the machine is asked nothing.
#[test]
fn a_pull_and_a_cursor_made_as_the_owner_are_refused_at_the_door() {
    let served = Served::start(answering(a_seat()), QUICK);
    let signals = [
        r#"{"pull":{"as":"owner","turn":"u1","tasks":["t1"]}}"#,
        r#"{"cursor":{"as":"owner","task":"t1"}}"#,
    ];

    let answers: Vec<Answer> = (signals.iter())
        .map(|signal| served.post("signals", signal).send())
        .collect();

    for answer in &answers {
        assert_eq!(refused(answer), (400, Open::Known(Reason::Malformed)));
        let said = answer.problem().refusal().details()["said"].clone();
        assert!(
            said.as_str()
                .unwrap()
                .contains(r#"never as `"owner"`: only a runtime at an agent's seat signals"#),
            "{said}"
        );
    }
    assert_eq!(served.machine.asked(), []);
}

/// The plane's refusal of an act or a signal is answered 409, carrying its reason and its rule.
///
/// Scenario: a server over a machine that refuses an act by the limit for a pair, and a signal as
/// naming a turn that has ended. Ana posts the act, and the pull.
///
/// Expected behavior:
/// - the act is answered 409, its problem exactly the refusal `pair` at 409 with the rule
///   `limit for a pair`;
/// - the pull is answered 409, its problem `turn_ended` with no rule.
#[test]
fn the_plane_s_refusal_is_answered_409_with_its_reason_and_rule() {
    let rule = Text::new("limit for a pair").unwrap();
    let machine = Scripted::answering(
        Ok(Acted::Refused {
            refusal: Refusal::pair(),
            rule: Some(rule.clone()),
        }),
        Ok(Heard::Refused {
            refusal: Refusal::turn_ended(),
            rule: None,
        }),
        Ok(a_seat()),
    );
    let served = Served::start(machine, QUICK);

    let act = served.post("acts", ACT).send();
    let pull = served.post("signals", PULL).send();

    let expected = Problem::new(Refusal::pair(), 409, Some(rule)).unwrap();
    assert_eq!((act.status, act.problem()), (409, expected));
    assert_eq!(refused(&pull), (409, Open::Known(Reason::TurnEnded)));
    assert!(pull.problem().rule().is_none());
}

/// What the machine has not built is answered 501 `not_built` in its own words, and nothing more,
/// for an act as for a pull, a read and a wait.
///
/// Scenario: a server over a machine that stops every call as not built, naming a capacity. Ana
/// posts an act, a pull, a read and a wait.
///
/// Expected behavior:
/// - each is answered 501, byte for byte the problem `not_built` at 501 whose one detail, `stop`,
///   is the machine's words, its message and fix the registry's, and no word of its own that says
///   that nothing changed;
/// - the machine is asked each of the four.
#[test]
fn what_the_machine_has_not_built_is_answered_501_in_its_own_words_and_nothing_more() {
    let stop = "the machine reads no act from the wire that names a capacity";
    let served = Served::start(Scripted::failing(&Failed::NotBuilt(stop.to_owned())), QUICK);

    let answers = [
        ("acts", ACT),
        ("signals", PULL),
        ("reads", READ),
        ("waits", READ),
    ]
    .map(|(route, body)| served.post(route, body).send());

    let problem = Problem::new(Refusal::not_built(&Text::new(stop).unwrap()), 501, None).unwrap();
    let expected = serde_json::to_string(&problem).unwrap();
    for answer in &answers {
        assert_eq!(
            (answer.status, &answer.body),
            (501, &expected),
            "{answer:?}"
        );
        assert_eq!(answer.problem(), problem);
    }
    assert_eq!(served.machine.asked().len(), 4);
}

/// A check that refuses, where the act it stopped does not word it yet, is answered as what the
/// plane has not built is, 501 `not_built` in the stop's own words, whatever its case.
///
/// Scenario: for each case of a check that refuses (no task, set or message where an act names
/// one, or a fact no message is about; a value in another form than its field's; an act made as
/// `owner` where only a seat may make it), worded as not built, a server over a machine that stops
/// every call at it. Ana posts an act and a read to each.
///
/// Expected behavior:
/// - each is answered 501, byte for byte the problem `not_built` at 501 whose one detail, `stop`,
///   is the machine's words.
#[test]
fn a_refusal_the_plane_has_not_built_is_answered_501_not_built_in_its_own_words() {
    let stop = "a seat in `as` is written `<role>/<key>`, which `ana` is not";
    let problem = Problem::new(Refusal::not_built(&Text::new(stop).unwrap()), 501, None).unwrap();
    let expected = serde_json::to_string(&problem).unwrap();
    let refuses = |case| Failed::Refuses(Refuses::new(case, stop.to_owned()));
    for failed in [
        refuses(Case::Task),
        refuses(Case::Set),
        refuses(Case::Message),
        refuses(Case::Thread),
        refuses(Case::Form),
        refuses(Case::Owner),
    ] {
        let served = Served::start(Scripted::failing(&failed), QUICK);

        let answers =
            [("acts", ACT), ("reads", READ)].map(|(route, body)| served.post(route, body).send());

        for answer in &answers {
            assert_eq!(
                (answer.status, &answer.body),
                (501, &expected),
                "{failed:?}"
            );
        }
    }
}

/// A check that refuses, worded by the registry's reason for the act it stopped, is answered as the
/// plane's refusal of that reason is, 409, with its registered message and no detail, carrying no
/// word of the check; one worded `malformed` is answered 400 `malformed`, whose `said` is the
/// check's words, which say where to correct the call.
///
/// Scenario: a server over a machine that stops ana's act at a check, worded in turn `not_holder`,
/// `not_custodian`, `not_owed` and `no_such_fact`, each in the words "an act on a task that does
/// not exist"; and one in the case of a form, worded `malformed`, in the words "a seat in `as` is
/// written `<role>/<key>`, which `ana` is not". Ana posts the act to each.
///
/// Expected behavior:
/// - each of the four is answered 409, byte for byte the plane's refusal of its reason, by no
///   guard: code `refused`, the registry's message, no detail, and no word of the check;
/// - the form is answered 400, byte for byte the problem `malformed` whose `said` is the check's
///   words.
#[test]
fn a_check_that_refuses_worded_by_a_reason_is_answered_as_the_plane_s_refusal() {
    let missed = "an act on a task that does not exist";
    let form = "a seat in `as` is written `<role>/<key>`, which `ana` is not";
    let worded = |case, words: &str, worded| {
        Failed::Refuses(Refuses {
            case,
            words: words.to_owned(),
            worded,
        })
    };
    let reasons = [
        Refusal::not_holder(),
        Refusal::not_custodian(),
        Refusal::not_owed(),
        Refusal::no_such_fact(),
    ];
    let mut cases: Vec<(Failed, Problem)> = (reasons.into_iter())
        .map(|refusal| {
            let problem = Problem::new(refusal.clone(), 409, None).unwrap();
            (
                worded(Case::Task, missed, Worded::Refused(Box::new(refusal))),
                problem,
            )
        })
        .collect();
    let said = Problem::new(Refusal::malformed(&Text::new(form).unwrap()), 400, None).unwrap();
    cases.push((worded(Case::Form, form, Worded::Malformed), said));

    for (failed, problem) in cases {
        let served = Served::start(Scripted::failing(&failed), QUICK);

        let answer = served.post("acts", ACT).send();

        let refusal = problem.refusal();
        assert_eq!(
            (answer.status, &answer.body),
            (problem.status(), &serde_json::to_string(&problem).unwrap()),
            "{failed:?}"
        );
        if let Open::Known(reason) = refusal.reason() {
            assert_eq!(refusal.message(), reason.message(), "{failed:?}");
        }
        if problem.status() == 409 {
            assert_eq!(refusal.code(), wire::Code::Refused, "{failed:?}");
            assert!(refusal.details().is_empty(), "{failed:?}");
            assert!(!answer.body.contains(missed), "{failed:?}");
        }
    }
}

/// A store put back under the running machine is answered 503 `unavailable`, exactly as
/// registered, carrying no word of what the machine says of it.
///
/// Scenario: a server over a machine that finds its store put back at every call, in words that
/// name both eras. Ana posts an act, a pull, a read and a wait.
///
/// Expected behavior:
/// - each is answered 503, byte for byte the problem `unavailable` at 503, with no detail and no
///   word of the eras.
#[test]
fn a_store_put_back_under_the_machine_is_answered_503_unavailable() {
    let words = "the store reads at the era 5, and the anchor holds the era 0";
    let served = Served::start(Scripted::failing(&Failed::PutBack(words.to_owned())), QUICK);

    let answers = [
        ("acts", ACT),
        ("signals", PULL),
        ("reads", READ),
        ("waits", READ),
    ]
    .map(|(route, body)| served.post(route, body).send());

    let problem = Problem::new(Refusal::unavailable(), 503, None).unwrap();
    let expected = serde_json::to_string(&problem).unwrap();
    for answer in &answers {
        assert_eq!(
            (answer.status, &answer.body),
            (503, &expected),
            "{answer:?}"
        );
    }
}

/// A fault of the machine is answered 500 `internal_error`, carrying no word of the fault.
///
/// Scenario: a server over a machine that answers every call with a fault whose words hold a
/// secret. Ana posts an act, a pull and a read.
///
/// Expected behavior:
/// - each is answered 500, its problem `internal_error` with no detail;
/// - no answer holds the fault's words.
#[test]
fn a_fault_is_answered_500_with_no_word_of_it() {
    let words = "a secret of the fault";
    let served = Served::start(Scripted::failing(&Failed::Fault(words.to_owned())), QUICK);

    let answers = [("acts", ACT), ("signals", PULL), ("reads", READ)]
        .map(|(route, body)| served.post(route, body).send());

    for answer in &answers {
        assert_eq!(refused(answer), (500, Open::Known(Reason::InternalError)));
        assert!(answer.problem().refusal().details().is_empty());
        assert!(!answer.body.contains(words), "{answer:?}");
    }
}
