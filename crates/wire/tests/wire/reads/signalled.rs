// SPDX-License-Identifier: Apache-2.0
//! What a signal is answered with, and what a read and a signal are made as: the examples of an answer, the closed forms of `as`, and the compatibility rule on their schemas.

use munus_wire::{AgentSeat, MadeAs, Natural, Read, Seen, Signal, Signalled, Text, Thing};
use serde_json::json;

use crate::derived;
use crate::fixtures::{newer_written_back, refused, written_back, written_by_the_library};
use crate::shapes::shape_breaks;

const SIGNALLED_VALID: &str = include_str!("../../../fixtures/signalled/valid.ndjson");
const SIGNALLED_NEWER: &str = include_str!("../../../fixtures/signalled/newer.json");
const SIGNALLED_INVALID: &str = include_str!("../../../fixtures/signalled/invalid.json");

written_by_the_library!(Signalled);

/// What each pull among `answers` kept, in order.
fn pulls(answers: &[Signalled]) -> Vec<&munus_wire::PullKept> {
    (answers.iter())
        .filter_map(|answer| {
            let Signalled::Pull(kept) = answer else {
                return None;
            };
            Some(kept)
        })
        .collect()
}

/// A task a pull shows names the messages that joined it since it was sent, and one that none joined
/// names none.
///
/// Scenario: the pulls among what every language reads as valid of what a signal is answered with,
/// one of which, in the turn `u2`, shows again a task two messages joined (§4.3, §4.6).
///
/// Expected behavior:
/// - that task names `m2` and `m3`, in the order they joined, and every other task shown none.
#[test]
fn a_task_shown_names_the_messages_that_joined_it() {
    let answers: Vec<Signalled> = written_back(SIGNALLED_VALID).unwrap();

    let joined: Vec<(&str, &str)> = (pulls(&answers).into_iter())
        .flat_map(|kept| kept.shown.iter().map(move |shown| (kept, shown)))
        .flat_map(|(kept, shown)| {
            (shown.joined_messages.iter()).map(move |id| (kept.turn.as_str(), id.as_str()))
        })
        .collect();

    assert_eq!(joined, [("u2", "m2"), ("u2", "m3")]);
}

