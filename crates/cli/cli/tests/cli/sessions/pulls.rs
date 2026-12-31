// SPDX-License-Identifier: Apache-2.0
//! A pull: of new work, a read of the seat's `waiting`, a take of each new task, then the pull
//! naming every task the session holds in its open turn, written into its file first; what the
//! registration of a session that started again holds still, named by its first pull alone (`held`); a pull whose answer was lost,
//! or that no server heard, and a take whose answer was lost (`lost`); a take that loses a race, and
//! two pulls of one session at once (`raced`); each task that waits, however many (`whole`); what each leads to (`leads`);
//! one of a session that does not hold its seat (`refused`); and two sessions whose turns never share a name.

mod held;
mod leads;
mod lost;
mod raced;
mod refused;
mod whole;

use std::net::SocketAddr;

use munus_cli::session::{STATE_DIR, Session, Sessions};
use munus_cli::{Plane, SystemPlane, SystemRandom, Tree, World};
use serde_json::{Value, json};

use super::acts::scripted;
use super::{Failed, KEY, Place, answered};

/// The turn a first pull of `ana`'s session opens: its nonce, then `1`.
const TURN: &str = "0123456789abcdef-1";

/// Returns `ana`'s session in `place`, at the server `address`.
fn at(place: &Place, address: SocketAddr) -> Session {
    let mut session = place.session(KEY);
    session.server = format!("http://{address}");
    session
}

/// Writes `session` in `place`, and returns a tree of it that calls through `plane`.
fn tree_of(place: &Place, session: &Session, client: impl Plane + 'static) -> Result<Tree, Failed> {
    Sessions::at(&place.state())?.write(session, &SystemRandom)?;
    let state = place.state();
    Ok(munus_cli::tree_in(World::new(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(KEY.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        client,
    ))?)
}

/// The client of munus over HTTP, making each call once.
const fn once() -> SystemPlane {
    SystemPlane::trying(std::num::NonZeroU32::MIN)
}

/// The scripted answer of a read of the seat with `waiting` waiting.
fn seat(waiting: &[&str]) -> scripted::Step {
    let seen = json!({ "seat": { "unattended": waiting.len().to_string(), "gated": "0", "waiting": waiting } });
    scripted::Step::Answer(200, seen.to_string())
}

/// What a pull into [`TURN`] answers, showing each of `shown`, a task `agent/bo` sent.
fn pulled(shown: &[&str]) -> Value {
    let shown: Vec<Value> = (shown.iter())
        .map(|task| json!({ "task": task, "message": { "author": "agent/bo" } }))
        .collect();
    json!({ "pull": { "turn": TURN, "shown": shown } })
}

/// The next `count` requests `server` heard, each as its route's word, `reads`, `acts` or
/// `signals`, and its body as JSON.
fn heard(server: &scripted::Scripted, count: usize) -> Result<Vec<(String, Value)>, Failed> {
    (0..count)
        .map(|_| {
            let heard = server.heard();
            let route = (heard.line.split('/').nth(4).unwrap_or_default())
                .split(' ')
                .next()
                .unwrap_or_default()
                .to_owned();
            Ok((route, serde_json::from_str(&heard.body)?))
        })
        .collect()
}

/// The tasks a pull's body names, in order.
fn names(body: &Value) -> Value {
    body.pointer("/pull/tasks").cloned().unwrap_or_default()
}

/// A pull of new work reads the seat's waiting tasks, takes each, then pulls them into a turn
/// named for the session, and the session's file keeps what it did.
///
/// Scenario: the client's scripted server, which answers a read of a seat with `task-1` and
/// `task-2` waiting, each take with its receipt, and the pull with both shown; a session `ana` at
/// its address, whose nonce is `0123456789abcdef`; `munus pull`.
///
/// Expected behavior:
/// - the server hears, in order, a read, two acts and a signal: the takes of `task-1` and
///   `task-2`, then a pull into the turn `0123456789abcdef-1` naming both;
/// - it prints what the server answered;
/// - the session's file keeps the open turn `0123456789abcdef-1`, both tasks named, shown and
///   taken, and no act unsure.
#[test]
fn a_pull_of_new_work_reads_takes_then_pulls() -> Result<(), Failed> {
    let place = Place::new("pulls")?;
    let shown = pulled(&["task-1", "task-2"]);
    let server = scripted::Scripted::start(vec![
        seat(&["task-1", "task-2"]),
        scripted::Step::Receipt,
        scripted::Step::Receipt,
        scripted::Step::Answer(200, shown.to_string()),
    ]);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    let line = answered(&tree, &["pull"])?;

    assert_eq!(line["result"], shown, "{line}");
    let calls = heard(&server, 4)?;
    let routes: Vec<&str> = calls.iter().map(|(route, _)| route.as_str()).collect();
    assert_eq!(routes, ["reads", "acts", "acts", "signals"]);
    assert_eq!(
        (&calls[1].1["declared"], &calls[2].1["declared"]),
        (&json!([["task", "task-1"]]), &json!([["task", "task-2"]]))
    );
    assert_eq!(
        (&calls[3].1["pull"]["turn"], names(&calls[3].1)),
        (&json!(TURN), json!(["task-1", "task-2"]))
    );
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    let both = vec!["task-1".to_owned(), "task-2".to_owned()];
    assert_eq!((kept.open.as_deref(), kept.count), (Some(TURN), 1));
    assert_eq!(
        (&kept.named, &kept.shown, &kept.taken),
        (&both, &both, &both)
    );
    assert_eq!(kept.unsure.len(), 0);
    Ok(())
}

/// Two sessions' turns never share a name: each is named by its own session's nonce, drawn at its
/// start.
///
/// Scenario: in a place, `munus register --role agent --data data` at `cy` and at `dee`, then
/// `munus pull task-1` in each.
///
/// Expected behavior:
/// - each pull's turn is its own session's nonce and `-1`;
/// - the two names differ.
#[test]
fn two_sessions_turns_never_share_a_name() -> Result<(), Failed> {
    let place = Place::new("turns")?;
    let mut names = Vec::new();
    for key in ["cy", "dee"] {
        let tree = place.tree(&[("MUNUS_KEY", Some(key))])?;
        answered(&tree, &["register", "--role", "agent", "--data", "data"])?;
        let line = answered(&tree, &["pull", "task-1"])?;
        let nonce = place.kept(key)?.ok_or("a session")?.nonce;
        let turn = line["result"]["pull"]["turn"]
            .as_str()
            .ok_or("a turn")?
            .to_owned();
        assert_eq!(turn, format!("{nonce}-1"));
        names.push(turn);
    }

    assert_ne!(names[0], names[1]);
    Ok(())
}
