// SPDX-License-Identifier: Apache-2.0
//! A body that holds a field the server does not know is refused, whatever its route and however
//! deep the field, and the machine is not asked it; what is free, and a member that a later version
//! added, is not looked into, and goes to the machine as it came.

use std::sync::Arc;

use munus_api_http::{Clock, HeldClock};
use serde_json::Value;
use wire::{Open, Reason};

use crate::routes::{a_seat, answering};
use crate::served::{Answer, QUICK, Served};

/// The time the server's clock is held at.
const HELD_AT: u64 = 100;

/// The path of each route of the space.
const ACTS: &str = "/v1/spaces/dev/acts";
const SIGNALS: &str = "/v1/spaces/dev/signals";
const READS: &str = "/v1/spaces/dev/reads";
const WAITS: &str = "/v1/spaces/dev/waits?seconds=0";

/// The wire's lines of an act, a signal, a read and a move of the clock as a later version writes
/// them, each with the line this version writes back.
const LATER: [(&str, &str); 4] = [
    (
        ACTS,
        include_str!("../../../../../../wire/fixtures/act/newer.json"),
    ),
    (
        SIGNALS,
        include_str!("../../../../../../wire/fixtures/signal/newer.json"),
    ),
    (
        READS,
        include_str!("../../../../../../wire/fixtures/read/newer.json"),
    ),
    (
        "/v1/clock",
        include_str!("../../../../../../wire/fixtures/advance/newer.json"),
    ),
];

/// A line that a later version wrote: the path it is posted to, the line, and the line this version
/// writes back, which holds none of the fields that version added.
struct Later {
    path: &'static str,
    line: String,
    written_back: String,
}

impl Later {
    /// Every line of [`LATER`].
    fn all() -> Vec<Self> {
        let read = |(path, newer)| {
            let cases: Vec<Value> = serde_json::from_str(newer).unwrap();
            cases.into_iter().map(move |case| Self {
                path,
                line: case["example"].as_str().unwrap().to_owned(),
                written_back: case["written_back"].as_str().unwrap().to_owned(),
            })
        };
        LATER.into_iter().flat_map(read).collect()
    }

    /// Whether `said` begins by naming a field that the later version added to the line.
    fn is_named_by(&self, said: &str) -> bool {
        let named = said.strip_prefix("unknown field `");
        let named = named.and_then(|said| said.split_once('`'));
        named.is_some_and(|(field, _)| {
            let key = format!("\"{field}\":");
            self.line.contains(&key) && !self.written_back.contains(&key)
        })
    }
}

/// A server over a machine that answers every call, and the clock it holds at [`HELD_AT`].
fn served() -> (Served, Arc<HeldClock>) {
    let clock = Arc::new(HeldClock::new(HELD_AT, || ()));
    let on = Clock::Held(Arc::clone(&clock));
    (Served::clocked(answering(a_seat()), QUICK, on), clock)
}

/// The reason of `answer`'s problem, and what the reader said.
fn refused(answer: &Answer) -> (Open<Reason>, String) {
    let problem = answer.problem();
    let said = problem.refusal().details()["said"].as_str().unwrap();
    (problem.refusal().reason().clone(), said.to_owned())
}

/// Every line of the wire's that a later version wrote is refused, naming the field it added.
///
/// Scenario: a server on a held clock, over a machine that answers every call. Ana posts, each to
/// its route, every line of the wire's `newer.json` of an act, a signal, a read and a move of the
/// clock, each of which holds a field that this version does not know.
///
/// Expected behavior:
/// - each is answered 400 `malformed`, whose `said` begins by naming a field that the line holds and the
///   line this version writes back does not;
/// - the machine is asked nothing, and the clock is not moved.
#[test]
fn every_line_a_later_version_wrote_is_refused_naming_the_field_it_added() {
    let (served, clock) = served();
    for later in Later::all() {
        let answer = served.call("POST", later.path, &later.line).send();

        assert_eq!(answer.status, 400, "{}", later.line);
        let (reason, said) = refused(&answer);
        assert_eq!(reason, Open::Known(Reason::Malformed), "{}", later.line);
        assert!(later.is_named_by(&said), "{}: {said}", later.line);
    }

    assert_eq!(served.machine.asked(), []);
    assert_eq!(clock.now(), HELD_AT);
}

