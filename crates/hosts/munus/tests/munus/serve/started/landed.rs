// SPDX-License-Identifier: Apache-2.0
//! What the log of the built program says of its ledger: a line for each act that lands, in the
//! ledger's order, and one for each task that ends, each naming its space, with no word that a
//! caller chose and no principal's name, a door's holder's or the owner's; from the present,
//! never what landed before the server started; and up to the stop.

use serde_json::{Value, json};
use wire::{AgentSeat, Content, MadeAs, Position, Pull, Read, Signal, Text, Thing, Waited};

use super::super::held::moved;
use super::super::missing;
use super::super::regions::{Door, REVIEW};
use super::super::running::{RULE, Running, act, dev, registration};

/// What a caller chose, planted wherever one may write: a seat's key, an act's id and a text.
const MARKED: &str = "marked-4f1c";

/// The space's owner, named as a person is.
const OWNER: &str = "dana.reyes";

/// Returns every line of `running`'s log about its ledger, once it has ended.
fn landed(running: &Running) -> Vec<Value> {
    (running.out_once(|_| false).lines())
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|line| {
            ["act.landed", "task.ended"]
                .map(Value::from)
                .contains(&line["event"])
        })
        .collect()
}

/// Returns the digest of the id `id`, as a line gives it.
fn digest(id: &str) -> String {
    Content::new(json!(id))
        .digest()
        .unwrap()
        .as_str()
        .to_owned()
}

/// Returns `act.landed` of the space `dev` for the act `word` under the id `id`, where a client
/// gave it, at `revision`, with `rest`.
fn line(word: &str, id: Option<&str>, revision: u64, rest: &Value) -> Value {
    let mut line = json!({ "event": "act.landed", "level": "info", "space": "dev", "act": word });
    let fields = line.as_object_mut().unwrap();
    if let Some(id) = id {
        fields.insert("id".to_owned(), json!(digest(id)));
    }
    fields.insert("revision".to_owned(), json!(revision.to_string()));
    fields.extend(rest.as_object().unwrap().clone());
    line
}

/// Returns whether any of `lines` holds `text`.
fn any_holds(lines: &[Value], text: &str) -> bool {
    lines.iter().any(|line| line.to_string().contains(text))
}

/// Returns a send under `id` from `agent/ana` to the seat of `to`, with the pairs `more`, a list's
/// tail, that says `text`.
fn send(id: &str, to: &str, more: &str, text: &str) -> wire::Act {
    act(&format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/{to}"{more}],"content":"{text}"}}"#
    ))
}

/// One exchange is said a line an act, in the ledger's order, with the task's ending once, right
/// after the entry that ended it; and nothing a caller chose is in the log, nor the owner's name.
///
/// Scenario: the built program in memory with `--clock held`, whose owner is `dana.reyes`. The
/// owner declares `agent`; ana registers, and a principal whose name, and so its seat's key, holds
/// a marked text; ana sends
/// it a message under an id that holds the text and says it; the marked principal takes the task,
/// pulls it, and after 90 seconds answers it with the text. The server is sent `SIGTERM` as soon
/// as the answer is received.
///
/// Expected behavior:
/// - the log says, asserted whole, each line of the space `dev`: the rule as `owner`, the two takes
///   of a seat with the hold each began, the send to the role `agent` with the task it opened, the
///   take of the task, the answer, each id a client gave by its digest, and the plane's `end`, with
///   no id; with the revisions 1 to 7; the send, the take of the task, the answer and the `end` on
///   `task-1`, the rule and the takes of a seat on none; then `task.ended`, the task completed by
///   its answer after 90 seconds at the revision of the `end`;
/// - the pull, which is no act, has no line;
/// - the marked text is nowhere in what the server wrote, and no line of the ledger's holds the
///   owner's name.
#[test]
fn an_exchange_is_said_a_line_an_act_and_its_ending_once_with_no_word_of_a_caller_s() {
    let mut running = Running::start(&["--port", "0", "--clock", "held", "--owner", OWNER]);
    let bo = format!("bo-{MARKED}");
    running.client(OWNER).act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", &bo] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    let asked = format!("a1-{MARKED}");
    let sent = send(&asked, &bo, "", MARKED);
    running.client("ana").act(&dev(), &sent).unwrap();
    let answerer = running.client(&bo);
    let take = format!(
        r#"{{"id":"b1-{MARKED}","act":"take","as":{{"seat":"agent/{bo}"}},"declared":[["task","task-1"]]}}"#
    );
    answerer.act(&dev(), &act(&take)).unwrap();
    let pull = Signal::Pull(Pull::new(
        AgentSeat::new(Text::new(&format!("agent/{bo}")).unwrap()),
        Text::new(MARKED).unwrap(),
        vec![Text::new("task-1").unwrap()],
    ));
    answerer.signal(&dev(), &pull).unwrap();
    let now = moved(&running, 0).1.unwrap();
    moved(&running, now + 90);
    let answer = format!(
        r#"{{"id":"b2-{MARKED}","act":"answer","as":{{"seat":"agent/{bo}"}},"declared":[["task","task-1"]],"content":"{MARKED}"}}"#
    );
    answerer.act(&dev(), &act(&answer)).unwrap();
    let status = running.signalled("TERM");

    let on = json!({ "as": "agent", "task": "task-1" });
    let held = |hold: &str| json!({ "as": "agent", "opened": [hold] });
    let expected = [
        line("rule", Some("o1"), 1, &json!({ "as": "owner" })),
        line("take", Some("r-ana"), 2, &held("hold-1")),
        line("take", Some(&format!("r-{bo}")), 3, &held("hold-2")),
        line(
            "send",
            Some(&asked),
            4,
            &json!({ "as": "agent", "task": "task-1", "to": ["agent"], "opened": ["task-1"] }),
        ),
        line(
            "take",
            Some(&format!("b1-{MARKED}")),
            5,
            &json!({ "as": "agent", "task": "task-1", "opened": ["task-1"] }),
        ),
        line("answer", Some(&format!("b2-{MARKED}")), 6, &on),
        line("end", None, 7, &json!({ "task": "task-1" })),
        json!({
            "event": "task.ended", "level": "info", "space": "dev", "task": "task-1", "ending": "completed",
            "detail": "answer", "revision": "7", "seconds": "90",
        }),
    ];
    let said = landed(&running);
    assert_eq!(said, expected);
    let written = format!("{}{}", running.out_once(|_| false), running.err());
    assert!(!written.contains(MARKED), "{written}");
    assert!(!["dana", "reyes"].iter().any(|name| any_holds(&said, name)));
    assert_eq!(status.and_then(|status| status.code()), Some(0));
}