/// Every valid answer of a signal is written back byte for byte, and each of its forms is there.
///
/// Scenario: what every language reads as valid of what a signal is answered
/// with, one a line: a pull that shows one task, whose message is a `post`; a
/// pull that shows two, in the head's order, one message of no kind; a pull
/// that shows one task whose message says a text, and one whose message says
/// an object, a whole number past 2^53 in it as a string; a pull that shows
/// again a task two messages joined since; a pull that shows
/// nothing; a cursor that leaves the position 4; a cursor where munus holds
/// no position; a heartbeat's answer, which this version does not know; a door
/// as it stands, with the tasks it woke; and two cards as they stand, one
/// that names its registration alone and one that says what its address is
/// for; a cursor that counts for the task `t1`, at a seat shown through 4; and
/// a cursor for what came back that leaves the position 7, and one munus keeps
/// nothing of (§1.3, §4.6, §8.3, §8.4, §12).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the answers are, in order, six pulls', two cursors', the key
///   `heartbeat`, kept with its value, a door's, two cards', a cursor's and
///   two of a cursor for what came back;
/// - the pulls show, in order, `t1`; `t3` and `t1`; `t1`; `t2`; `t1`; and nothing,
///   each in the turn `u1` but the fifth, in `u2`;
/// - the shown messages are said as `agent/ana`, `agent/ana`, `agent/cy`,
///   `agent/ana`, `agent/cy` and `agent/ana`, of the kinds `post`, none,
///   `quote_request`, `post`, none and none;
/// - the first three say nothing, the fourth the text `A quote, please.`,
///   the fifth its object as it came, and the sixth the text `what is 10+1?`.
#[test]
fn every_valid_answer_of_a_signal_is_written_back_byte_for_byte_and_each_form_is_there() {
    let answers: Vec<Signalled> = written_back(SIGNALLED_VALID).unwrap();
    let keys: Vec<&str> = answers
        .iter()
        .map(|answer| match answer {
            Signalled::Pull(_) => Signalled::PULL,
            Signalled::Cursor(_) => Signalled::CURSOR,
            Signalled::News(_) => Signalled::NEWS,
            Signalled::Door(_) => Signalled::DOOR,
            Signalled::Card(_) => Signalled::CARD,
            Signalled::Unknown(key, _) => key.as_str(),
            _ => "an answer that this test does not name",
        })
        .collect();
    let due = [
        &["pull"; 6][..],
        &["cursor"; 2],
        &[
            "heartbeat",
            "door",
            "card",
            "card",
            "cursor",
            "news",
            "news",
        ],
    ]
    .concat();
    assert_eq!(keys, due);
    let pulls = pulls(&answers);
    let turns: Vec<&str> = pulls.iter().map(|kept| kept.turn.as_str()).collect();
    assert_eq!(turns, ["u1", "u1", "u1", "u1", "u2", "u1"]);
    let shown: Vec<Vec<&str>> = pulls
        .iter()
        .map(|kept| kept.shown.iter().map(|shown| shown.task.as_str()).collect())
        .collect();
    let due: [Vec<&str>; 6] = [
        vec!["t1"],
        vec!["t3", "t1"],
        vec!["t1"],
        vec!["t2"],
        vec!["t1"],
        Vec::new(),
    ];
    assert_eq!(shown, due);
    let messages: Vec<(&str, &str)> = pulls
        .iter()
        .flat_map(|kept| &kept.shown)
        .map(|shown| {
            let kind = shown.message.kind.as_ref().map_or("", Text::as_str);
            (shown.message.author.as_str(), kind)
        })
        .collect();
    assert_eq!(
        messages,
        [
            ("agent/ana", "post"),
            ("agent/ana", ""),
            ("agent/cy", "quote_request"),
            ("agent/ana", "post"),
            ("agent/cy", ""),
            ("agent/ana", "")
        ]
    );
    let said: Vec<Option<&serde_json::Value>> = pulls
        .iter()
        .flat_map(|kept| &kept.shown)
        .map(|shown| shown.message.text.as_ref().map(munus_wire::Content::value))
        .collect();
    let object = json!({"lines": ["a", "b"], "count": "9007199254740992", "weight": 1.5});
    let quote = json!("A quote, please.");
    let asked = json!("what is 10+1?");
    assert_eq!(
        said,
        [None, None, None, Some(&quote), Some(&object), Some(&asked)]
    );
}

/// The answer to each kind of cursor says the position it leaves at the seat, where there is one,
/// and that of a cursor for a task the task it counts for.
///
/// Scenario: the cursors' answers among those of the test above: one that leaves the position 4, as
/// a version before wrote it, with no task; one of which munus keeps nothing; one for the task
/// `t1`, at a seat shown through 4; and two for what came back, one that leaves the position 7 and
/// one of which munus keeps nothing (§4.6).
///
/// Expected behavior:
/// - those for a task say 4, none and 4, the last alone naming its task, `t1`;
/// - those for what came back say 7 and none.
#[test]
fn a_cursor_s_answer_says_the_position_it_leaves_and_the_task_it_counts_for() {
    let answers: Vec<Signalled> = written_back(SIGNALLED_VALID).unwrap();

    let shown: Vec<(&str, Option<u64>, Option<&str>)> = answers
        .iter()
        .filter_map(|answer| {
            let at = |kept: &Option<Natural>| kept.as_ref().map(Natural::get);
            if let Signalled::Cursor(kept) = answer {
                let task = kept.task.as_ref().map(Text::as_str);
                Some(("task", at(&kept.kept), task))
            } else if let Signalled::News(kept) = answer {
                Some(("news", at(&kept.kept), None))
            } else {
                None
            }
        })
        .collect();

    assert_eq!(
        shown,
        [
            ("task", Some(4), None),
            ("task", None, None),
            ("task", Some(4), Some("t1")),
            ("news", Some(7), None),
            ("news", None, None)
        ]
    );
}