/// A field that is not known is refused however deep it stands, on a wait too, and by its name
/// alone, whatever its value; and a body that is not the shape is refused in the reader's words.
///
/// Scenario: a server over a machine that answers every call. Ana posts: an act whose `under`
/// holds `note`; a card whose second skill holds `level`; a wait's read that holds `grade`; an act
/// that holds `note`, a number past what a float holds; and an act that says nothing of what it is
/// made as and holds `note` as well.
///
/// Expected behavior:
/// - each is answered 400 `malformed`: the first four name the field that is not known, and the
///   last says that `as` is missing;
/// - the machine is asked nothing.
#[test]
fn a_field_not_known_is_refused_however_deep_and_whatever_its_value() {
    let (served, _) = served();
    let bodies = [
        (
            ACTS,
            r#"{"id":"a1","act":"attend","as":{"seat":"agent/bo"},"declared":["u1"],"under":{"hold":"r1","note":"mine"}}"#,
            "unknown field `note`",
        ),
        (
            SIGNALS,
            r#"{"card":{"registration":"r1","skills":[{"id":"sums","summary":"Adds."},{"id":"proofs","summary":"Checks.","level":3}]}}"#,
            "unknown field `level`",
        ),
        (
            WAITS,
            r#"{"as":{"seat":"agent/bo"},"of":{"task":"t1"},"grade":"envelope"}"#,
            "unknown field `grade`",
        ),
        (
            ACTS,
            r#"{"note":1e999,"id":"a1","act":"attend","as":{"seat":"agent/bo"},"declared":["u1"]}"#,
            "unknown field `note`",
        ),
        (
            ACTS,
            r#"{"id":"a1","act":"attend","declared":["u1"],"note":"mine"}"#,
            "missing field `as`",
        ),
    ];

    for (path, body, words) in bodies {
        let (reason, said) = refused(&served.call("POST", path, body).send());
        assert_eq!(reason, Open::Known(Reason::Malformed), "{body}");
        assert!(said.starts_with(words), "{body}: {said}");
    }
    assert_eq!(served.machine.asked(), []);
}

