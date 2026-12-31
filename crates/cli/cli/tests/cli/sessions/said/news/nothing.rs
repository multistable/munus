// SPDX-License-Identifier: Apache-2.0
//! What an answer leads to where the session's own seat shows it `nothing`, against the client's
//! scripted server: its principal attends the seat nowhere, as after a restore of the space, so each
//! read of the seat, its head or its news, and a report of the news, leads to the start that takes
//! the seat, and to nothing else. No other answer that shows nothing does. A pull is then refused,
//! as `pulls/refused.rs` says.

use munus_cli::session::Sessions;
use serde_json::{Value, json};

use super::super::{heard, says};
use crate::sessions::acts::scripted::{Scripted, Step};
use crate::sessions::seen::at;
use crate::sessions::{Failed, KEY, START, answered};

/// The one next action of an answer that says the session does not hold its seat.
fn start() -> Value {
    json!([{ "command": "munus register --help", "description": START }])
}

/// A read of the session's own seat, its head or its news that shows `nothing`, and a report of the
/// news of which nothing was kept, lead to the start of a session, and to nothing else.
///
/// Scenario: a scripted server that answers as munus answers a session that does not hold its seat:
/// `nothing` to `munus read seat`, `munus read seat --after m1.w9`, `munus read head` and `munus
/// read news`, and `{"news":{}}` to `munus cursor --news n1.1-7` (§2, §4.6, §8.3).
///
/// Expected behavior:
/// - each answers `ok`, and prints what the server answered;
/// - each has one next action, `munus register --help`, whose words say that the session does not
///   hold its seat, and to start it again at its key and role;
/// - the server heard the five calls, each made as the session's seat, and no other.
#[test]
fn the_session_s_own_seat_shown_as_nothing_leads_to_a_start_alone() -> Result<(), Failed> {
    let nothing = json!({ "nothing": {} });
    let table = [
        (&["read", "seat"][..], &nothing),
        (&["read", "seat", "--after", "m1.w9"], &nothing),
        (&["read", "head"], &nothing),
        (&["read", "news"], &nothing),
        (&["cursor", "--news", "n1.1-7"], &json!({ "news": {} })),
    ];
    let server = Scripted::start(table.iter().map(|(_, answer)| says(answer)).collect());
    let (_place, tree) = at(&server, (&[], &[], false))?;

    for (words, answer) in &table {
        let line = answered(&tree, words)?;

        assert_eq!(line["ok"], true, "{line}");
        assert_eq!(&&line["result"], answer, "{line}");
        assert_eq!(line["next_actions"], start(), "{line}");
    }
    let made: Vec<Value> = (heard(&server)?.into_iter())
        .map(|(_, body)| body.pointer("/news/as").unwrap_or(&body["as"]).clone())
        .collect();
    assert_eq!(made, vec![json!({ "seat": "agent/ana" }); table.len()]);
    Ok(())
}

/// No other answer leads to a start: not one that shows the session its seat, however empty; nor one
/// that shows nothing of anything else, or shows it to the scope's owner.
///
/// Scenario: a scripted server that answers a read of the seat, its head and its news with nothing
/// there, and a report of the news with `kept`; then `nothing` to a read of a task, a message, a
/// hold, a gated act, a door and a card, and `{"cursor":{}}` to a report of a task, as munus answers
/// an id that names nothing and a session that may not see what it names alike; then `nothing` to a
/// read of the seat and of its head, each made `--as owner` (§8.3).
///
/// Expected behavior:
/// - each answers `ok`, and prints what the server answered;
/// - a read of the seat leads to `munus read news`, as the owner too, and each other line to
///   nothing: none to `munus register --help`.
#[test]
fn no_other_answer_leads_to_a_start() -> Result<(), Failed> {
    let nothing = json!({ "nothing": {} });
    let empty = json!({ "seat": { "unattended": "0", "gated": "0", "waiting": [], "held": [], "sent": [] } });
    let news = &["munus read news"][..];
    let table = [
        (&["read", "seat"][..], &empty, news),
        (&["read", "head"], &json!({ "head": { "items": [] } }), &[]),
        (&["read", "news"], &json!({ "news": { "items": [] } }), &[]),
        (
            &["cursor", "--news", "n1.1-7"],
            &json!({ "news": { "kept": "7" } }),
            &[],
        ),
        (&["read", "task", "task-1"], &nothing, &[]),
        (&["read", "message", "message-1"], &nothing, &[]),
        (&["read", "hold", "hold-0"], &nothing, &[]),
        (&["read", "gated", "gated-act-1"], &nothing, &[]),
        (&["read", "door", "hold-0"], &nothing, &[]),
        (&["read", "card", "agent/ana"], &nothing, &[]),
        (&["cursor", "task-1"], &json!({ "cursor": {} }), &[]),
        (&["read", "seat", "--as", "owner"], &nothing, news),
        (&["read", "head", "--as", "owner"], &nothing, &[]),
    ];
    let server = Scripted::start(table.iter().map(|(_, answer, _)| says(answer)).collect());
    let (_place, tree) = at(&server, (&[], &[], false))?;

    for (words, answer, leads) in &table {
        let line = answered(&tree, words)?;

        assert_eq!(line["ok"], true, "{line}");
        assert_eq!(&&line["result"], answer, "{line}");
        let next: Vec<&str> = (line["next_actions"].as_array().into_iter().flatten())
            .filter_map(|action| action["command"].as_str())
            .collect();
        assert_eq!(&next, leads, "{line}");
    }
    Ok(())
}

/// A session whose first start was never answered, and never landed, leads to a start too: it never
/// held its seat.
///
/// Scenario: a key at which no session is kept, and a scripted server that drops the start's take
/// and then answers each read of the seat `nothing`, as munus does where the take never reached it;
/// `munus register --role agent --data data` at that server's port, then `munus read seat` and
/// `munus pull`.
///
/// Expected behavior:
/// - the start is refused `unsure`, and the session's file is kept with no hold;
/// - the read answers `nothing`, and the pull is refused `not_holder`;
/// - each has one next action, `munus register --help`, whose words say that the session does not
///   hold its seat, and not that it ever did.
#[test]
fn a_session_whose_first_start_never_landed_leads_to_a_start() -> Result<(), Failed> {
    let nothing = json!({ "nothing": {} });
    let server = Scripted::start(vec![Step::Drop, says(&nothing), says(&nothing)]);
    let (place, tree) = at(&server, (&[], &[], false))?;
    std::fs::remove_file(Sessions::of(&place.state()).file(KEY))?;
    let port = server.address().port().to_string();

    let lost = answered(
        &tree,
        &[
            "register", "--role", "agent", "--data", "data", "--port", &port,
        ],
    )?;
    let hold = place.kept(KEY)?.ok_or("ana's session")?.hold;
    let read = answered(&tree, &["read", "seat"])?;
    let pull = answered(&tree, &["pull"])?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    assert_eq!(hold, None);
    assert_eq!(read["result"], nothing, "{read}");
    assert_eq!(pull["error"]["reason"], "not_holder", "{pull}");
    for line in [read, pull] {
        assert_eq!(line["next_actions"], start(), "{line}");
    }
    Ok(())
}
