// SPDX-License-Identifier: Apache-2.0
//! The wire's read side as it travels: the examples of a signal, a read, what is seen and what a wait answers, the spelling of the sums they name, and the compatibility rule on their schemas.

mod cards;
mod custodies;
mod doors;
mod gated;
mod health;
mod messages;
mod news;
mod paged;
mod sent;
mod signalled;

use munus_wire::{
    AgentSeat, Capacity, Detail, Ending, Item, MadeAs, Open, Position, Read, Seen, Signal, Text,
    Thing, Waited,
};
use serde_json::{Value, json};

use crate::compat::breaks;
use crate::derived;
use crate::fixtures::{newer_written_back, refused, written_back, written_by_the_library};
use crate::shapes::{shape_breaks, spelt};

const SIGNAL_VALID: &str = include_str!("../../fixtures/signal/valid.ndjson");
const SIGNAL_NEWER: &str = include_str!("../../fixtures/signal/newer.json");
const SIGNAL_INVALID: &str = include_str!("../../fixtures/signal/invalid.json");
const READ_VALID: &str = include_str!("../../fixtures/read/valid.ndjson");
const READ_NEWER: &str = include_str!("../../fixtures/read/newer.json");
const READ_INVALID: &str = include_str!("../../fixtures/read/invalid.json");
const SEEN_VALID: &str = include_str!("../../fixtures/seen/valid.ndjson");
const SEEN_NEWER: &str = include_str!("../../fixtures/seen/newer.json");
const SEEN_INVALID: &str = include_str!("../../fixtures/seen/invalid.json");
const WAITED_VALID: &str = include_str!("../../fixtures/waited/valid.ndjson");
const WAITED_NEWER: &str = include_str!("../../fixtures/waited/newer.json");
const WAITED_INVALID: &str = include_str!("../../fixtures/waited/invalid.json");

written_by_the_library!(Signal, Read, Seen, Waited);

/// Returns the key that names what `seen` is: one this version knows, or the unknown key.
fn seen_key(seen: &Seen) -> &str {
    match seen {
        Seen::Task(_) => Seen::TASK,
        Seen::Message(_) => Seen::MESSAGE,
        Seen::Seat(_) => Seen::SEAT,
        Seen::Head(_) => Seen::HEAD,
        Seen::News(_) => Seen::NEWS,
        Seen::Hold(_) => Seen::HOLD,
        Seen::Card(_) => Seen::CARD,
        Seen::Gated(_) => Seen::GATED,
        Seen::Door(_) => Seen::DOOR,
        Seen::Nothing(_) => Seen::NOTHING,
        Seen::Unknown(key, _) => key.as_str(),
        _ => "a kind that this test does not name",
    }
}