/// Every answer of a signal that a later version wrote is written back without what it added, and every invalid one is refused in the words its example states.
///
/// Scenario: five answers that carry fields a later version added, a message's
/// time to reply by, a door's, a card's and a cursor's for what came back among them, each with the
/// line that this version writes back, which keeps the message's text; and the answers that every
/// language must refuse, each with `because` and `rust`: among them an object of no key or of two,
/// the text `nothing`, a pull's answer without its turn or its list, a task shown without its id or
/// its message, a message without its author, a position given as a JSON number or as `null`, and a
/// message's text that holds a whole number past 2^53 as a JSON number.
///
/// Expected behavior:
/// - each of the five newer lines differs from its line written back, is read,
///   and is written back as that line, which is itself written back byte for
///   byte;
/// - each of the 16 invalid examples has a `because` that ends with a full
///   stop, and is refused, the reader's words, without the place in the line,
///   being its `rust`.
#[test]
fn every_newer_answer_of_a_signal_is_written_back_and_every_invalid_one_refused() {
    assert_eq!(newer_written_back::<Signalled>(SIGNALLED_NEWER), Ok(5));
    assert_eq!(refused::<Signalled>(SIGNALLED_INVALID), Ok(16));
}

/// A message to a selection is seen with the selection's digest and count in a turn, and with its
/// seats too on a read of the message, and never with one seat it is to.
///
/// Scenario: a pull's answer that shows a task whose message, said as `agent/ana`, is to a
/// selection of two seats, with its digest and count alone; a read's answer of that message, with
/// the two seats in the send's order; and the same read with its count as a JSON number (§4.7;
/// §13, the read `{message}`).
///
/// Expected behavior:
/// - the two answers are read, and written back by the JSON library byte for byte;
/// - the turn's message names no seat it is to and no seat of the selection, its count 2;
/// - the read's lists `agent/cy` then `agent/bo`, under the same digest;
/// - the count as a JSON number is refused, as every number of 64 bits travels as a string.
#[test]
fn a_message_to_a_selection_is_seen_with_its_digest_and_count_and_on_a_read_its_seats() {
    let digest = "sha256:1420e8f95514c557d667a656fdb9ff53cf97449b8cd7f739b24f33dbd36a86a6";
    let pull = format!(
        r#"{{"pull":{{"turn":"u1","shown":[{{"task":"t1","message":{{"author":"agent/ana","selection":{{"digest":"{digest}","count":"2"}}}}}}]}}}}"#
    );
    let read = format!(
        r#"{{"message":{{"author":"agent/ana","selection":{{"digest":"{digest}","count":"2","to":["agent/cy","agent/bo"]}}}}}}"#
    );

    let pulled: Vec<Signalled> = written_back(&pull).unwrap();
    let seen: Vec<Seen> = written_back(&read).unwrap();
    let number = serde_json::from_str::<Seen>(&read.replace(r#""count":"2""#, r#""count":2"#));

    let pulls = pulls(&pulled);
    let message = &pulls[0].shown[0].message;
    let selection = message.selection.as_ref().unwrap();
    assert_eq!((message.to.as_ref(), selection.to.as_ref()), (None, None));
    assert_eq!(
        (selection.digest.as_str(), selection.count.get()),
        (digest, 2)
    );
    let Seen::Message(read) = &seen[0] else {
        panic!("a read of a message is seen as another thing: {seen:?}");
    };
    let listed = read
        .selection
        .as_ref()
        .and_then(|selection| selection.to.as_ref());
    let seats: Vec<&str> = listed.unwrap().iter().map(Text::as_str).collect();
    assert_eq!(
        (read.to.as_ref(), seats),
        (None, vec!["agent/cy", "agent/bo"])
    );
    assert!(number.is_err(), "{number:?}");
}

/// A read is made as a seat or as the scope's owner, as an act is, and a signal as an agent's seat alone.
///
/// Scenario: a read of a seat made as the owner; a read with no `as`; a pull
/// and each kind of cursor made as the owner, and a pull made as `agent/bo`; and the
/// schemas that the types of a read and of a signal derive (§2, §4.6, §8.3).
///
/// Expected behavior:
/// - the owner's read is read as made as the owner, and written back as it came;
/// - the read with no `as` is refused, in words that name the two forms;
/// - the pull and the two cursors made as the owner are each refused, in words that
///   say a signal is never made as the owner, and why;
/// - the pull made as `agent/bo` is read as made as that seat;
/// - the read's `as` is the act's closed choice, `MadeAs`, and is required;
/// - a signal's `as` is an object of the one key `seat`, required, with no other
///   key and no other form.
#[test]
fn a_read_is_made_as_a_seat_or_the_owner_and_a_signal_as_an_agent_s_seat_alone() {
    let owner = r#"{"as":"owner","of":{"seat":"agent/bo"}}"#;
    let read: Read = serde_json::from_str(owner).unwrap();
    assert_eq!(
        read,
        Read::new(MadeAs::Owner, Thing::Seat(Text::new("agent/bo").unwrap()))
    );
    assert_eq!(serde_json::to_string(&read).unwrap(), owner);
    let unsaid = serde_json::from_str::<Read>(r#"{"of":{"task":"t1"}}"#).unwrap_err();
    assert!(
        unsaid
            .to_string()
            .contains(r#"`{"seat":"<role>/<key>"}` or `"owner"`"#)
    );
    for signal in [
        r#"{"pull":{"as":"owner","turn":"u1","tasks":["t1"]}}"#,
        r#"{"cursor":{"as":"owner","task":"t1"}}"#,
        r#"{"news":{"as":"owner","mark":"n1"}}"#,
    ] {
        let refused = serde_json::from_str::<Signal>(signal)
            .unwrap_err()
            .to_string();
        assert!(
            refused.contains(r#"never as `"owner"`: only a runtime at an agent's seat signals"#),
            "{refused}"
        );
    }
    let pull = r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u1","tasks":["t1"]}}"#;
    let bo = AgentSeat::new(Text::new("agent/bo").unwrap());
    let pulled = serde_json::from_str::<Signal>(pull).unwrap();
    assert!(matches!(&pulled, Signal::Pull(pull) if pull.made_as == bo));
    let read = derived::schema("read").unwrap();
    assert_eq!(read["properties"]["as"]["$ref"], json!("#/$defs/MadeAs"));
    assert_eq!(read["required"], json!(["as", "of"]));
    let signal = derived::schema("signal").unwrap();
    let agent_seat = &signal["$defs"]["AgentSeat"];
    assert_eq!(
        (
            &agent_seat["type"],
            &agent_seat["properties"],
            &agent_seat["required"],
            &agent_seat["additionalProperties"],
        ),
        (
            &json!("object"),
            &json!({ "seat": {
                "type": "string",
                "minLength": 1,
                "description": "The agent's seat that the signal's principal attends (§2)."
            } }),
            &json!(["seat"]),
            &json!(false),
        )
    );
    assert!(agent_seat.get("oneOf").is_none() && agent_seat.get("anyOf").is_none());
    for shape in ["Pull", "Cursor", "News"] {
        let required = signal["$defs"][shape]["required"].as_array().unwrap();
        assert!(required.contains(&json!("as")), "{shape}");
    }
}

/// A schema of a signal's answer, and of what a signal is made as, changes only in a way that an older client can read (OUT-003).
///
/// Scenario: the schemas that the types of what a signal is answered with and
/// of a signal derive, each held by the crate's one compatibility test against
/// itself after one change: a task shown no longer requires its id; a signal's
/// `as` admits the text `owner` beside the seat; and the answer, open on the
/// wire, gains a member `heartbeat`.
///
/// Expected behavior:
/// - the answer breaks once, as a task shown's `task` is no longer required;
/// - the signal breaks, as `as` gains a form an older client refuses;
/// - the member added does not break.
#[test]
fn a_schema_of_a_signal_s_answer_changes_only_as_an_older_client_reads() {
    assert_eq!(
        shape_breaks("signalled", |schema| {
            let required = schema["$defs"]["Shown"]["required"].as_array_mut().unwrap();
            required.retain(|name| name != "task");
        }),
        Some(vec![
            "the shape#`pull`.pull.shown[]: the field `task` was required and is no longer, so an older client may miss it.".to_owned()
        ])
    );
    let owner = shape_breaks("signal", |schema| {
        let seat = schema["$defs"]["AgentSeat"].take();
        schema["$defs"]["AgentSeat"] = json!({
            "oneOf": [seat, { "type": "string", "const": "owner" }]
        });
    });
    assert!(owner.is_some_and(|breaks| !breaks.is_empty()));
    assert_eq!(
        shape_breaks("signalled", |schema| {
            let members = schema["anyOf"][0]["oneOf"].as_array_mut().unwrap();
            members.push(json!({
                "type": "object",
                "properties": { "heartbeat": { "type": "object" } },
                "required": ["heartbeat"],
                "additionalProperties": false
            }));
        }),
        Some(Vec::new())
    );
}
