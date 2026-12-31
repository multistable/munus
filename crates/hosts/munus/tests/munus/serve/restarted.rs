// SPDX-License-Identifier: Apache-2.0
//! An act made through the client lands on the built program, and is still there after the
//! program is killed and started again on the same directory; in `asked`, a question and its
//! reply on one task, with the kill between them; and a directory an earlier release served is
//! served on by this one, an agent's turn open in it (`older`); one a later release wrote,
//! refused (`ahead`); an apply of a plan whose answer was lost across a kill (`planned`); a
//! copy of the store put back beside the anchor as it stands, the way back (`put_back`); a copy
//! that `munus backup` takes beside a serving server (`backed`); a restore through the
//! store's port, which the next start records (`restored`); a start that records a restore,
//! which says so once in its log, before its charter's lines, on either store (`recorded`); and a store with no anchor, or beside
//! one that lacks its space, backed up and put back by `munus restore`, then served, and the
//! same of a store on Postgres (`recovered`); and a restore beside a lock another holds, refused at once (`locked`);
//! a store put back under a serving server, which ends itself, and is served again once
//! started (`moved`); a server stopped with bells out at several doors, started late (`late`); and
//! a task given back about a stop, rung by the server started again (`given_back`); and what was
//! shown at a seat, which a stop keeps and a restore does not (`shown`).

mod ahead;
pub mod asked;
mod backed;
mod given_back;
mod late;
mod locked;
mod moved;
mod older;
pub mod planned;
mod put_back;
mod recorded;
mod recovered;
mod restored;
mod shown;

use wire::{AgentSeat, Pull, Signal, Text};

use super::missing;
use super::running::{RULE, Running, act, dev, registration};

/// Ana's send to `agent/bo`, which opens `task-1`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;

/// Bo's take of `task-1`.
const TAKE: &str =
    r#"{"id":"b2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;

/// The text `text`.
fn text(text: &str) -> Text {
    Text::new(text).unwrap()
}

/// Acts made through the client land, and are kept across a kill: a start again on the same
/// directory gives the same token, answers a send made again as it was recorded, and shows its
/// message.
///
/// Scenario: the built program on a directory of the test's own where nothing is. Through the
/// client, called from the test's own thread and from no runtime: the owner declares `agent`, ana
/// and bo register, and ana sends bo `status?`. The program is killed, as a crash would end it,
/// and started again on the same directory, at another port. Ana sends the same act again; bo
/// takes `task-1` and pulls it in the turn `u1`.
///
/// Expected behavior:
/// - the send lands, its receipt naming `task-1`;
/// - the second start gives the token of the first;
/// - the send made again is answered with the first receipt, byte for byte;
/// - bo's take lands, and his pull shows `task-1` with ana's message saying `status?`.
#[test]
fn acts_made_through_the_client_land_and_are_kept_across_a_kill() {
    let data = missing("munus-restarted");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];
    let mut first = Running::start(&words);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        first.client(who).act(&dev(), &registration(who)).unwrap();
    }
    let sent = first.client("ana").act(&dev(), &act(SEND)).unwrap();
    let token = first.ready().unwrap()["token"].clone();
    first.killed();

    let second = Running::start(&words);
    let again = second.client("ana").act(&dev(), &act(SEND)).unwrap();
    let bo = second.client("bo");
    bo.act(&dev(), &act(TAKE)).unwrap();
    let pull = Signal::Pull(Pull::new(
        AgentSeat::new(text("agent/bo")),
        text("u1"),
        vec![text("task-1")],
    ));
    let pulled = serde_json::to_value(bo.signal(&dev(), &pull).unwrap()).unwrap();

    let receipt = serde_json::to_value(&sent).unwrap();
    assert!(receipt.to_string().contains("task-1"), "{receipt}");
    assert_eq!(second.ready().unwrap()["token"], token);
    assert_eq!(serde_json::to_value(&again).unwrap(), receipt);
    let shown = &pulled["pull"]["shown"];
    assert_eq!(shown[0]["task"], "task-1", "{pulled}");
    assert_eq!(shown[0]["message"]["text"], "status?", "{pulled}");
}