/// Every valid signal is written back byte for byte, and each of its forms is there.
///
/// Scenario: the signals that every language reads as valid, one a line: made
/// as `agent/bo`, a pull of one task, a pull that names two out of the head's
/// order, a pull that names none, which the plane refuses and the reader does
/// not, a cursor for a task, a heartbeat, a signal this version does
/// not know, and a pull whose tasks are at the seat `desk/r`; then a pull and a
/// cursor made as the seat whose text is `owner`, which is a seat and not the
/// scope's owner; then a door that states its wait and its hands at once, one
/// that states neither, a card that says all it may of how its runtime is
/// reached, one that says nothing, and one that says all it may of what its
/// address is for; and a cursor for what came back to `agent/ana` (§1.3, §4.6,
/// §8.4, §12).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the signals are, in order, three pulls, a cursor, the key `heartbeat`,
///   kept with its value, two pulls, a cursor, two doors, three cards and a
///   cursor for what came back;
/// - the pulls fetch, in order, one task, two in the order named, none, and
///   one task twice;
/// - the fourth pull's tasks are at `desk/r`, and every other pull names no
///   seat for them;
/// - the first four pulls and the first cursor are made as the agent's seat
///   `agent/bo`, and the last pull and cursor as the seat `owner`;
/// - the cursor for what came back is made as `agent/ana` and gives the mark
///   `n1`.
#[test]
fn every_valid_signal_is_written_back_byte_for_byte_and_each_form_is_there() {
    let signals: Vec<Signal> = written_back(SIGNAL_VALID).unwrap();
    let kinds: Vec<&str> = signals
        .iter()
        .map(|signal| match signal {
            Signal::Pull(_) => Signal::PULL,
            Signal::Cursor(_) => Signal::CURSOR,
            Signal::News(_) => Signal::NEWS,
            Signal::Door(_) => Signal::DOOR,
            Signal::Card(_) => Signal::CARD,
            Signal::Unknown(key, _) => key.as_str(),
            _ => "a signal that this test does not name",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "pull",
            "pull",
            "pull",
            "cursor",
            "heartbeat",
            "pull",
            "pull",
            "cursor",
            "door",
            "door",
            "card",
            "card",
            "card",
            "news"
        ]
    );
    let pulls: Vec<&munus_wire::Pull> = signals
        .iter()
        .filter_map(|signal| {
            let Signal::Pull(pull) = signal else {
                return None;
            };
            Some(pull)
        })
        .collect();
    let fetched: Vec<Vec<&str>> = pulls
        .iter()
        .map(|pull| pull.tasks.iter().map(Text::as_str).collect())
        .collect();
    assert_eq!(
        fetched,
        [
            vec!["t1"],
            vec!["t3", "t1"],
            Vec::new(),
            vec!["t1"],
            vec!["t1"]
        ]
    );
    let at: Vec<Option<&str>> = pulls
        .iter()
        .map(|pull| pull.at.as_ref().map(Text::as_str))
        .collect();
    assert_eq!(at, [None, None, None, Some("desk/r"), None]);
    let bo = AgentSeat::new(Text::new("agent/bo").unwrap());
    let owner = AgentSeat::new(Text::new("owner").unwrap());
    let made_as: Vec<&AgentSeat> = signals
        .iter()
        .filter_map(|signal| {
            if let Signal::Pull(pull) = signal {
                Some(&pull.made_as)
            } else if let Signal::Cursor(cursor) = signal {
                Some(&cursor.made_as)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(made_as, [&bo, &bo, &bo, &bo, &bo, &owner, &owner]);
    let ana = AgentSeat::new(Text::new("agent/ana").unwrap());
    let news = munus_wire::News::new(ana, Text::new("n1").unwrap());
    assert_eq!(signals.last(), Some(&Signal::News(news)));
}

/// Every valid read is written back byte for byte, and each thing it names is there.
///
/// Scenario: the reads that every language reads as valid, one a line: of a
/// task, of a seat's head, of a seat, of a message, of a set in a capacity
/// named, of a seat made as the scope's owner, of a budget, a thing this
/// version does not know, of a hold, of an address's card, of a gated act by
/// its id, of a registration's door by its id, of a page of a seat, and of a
/// seat's news and of a page of it; each but the owner's made as a seat (§4.6,
/// §5, §8.3, §8.4, §12, §13).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the things read are, in order, a task, a head, a seat, a message, a set,
///   a seat, the key `budget`, kept with its value, a hold, a card, a gated act,
///   a door, a seat and two of a seat's news;
/// - one read names a seat as its capacity, and the others none;
/// - the sixth read is made as the owner, and each other as a seat.
#[test]
fn every_valid_read_is_written_back_byte_for_byte_and_each_thing_is_there() {
    let reads: Vec<Read> = written_back(READ_VALID).unwrap();
    let things: Vec<&str> = reads
        .iter()
        .map(|read| match &read.of {
            Thing::Task(_) => Thing::TASK,
            Thing::Message(_) => Thing::MESSAGE,
            Thing::Set(_) => Thing::SET,
            Thing::Seat(_) => Thing::SEAT,
            Thing::Head(_) => Thing::HEAD,
            Thing::News(_) => Thing::NEWS,
            Thing::Hold(_) => Thing::HOLD,
            Thing::Card(_) => Thing::CARD,
            Thing::Gated(_) => Thing::GATED,
            Thing::Door(_) => Thing::DOOR,
            Thing::Unknown(key, _) => key.as_str(),
            _ => "a thing that this test does not name",
        })
        .collect();
    assert_eq!(
        things,
        [
            "task", "head", "seat", "message", "set", "seat", "budget", "hold", "card", "gated",
            "door", "seat", "news", "news"
        ]
    );
    let capacities: Vec<bool> = reads
        .iter()
        .map(|read| matches!(read.capacity, Some(Capacity::Seat(_))))
        .collect();
    assert_eq!(
        capacities,
        [
            false, false, false, false, true, false, false, false, false, false, false, false,
            false, false
        ]
    );
    let owners: Vec<bool> = reads
        .iter()
        .map(|read| read.made_as == MadeAs::Owner)
        .collect();
    assert_eq!(
        owners,
        [
            false, false, false, false, false, true, false, false, false, false, false, false,
            false, false
        ]
    );
}

/// Every valid thing seen is written back byte for byte, and each of its forms is there.
///
/// Scenario: what every language reads as valid of what a reader sees, one a
/// line: a task waiting and unattended; a task completed by attention; one
/// expired, which has no detail; one whose position, ending and detail are
/// members this version does not know; a seat at the largest count of 64 bits;
/// a head with a word this version does not know; an empty head; a live hold of a
/// prefix at its first incarnation; nothing there; a message with no more than its seat and its
/// kind; an answer with all that is seen of a message, one with no `text`, and one with its `text`
/// and its `context`; a task an answer ended, with its seats, its times and its messages, one its
/// seat took on, and one a question stops; a set, a thing seen this version does not know; a
/// card that says all it may and one that says nothing; and three gated acts, a plan that waits,
/// one whose state this version does not know, and a plan that ended at its pass; and two doors,
/// one unreached with a hand outstanding and tasks waiting behind it, and one present with none;
/// a page of a seat and one of a head, each cut; a seat that sent two open tasks; two tasks
/// that name each custody they have had; and three of a seat's news, held by
/// [`news::every_item_of_a_seat_s_news_says_what_came_back`]
/// (§3.3, §4.5, §4.6, §5, §8.3, §8.4, §12, §13).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - what is seen is, in order, four tasks, a seat, two heads, a hold, nothing, four
///   messages, three tasks, the key `set`, kept with its value, two cards, three gated acts,
///   two doors, a seat, a head, a seat, two tasks and three of a seat's news;
/// - the tasks' positions are `waiting`, `closed`, `closed`, the text
///   `a_later_position`, `closed`, `working`, `input_required`, `taken` and `closed`; their endings
///   none, `completed`, `expired`, the text `a_later_ending`, `completed`, none, none, none and
///   `refused`; their details none, `attention`, none, the text `a_later_detail`, `answer`, and none
///   of the others; and only the first and the eighth are unattended;
/// - of one of the three seats, the unattended tasks read 18446744073709551615, the tasks that wait
///   for a holder are `t1` and `t2`, and the one its reader's registration holds is `t3`;
/// - of the three heads, the first's words are `task`, `ending` and the text `a_later_word`,
///   the second is empty, and the third's one word is `task`;
/// - the hold is of `review/cases` and every seat under it, live, at incarnation 1.
#[test]
fn every_valid_thing_seen_is_written_back_byte_for_byte_and_each_form_is_there() {
    let seen: Vec<Seen> = written_back(SEEN_VALID).unwrap();
    let keys: Vec<&str> = seen.iter().map(seen_key).collect();
    assert_eq!(
        keys,
        [
            "task", "task", "task", "task", "seat", "head", "head", "hold", "nothing", "message",
            "message", "message", "message", "task", "task", "task", "set", "card", "card",
            "gated", "gated", "gated", "door", "door", "seat", "head", "seat", "task", "task",
            "news", "news", "news"
        ]
    );
    let tasks: Vec<_> = seen
        .iter()
        .filter_map(|seen| {
            let Seen::Task(task) = seen else {
                return None;
            };
            Some(task)
        })
        .collect();
    let read = |pick: &dyn Fn(&munus_wire::TaskSeen) -> String| -> Vec<String> {
        tasks.iter().map(|task| pick(task)).collect()
    };
    assert_eq!(
        read(&|task| spelt(&task.position)).join(" "),
        "waiting closed closed a_later_position closed working input_required taken closed"
    );
    assert_eq!(
        read(&|task| task.ending.as_ref().map_or_default(spelt)).join(" "),
        " completed expired a_later_ending completed    refused"
    );
    assert_eq!(
        read(&|task| task.detail.as_ref().map_or_default(spelt)).join(" "),
        " attention  a_later_detail answer    "
    );
    assert_eq!(
        read(&|task| task.unattended.to_string()).join(" "),
        "true false false false false false false true false"
    );
    assert!(seen.iter().any(
        |seen| matches!(seen, Seen::Seat(seat) if seat.unattended.get() == u64::MAX
                && seat.waiting.iter().map(Text::as_str).eq(["t1", "t2"])
                && seat.held.iter().map(Text::as_str).eq(["t3"]))
    ));
    let heads: Vec<Vec<String>> = seen
        .iter()
        .filter_map(|seen| {
            let Seen::Head(head) = seen else {
                return None;
            };
            Some(head.items.iter().map(|item| spelt(&item.word)).collect())
        })
        .collect();
    let first = vec!["task", "ending", "a_later_word"];
    assert_eq!(heads, [first, vec![], vec!["task"]]);
    assert!(seen.iter().any(|seen| matches!(seen, Seen::Hold(hold)
        if hold.seat.as_str() == "review/cases" && hold.prefix && hold.live
            && hold.incarnation.get() == 1)));
}

/// Every valid answer of a wait is written back byte for byte, and each of its forms is there.
///
/// Scenario: what every language reads as valid of what a wait answers, one a
/// line: a task ended by an answer; a task not ended by the deadline; nothing,
/// with nothing seen; a message whose two copies ended, in the order its send
/// opened them; a message that opened nothing its waiter sees; a set, a thing
/// seen this version does not know; a task that asks; an answer this version
/// does not know; a message's two copies not ended, each by its id; and a page of
/// a message's tasks, which was cut
/// (§1.3, §4.1, §4.3, §4.7).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the answers are, in order, `ended`, `not_ended`, `nothing`, `ended`,
///   `ended`, `ended`, `asked`, the text `a_later_answer`, `not_ended` and
///   `not_ended`, each named as it came;
/// - they see, in order, 1, 1, 0, 2, 0, 1, 1, 1, 2 and 1 things;
/// - the set seen is kept under its key, `set`;
/// - the last but one names its tasks `task-1` and `task-2`, the last `task-1`, and
///   no other line names an id.
#[test]
fn every_valid_answer_of_a_wait_is_written_back_byte_for_byte_and_each_form_is_there() {
    let answers: Vec<Waited> = written_back(WAITED_VALID).unwrap();
    let names: Vec<&str> = answers.iter().map(Waited::name).collect();
    assert_eq!(
        names,
        [
            "ended",
            "not_ended",
            "nothing",
            "ended",
            "ended",
            "ended",
            "asked",
            "a_later_answer",
            "not_ended",
            "not_ended"
        ]
    );
    assert!(matches!(answers[2], Waited::Nothing));
    assert!(matches!(&answers[6], Waited::Asked(..)));
    assert!(matches!(&answers[7], Waited::Unknown(..)));
    let counts: Vec<usize> = answers.iter().map(|answer| answer.seen().len()).collect();
    assert_eq!(counts, [1, 1, 0, 2, 0, 1, 1, 1, 2, 1]);
    assert_eq!(seen_key(&answers[5].seen()[0]), "set");
    let ids: Vec<Vec<&str>> = (answers.iter())
        .map(|answer| {
            (answer.seen().iter())
                .filter_map(|seen| {
                    let Seen::Task(task) = seen else {
                        return None;
                    };
                    task.id.as_ref().map(Text::as_str)
                })
                .collect()
        })
        .collect();
    let mut by_id = vec![Vec::new(); 8];
    by_id.push(vec!["task-1", "task-2"]);
    by_id.push(vec!["task-1"]);
    assert_eq!(ids, by_id);
}

/// Every signal, read, thing seen and answer of a wait that a later version wrote is written back without what it added.
///
/// Scenario: for each of the four shapes, its lines that carry a field that a
/// later version added, at the top or inside a member, each with the line that
/// this version writes back: five signals, a door's and a card's among them, a read, seven
/// things seen, a message, a card and a seat's news among them, and an answer of a wait. What
/// varies is the shape.
///
/// Expected behavior:
/// - each line differs from its line written back, is read, and is written back
///   as that line, which is itself written back byte for byte, as many for each
///   shape as it holds: 5, 1, 7 and 1.
#[test]
fn every_newer_value_of_the_read_side_is_written_back_without_what_it_added() {
    assert_eq!(newer_written_back::<Signal>(SIGNAL_NEWER), Ok(5));
    assert_eq!(newer_written_back::<Read>(READ_NEWER), Ok(1));
    assert_eq!(newer_written_back::<Seen>(SEEN_NEWER), Ok(7));
    assert_eq!(newer_written_back::<Waited>(WAITED_NEWER), Ok(1));
}

/// Every invalid signal, read, thing seen and answer of a wait is refused, in the words that its example states.
///
/// Scenario: for each of the four shapes, the examples that every language must
/// refuse, each with `because`, a sentence that says why, and `rust`, what this
/// crate's reader says: among them an object of no key or of two, a member
/// spelt in capitals or with a space, a count given as a JSON number, whether a
/// task is unattended given as a text, an optional field given as `null`, the
/// text `nothing` where an object is due, nothing seen given as `null` or as a
/// list, an answer `nothing` that sees something, a read or a signal that does not say what it is made as, a read
/// made as the plane, a signal made as the owner, a door with no URL or a wait
/// given as a JSON number, a card whose `repeat_safe` is a text, whose name is `null` or given twice, or
/// whose skill does not say what it is, a message with no author or with
/// its time given as a JSON number, a seat whose `sent` is `null` or names a task with no position,
/// a task whose `joined_messages` is a text or whose `reply_by` is a JSON number, and one whose
/// `custodies` is one of them, or holds one with no `taken_at`, a `shown_at` of `null` or an end
/// spelt with a space; a cursor for what came back with no mark, or one given as a JSON number, and
/// a seat's news with no list, or an item of it with no mark. What varies is
/// the shape.
///
/// Expected behavior:
/// - each example has a `because` that ends with a full stop;
/// - each is refused, and the reader's words, without the place in the line,
///   are its `rust`, as many for each shape as it holds: 29, 17, 33 and 8.
#[test]
fn every_invalid_value_of_the_read_side_is_refused_for_its_reason() {
    assert_eq!(refused::<Signal>(SIGNAL_INVALID), Ok(29));
    assert_eq!(refused::<Read>(READ_INVALID), Ok(17));
    assert_eq!(refused::<Seen>(SEEN_INVALID), Ok(33));
    assert_eq!(refused::<Waited>(WAITED_INVALID), Ok(8));
}

/// Each member of each sum that what is seen names is spelt as a name, and read back as itself.
///
/// Scenario: every member of `Position`, `Ending`, `Detail` and `Item`, each
/// written, then read as the open sum; and four words of the specification that
/// hold a space or a hyphen, `input-required` and `set aside` (§4.5), `at the
/// close` (§4.5) and `judged-gate` (§4.6). What varies is the member.
///
/// Expected behavior:
/// - each member is written as a text spelt as a name, and read back as the
///   same known member;
/// - the sums hold 7, 4, 11 and 11 members;
/// - the four words are written `input_required`, `set_aside`, `at_the_close`
///   and `judged_gate`.
#[test]
fn each_member_of_each_sum_seen_is_spelt_as_a_name_and_read_back_as_itself() {
    fn each<T>(all: &[T]) -> usize
    where
        T: serde::Serialize + Clone + PartialEq + std::fmt::Debug,
        Open<T>: serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        for member in all {
            let text = serde_json::to_value(member).unwrap();
            assert!(
                munus_wire::Name::new(text.as_str().unwrap()).is_ok(),
                "{text}"
            );
            let read: Open<T> = serde_json::from_value(text).unwrap();
            assert_eq!(read, Open::Known(member.clone()));
        }
        all.len()
    }
    let counts = [
        each(Position::ALL),
        each(Ending::ALL),
        each(Detail::ALL),
        each(Item::ALL),
    ];
    assert_eq!(counts, [7, 4, 11, 11]);
    let spelt = [
        serde_json::to_value(Position::InputRequired).unwrap(),
        serde_json::to_value(Position::SetAside).unwrap(),
        serde_json::to_value(Detail::AtTheClose).unwrap(),
        serde_json::to_value(Item::JudgedGate).unwrap(),
    ];
    assert_eq!(
        spelt,
        [
            json!("input_required"),
            json!("set_aside"),
            json!("at_the_close"),
            json!("judged_gate")
        ]
    );
}

/// A schema of the read side changes only in a way that an older client can read (OUT-003).
///
/// Scenario: the schemas that the types of a signal, a read, what is seen and
/// what a wait answers derive, each held by the crate's one compatibility test
/// against itself after one change: a pull's `tasks` made a text; a read's `of`
/// no longer required; what is seen loses its member `head`; a position, open
/// on the wire, loses `set_aside`; a wait's answer, open on the wire, gains
/// `moved`; and what is seen, open on the wire, gains a member `set`.
///
/// Expected behavior:
/// - the signal breaks once, at the pull's `tasks`, whose `type` changed from
///   `"array"` to `"string"`;
/// - the read breaks once, as `of` is no longer required;
/// - what is seen breaks once as `head` is taken out of the sum, and once as
///   `set_aside` is taken out of the positions;
/// - neither added member breaks.
#[test]
fn a_schema_of_the_read_side_changes_only_as_an_older_client_reads() {
    let remove = |members: &mut Value, at: usize| {
        members.as_array_mut().unwrap().remove(at);
    };
    assert_eq!(
        shape_breaks("signal", |schema| {
            schema["$defs"]["Pull"]["properties"]["tasks"]["type"] = json!("string");
        }),
        Some(vec![
            "the shape#`pull`.pull.tasks: `type` changed from `\"array\"` to `\"string\"`."
                .to_owned()
        ])
    );
    assert_eq!(
        shape_breaks("read", |schema| {
            remove(&mut schema["required"], 1);
        }),
        Some(vec![
            "the shape: the field `of` was required and is no longer, so an older client may miss it.".to_owned()
        ])
    );
    assert_eq!(
        shape_breaks("seen", |schema| {
            remove(&mut schema["anyOf"][0]["oneOf"], 3);
        }),
        Some(vec![
            "the shape: the member `head` is taken out of the sum.".to_owned()
        ])
    );
    assert_eq!(
        shape_breaks("seen", |schema| {
            remove(&mut schema["$defs"]["Position"]["oneOf"], 5);
        }),
        Some(vec![
            "the shape#`task`.task.position: the member `\"set_aside\"` is taken out of the sum."
                .to_owned()
        ])
    );
    assert_eq!(
        shape_breaks("waited", |schema| {
            let members = schema["$defs"]["WaitedName"]["oneOf"]
                .as_array_mut()
                .unwrap();
            members.push(json!({ "type": "string", "const": "moved" }));
        }),
        Some(Vec::new())
    );
    assert_eq!(
        shape_breaks("seen", |schema| {
            let members = schema["anyOf"][0]["oneOf"].as_array_mut().unwrap();
            members.push(json!({
                "type": "object",
                "properties": { "set": { "type": "object" } },
                "required": ["set"],
                "additionalProperties": false
            }));
        }),
        Some(Vec::new())
    );
}

/// A pull's `at` enters as no break, and would break were it required.
///
/// Scenario: the schema that the type of a signal derives, against that schema
/// with the pull's `at` taken out, as a client of the version before it was
/// added reads it; and the derived schema against itself with `at` made
/// required.
///
/// Expected behavior:
/// - the schema before `at` against the derived one: no break;
/// - `at` made required breaks once, naming it.
#[test]
fn a_pull_s_at_enters_as_no_break_and_would_break_were_it_required() {
    let derived = derived::schema("signal").unwrap();
    let mut before = derived.clone();
    before["$defs"]["Pull"]["properties"]
        .as_object_mut()
        .unwrap()
        .remove("at")
        .unwrap();

    let added = breaks(&before, &derived);
    let required = shape_breaks("signal", |schema| {
        schema["$defs"]["Pull"]["required"]
            .as_array_mut()
            .unwrap()
            .push(json!("at"));
    })
    .unwrap();

    assert_eq!(added, Vec::<String>::new());
    assert_eq!(required.len(), 1);
    assert!(required[0].contains("`at`"), "{required:?}");
}

/// Nothing there enters what is seen as no break, and a client of the version before reads it as a thing it does not know.
///
/// Scenario: the schema that the type of what is seen derives, against that
/// schema with the member `nothing` taken out and its key left out of the
/// catch-all, as a client of the version before it was added reads it; and the
/// line `{"nothing":{}}` read against the catch-all of that version (§8.3).
///
/// Expected behavior:
/// - the schema before `nothing` against the derived one: no break;
/// - the version before's catch-all admits the key `nothing`, so that its
///   client reads the line as a thing it does not know;
/// - this version reads the line as nothing seen, and writes it back as it came.
#[test]
fn nothing_there_enters_what_is_seen_as_no_break() {
    let derived = derived::schema("seen").unwrap();
    let mut before = derived.clone();
    let members = before["anyOf"][0]["oneOf"].as_array_mut().unwrap();
    members.retain(|member| member["required"] != json!(["nothing"]));
    let known = before["anyOf"][1]["propertyNames"]["not"]["enum"]
        .as_array_mut()
        .unwrap();
    known.retain(|key| key != "nothing");

    let added = breaks(&before, &derived);
    let line = r#"{"nothing":{}}"#;
    let seen: Seen = serde_json::from_str(line).unwrap();

    assert_eq!(added, Vec::<String>::new());
    assert_eq!(before["anyOf"][0]["oneOf"].as_array().unwrap().len(), 9);
    let left = &before["anyOf"][1]["propertyNames"]["not"]["enum"];
    assert!(!left.as_array().unwrap().contains(&json!("nothing")));
    assert!(matches!(seen, Seen::Nothing(_)));
    assert_eq!(serde_json::to_string(&seen).unwrap(), line);
}

/// A hold enters what is read and what is seen as no break, and a client of the version before reads either as a thing it does not know.
///
/// Scenario: the schemas that the types of what is read and what is seen derive, each against
/// itself with the member `hold` taken out and its key left out of the catch-all, as a client of
/// the version before it was added reads them; and the lines `{"hold":"hold-1"}`, a thing read,
/// and `{"hold":{"seat":"review/cases","prefix":true,"live":true,"incarnation":"1"}}`, a thing
/// seen, read by this version (§3.3, §8.3).
///
/// Expected behavior:
/// - each schema before `hold` against the derived one: no break;
/// - the version before's catch-all admits the key `hold`, so that its client reads either line
///   as a thing it does not know;
/// - this version reads the lines as a hold, and writes each back as it came.
#[test]
fn a_hold_enters_what_is_read_and_what_is_seen_as_no_break() {
    let before_hold = |name: &str, sum: &[&str]| {
        let derived = derived::schema(name).unwrap();
        let mut before = derived.clone();
        let at = sum.iter().fold(&mut before, |value, key| &mut value[*key]);
        let members = at["anyOf"][0]["oneOf"].as_array_mut().unwrap();
        members.retain(|member| member["required"] != json!(["hold"]));
        let known = at["anyOf"][1]["propertyNames"]["not"]["enum"]
            .as_array_mut()
            .unwrap();
        known.retain(|key| key != "hold");
        let left = at["anyOf"][1]["propertyNames"]["not"]["enum"].clone();
        (breaks(&before, &derived), left)
    };
    let thing = r#"{"hold":"hold-1"}"#;
    let held = r#"{"hold":{"seat":"review/cases","prefix":true,"live":true,"incarnation":"1"}}"#;

    let (read, read_left) = before_hold("read", &["$defs", "Thing"]);
    let (seen, seen_left) = before_hold("seen", &[]);
    let read_line: Thing = serde_json::from_str(thing).unwrap();
    let seen_line: Seen = serde_json::from_str(held).unwrap();

    assert_eq!((read, seen), (Vec::<String>::new(), Vec::<String>::new()));
    for left in [&read_left, &seen_left] {
        assert!(!left.as_array().unwrap().contains(&json!("hold")));
    }
    assert!(matches!(&read_line, Thing::Hold(id) if id.as_str() == "hold-1"));
    assert!(matches!(&seen_line, Seen::Hold(seen) if seen.incarnation.get() == 1));
    assert_eq!(serde_json::to_string(&read_line).unwrap(), thing);
    assert_eq!(serde_json::to_string(&seen_line).unwrap(), held);
}