/// A `first` that is no whole number from 1 to 100 and an `after` that is no text are refused in
/// the reader's words, which name the field, on a read and on a wait.
///
/// Scenario: a server over a machine that answers every call. Ana posts a read of her seat, and a
/// wait on it, with a `first` of 0, 101, -1, 1.5, the text `100` and null; then with an `after` of 1,
/// null and the empty text; then with a `first` of 1 and of 100.
///
/// Expected behavior:
/// - each of the first nine is answered 400 `malformed`, whose `said` begins with the field's name;
/// - each of the last two is asked of the machine, which is asked no other.
#[test]
fn a_first_that_is_no_number_from_1_to_100_and_an_after_that_is_no_text_are_refused() {
    let (served, _) = served();
    let body =
        |page: &str| format!(r#"{{"as":{{"seat":"agent/bo"}},"of":{{"seat":"agent/bo"}},{page}}}"#);

    for path in [READS, WAITS] {
        for (field, value) in [
            ("first", "0"),
            ("first", "101"),
            ("first", "-1"),
            ("first", "1.5"),
            ("first", r#""100""#),
            ("first", "null"),
            ("after", "1"),
            ("after", "null"),
            ("after", r#""""#),
        ] {
            let page = format!(r#""{field}":{value}"#);
            let (reason, said) = refused(&served.call("POST", path, &body(&page)).send());
            assert_eq!(reason, Open::Known(Reason::Malformed), "{page}");
            assert!(said.starts_with(&format!("`{field}` is")), "{page}: {said}");
        }
        for first in [1, 100] {
            let asked = served.call("POST", path, &body(&format!(r#""first":{first}"#)));
            assert_eq!(asked.send().status, 200);
        }
    }
    assert_eq!(served.machine.asked().len(), 4);
}

/// What an act declares and its content are their author's own, and a member that a later version
/// added is the machine's to answer: neither is looked into, and each is asked of the machine as
/// it came.
///
/// Scenario: a server over a machine that answers every call. Ana posts: a send whose `declared`
/// and content hold objects of keys of her own, a skill's fields and an act's among them; an act of
/// a word this version does not know; an act in a capacity of a key it does not know; a signal, and
/// a read and a wait of a thing, of a key it does not know, each with an object under it; and a
/// rule made as the owner.
///
/// Expected behavior:
/// - each is answered 200;
/// - the machine is asked each, as its body wrote it.
#[test]
fn what_is_free_and_what_a_later_version_added_goes_to_the_machine_as_it_came() {
    let (served, _) = served();
    let bodies = [
        (
            ACTS,
            r#"{"id":"a1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/cy",{"note":{"level":1}}],"content":{"note":"mine","under":{"level":[{"x":1}]}}}"#,
        ),
        (
            ACTS,
            r#"{"id":"a2","act":"a_later_act","as":{"seat":"agent/bo"},"declared":[],"content":null}"#,
        ),
        (
            ACTS,
            r#"{"id":"a3","act":"take","as":{"seat":"agent/bo"},"capacity":{"delegation":{"from":"agent/ana"}},"declared":["lock/r"]}"#,
        ),
        (
            SIGNALS,
            r#"{"heartbeat":{"as":{"seat":"agent/bo"},"hold":"r1","incarnation":"2"}}"#,
        ),
        (
            READS,
            r#"{"as":{"seat":"agent/bo"},"of":{"budget":{"task":"t1","meter":"money"}}}"#,
        ),
        (
            WAITS,
            r#"{"as":{"seat":"agent/bo"},"of":{"budget":{"task":"t1","meter":"money"}}}"#,
        ),
        (
            ACTS,
            r#"{"id":"o1","act":"rule","as":"owner","declared":["agent"]}"#,
        ),
    ];

    let statuses = bodies.map(|(path, body)| served.call("POST", path, body).send().status);

    assert_eq!(statuses, [200; 7]);
    let asked = served.machine.asked().into_iter().map(|asked| asked.value);
    let came = bodies.map(|(path, body)| match path {
        WAITS => format!("{body} for 0"),
        _ => body.to_owned(),
    });
    assert_eq!(asked.collect::<Vec<_>>(), came);
}

/// A field given as `false` or as an empty list, which the wire leaves out where it writes a shape,
/// is a field all the same, and is taken.
///
/// Scenario: a server over a machine that answers every call. Ana posts the wire's lines that say
/// what a writer leaves out: a send whose `wake` is `false`; cards whose `repeat_safe`,
/// `shared_state`, `wakeable` or `arrivals_wake` is `false`, or whose `skills`, `accepts` or
/// `gives` is empty; and cards of one skill whose `tags` or `examples` are empty.
///
/// Expected behavior:
/// - each is answered 200, and the machine is asked each.
#[test]
fn a_field_given_as_false_or_as_an_empty_list_is_taken() {
    let (served, _) = served();
    let no_wake = r#"{"id":"a1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/cy"],"content":"Hello.","wake":false}"#;
    let said = [
        r#""repeat_safe":false"#,
        r#""shared_state":false"#,
        r#""wakeable":false"#,
        r#""arrivals_wake":false"#,
        r#""skills":[]"#,
        r#""accepts":[]"#,
        r#""gives":[]"#,
        r#""skills":[{"id":"sums","summary":"Adds.","tags":[]}]"#,
        r#""skills":[{"id":"sums","summary":"Adds.","examples":[]}]"#,
    ];
    let cards = said.map(|said| format!(r#"{{"card":{{"registration":"r1",{said}}}}}"#));

    let sent = served.call("POST", ACTS, no_wake).send();
    let carded = cards.map(|card| served.call("POST", SIGNALS, &card).send().status);

    assert_eq!((sent.status, carded), (200, [200; 9]));
    assert_eq!(served.machine.asked().len(), 10);
}
