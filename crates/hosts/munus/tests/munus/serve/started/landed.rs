// SPDX-License-Identifier: Apache-2.0
//! What the log of the built program says of its ledger: a line for each act that lands, in the
//! ledger's order, and one for each task that ends, with no word that a caller chose; from the
//! present, never what landed before the server started; and up to the stop.

use serde_json::{Value, json};
use wire::{AgentSeat, Content, Pull, Signal, Text};

use super::super::held::moved;
use super::super::missing;
use super::super::running::{RULE, Running, act, dev, registration};

/// What a caller chose, planted wherever one may write: a seat's key, an act's id and a text.
const MARKED: &str = "marked-4f1c";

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

/// Returns `act.landed` for the act `word` under the id `id`, at `revision`, with `rest`.
fn line(word: &str, id: &str, revision: u64, rest: &Value) -> Value {
    let mut line = json!({
        "event": "act.landed",
        "act": word,
        "id": Content::new(json!(id)).digest().unwrap().as_str(),
        "revision": revision.to_string(),
    });
    let fields = rest.as_object().unwrap().clone();
    line.as_object_mut().unwrap().extend(fields);
    line
}

/// Returns a send under `id` from `agent/ana` to the seat of `to`, with the pairs `more`, a list's
/// tail, that says `text`.
fn send(id: &str, to: &str, more: &str, text: &str) -> wire::Act {
    act(&format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/{to}"{more}],"content":"{text}"}}"#
    ))
}

/// One exchange is said a line an act, in the ledger's order, with the task's ending once, right
/// after the entry that ended it; and nothing a caller chose is in the log.
///
/// Scenario: the built program in memory with `--clock held`. The owner declares `agent`; ana
/// registers, and a principal whose name, and so its seat's key, holds a marked text; ana sends
/// it a message under an id that holds the text and says it; the marked principal takes the task,
/// pulls it, and after 90 seconds answers it with the text. The server is sent `SIGTERM` as soon
/// as the answer is received.
///
/// Expected behavior:
/// - the log says, asserted whole, the rule as `owner`, the two takes of a seat with the hold each
///   began, the send to the role `agent` with the task it opened, the take of the task, the answer
///   and the plane's `end`, with the revisions 1 to 7, each id by its digest; then `task.ended`, the
///   task completed by its answer after 90 seconds at the revision of the `end`;
/// - the pull, which is no act, has no line;
/// - the marked text is nowhere in what the server wrote.
#[test]
fn an_exchange_is_said_a_line_an_act_and_its_ending_once_with_no_word_of_a_caller_s() {
    let mut running = Running::start(&["--port", "0", "--clock", "held"]);
    let bo = format!("bo-{MARKED}");
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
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

    let agent = json!({ "as": "agent" });
    let held = |hold: &str| json!({ "as": "agent", "opened": [hold] });
    let expected = [
        line("rule", "o1", 1, &json!({ "as": "owner" })),
        line("take", "r-ana", 2, &held("hold-1")),
        line("take", &format!("r-{bo}"), 3, &held("hold-2")),
        line(
            "send",
            &asked,
            4,
            &json!({ "as": "agent", "to": ["agent"], "opened": ["task-1"] }),
        ),
        line("take", &format!("b1-{MARKED}"), 5, &held("task-1")),
        line("answer", &format!("b2-{MARKED}"), 6, &agent),
        line("end", "end:task-1/completed:1:1", 7, &json!({})),
        json!({
            "event": "task.ended", "task": "task-1", "ending": "completed", "detail": "answer",
            "revision": "7", "seconds": "90",
        }),
    ];
    assert_eq!(landed(&running), expected);
    let written = format!("{}{}", running.out_once(|_| false), running.err());
    assert!(!written.contains(MARKED), "{written}");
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
/// - the second server's log says bo's take of its seat alone, at the revision 3.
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

    let taken = json!({ "as": "agent", "opened": ["hold-2"] });
    assert_eq!(landed(&second), [line("take", "r-bo", 3, &taken)]);
}

/// A task whose deadline passes is said to have expired, once, however the clock moves on.
///
/// Scenario: the built program in memory with `--clock held`, where the owner declared `agent` and
/// ana and bo registered; ana sends bo a message whose deadline is 600 seconds on; the clock is
/// moved 601 seconds on, then 600 more, and the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - the log's last lines about the ledger are the plane's `end` and one `task.ended`: `task-1`
///   expired after 600 seconds, with no detail.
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
        "event": "task.ended", "task": "task-1", "ending": "expired", "revision": "5",
        "seconds": "600",
    });
    assert_eq!(said[4]["act"], "end");
    assert_eq!(said[5], ended);
}