/// A server that starts on a ledger says nothing of what it already holds, and what lands after
/// goes on from there.
///
/// Scenario: the built program on a directory of the test's own with `--clock held`, where the
/// owner declared `agent`, ana registered and the server was killed; started again on it, where bo
/// registers, and the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - the second server's log says bo's take of its seat alone, at the revision 3, opening
///   `hold-65`: the ids of a kind go on past the block of 64 the first server reserved.
#[test]
fn a_server_that_starts_again_says_nothing_of_what_its_ledger_holds() {
    let data = missing("munus-landed-again");
    let words = [
        "--port",
        "0",
        "--clock",
        "held",
        "--data",
        data.to_str().unwrap(),
    ];
    let mut first = Running::start(&words);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    first
        .client("ana")
        .act(&dev(), &registration("ana"))
        .unwrap();
    first.killed();

    let mut second = Running::start(&words);
    second
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    second.signalled("TERM").unwrap();

    let taken = json!({ "as": "agent", "opened": [format!("hold-{}", machine::BLOCK + 1)] });
    assert_eq!(landed(&second), [line("take", Some("r-bo"), 3, &taken)]);
}

/// A send to a list is said by what its receipt names, its message, however many tasks it opened.
///
/// Scenario: the built program in memory with `--clock held`, where the owner declared `agent` and
/// ana registered; ana sends `status?` to `agent/bo`, `agent/cy` and `agent/dee`, in that order, in
/// one act; then the server is sent `SIGTERM` (§4.7, §13).
///
/// Expected behavior:
/// - the log's last line about the ledger is, asserted whole, ana's send to the role `agent` three
///   times, its id by its digest, at the revision 3, naming in `opened` its message, `message-1`,
///   and no task.
#[test]
fn a_send_to_a_list_is_said_by_the_message_its_receipt_names() {
    let mut running = Running::start(&["--port", "0", "--clock", "held"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    let ana = running.client("ana");
    ana.act(&dev(), &registration("ana")).unwrap();
    let listed = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":[["agent/bo","agent/cy","agent/dee"]],"content":"status?"}"#;
    let receipt = ana.act(&dev(), &act(listed)).unwrap();
    running.signalled("TERM").unwrap();

    let said = landed(&running);
    let opened = json!([{ "kind": "message", "fact": "message-1" }]);
    assert_eq!(serde_json::to_value(&receipt.opened).unwrap(), opened);
    let to = json!({ "as": "agent", "to": ["agent", "agent", "agent"], "opened": ["message-1"] });
    assert_eq!(
        said.last(),
        Some(&line("send", Some("a1"), 3, &to)),
        "{said:?}"
    );
}

/// A task whose deadline passes is said to have expired, once, however the clock moves on.
///
/// Scenario: the built program in memory with `--clock held`, where the owner declared `agent` and
/// ana and bo registered; ana sends bo a message whose deadline is 600 seconds on; the clock is
/// moved 601 seconds on, then 600 more, and the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - the log's last lines about the ledger are the plane's `end` and one `task.ended` of the space
///   `dev`: `task-1` expired after 600 seconds, with no detail.
#[test]
fn a_task_whose_deadline_passes_is_said_to_have_expired_once() {
    let mut running = Running::start(&["--port", "0", "--clock", "held"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    let now = moved(&running, 0).1.unwrap();
    let deadline = format!(r#",["deadline","{}"]"#, now + 600);
    let sent = send("a1", "bo", &deadline, "status?");
    running.client("ana").act(&dev(), &sent).unwrap();
    let moves = [601, 1_201].map(|on| moved(&running, now + on).0);
    running.signalled("TERM").unwrap();

    let said = landed(&running);
    assert_eq!(moves, [200, 200]);
    assert_eq!(said.len(), 6, "{said:?}");
    let ended = json!({
        "event": "task.ended", "level": "info", "space": "dev", "task": "task-1", "ending": "expired",
        "revision": "5", "seconds": "600",
    });
    assert_eq!(said[4]["act"], "end");
    assert_eq!(said[5], ended);
}

/// A task a door takes is said with no word of its holder's: the plane derived the ids of its
/// hand and of the door's take from the task and the holder's name, so neither line gives an id.
///
/// Scenario: the built program in memory, whose development settings let a bell reach
/// `127.0.0.1`; a door there that answers each bell `taken`. The owner declares `agent` and
/// `review`, whose seats match by prefix; ana registers; `carla.mendes`, a principal named as a
/// person is, takes `review/cases` and opens its door there; ana sends a task to
/// `review/cases/case-1`; once the door is rung, ana waits until the task is no longer waiting;
/// then the server is sent `SIGTERM` (§8.4).
///
/// Expected behavior:
/// - the task is rung and taken;
/// - the log's last three lines about the ledger are, asserted whole, each on `task-1`: ana's send,
///   the plane's `hand`, with no id, and the door's take as `review` of `task-1`, with no id;
/// - no line holds `carla` or `mendes`, nor the digest of the id the plane derived for the hand or
///   for the door's take.
#[test]
fn a_task_a_door_takes_is_said_with_no_word_of_its_holder_s() {
    let mut door = Door::open();
    let mut running = Running::start(&["--port", "0"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running.client("owner").act(&dev(), &act(REVIEW)).unwrap();
    let ana = running.client("ana");
    ana.act(&dev(), &registration("ana")).unwrap();
    let carla = running.client("carla.mendes");
    let take =
        r#"{"id":"r1","act":"take","as":{"seat":"review/cases"},"declared":["review/cases"]}"#;
    let hold = carla.act(&dev(), &act(take)).unwrap().opened[0]
        .fact
        .as_str()
        .to_owned();
    let opening = json!({ "door": { "registration": hold, "url": door.url() } });
    let signal: Signal = serde_json::from_value(opening).unwrap();
    carla.signal(&dev(), &signal).unwrap();
    let send = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["review/cases/case-1"],"content":"case-1"}"#;
    ana.act(&dev(), &act(send)).unwrap();
    let rung = door.rung(1);
    let read = Read::new(
        MadeAs::Seat(Text::new("agent/ana").unwrap()),
        Thing::Task(Text::new("task-1").unwrap()),
    );
    let changed = ana.wait_changed(&dev(), &read, 5, (0, Position::Waiting));
    running.signalled("TERM").unwrap();

    assert_eq!(rung, ["task-1"]);
    assert!(matches!(changed, Ok(Waited::Changed(_))), "{changed:?}");
    let said = landed(&running);
    let to = json!({ "as": "agent", "task": "task-1", "to": ["review"], "opened": ["task-1"] });
    let taken = json!({ "as": "review", "task": "task-1", "opened": ["task-1"] });
    let last = [
        line("send", Some("a1"), 5, &to),
        line("hand", None, 6, &json!({ "task": "task-1" })),
        line("take", None, 7, &taken),
    ];
    assert_eq!(said[said.len() - 3..], last, "{said:?}");
    let derived = "hand:task-1/carla.mendes:1:1";
    let words = ["carla", "mendes"].map(str::to_owned);
    let digests = [derived.to_owned(), format!("hand:{derived}/taken:1:1")].map(|id| digest(&id));
    for word in words.iter().chain(&digests) {
        assert!(!any_holds(&said, word), "{word}: {said:?}");
    }
}
