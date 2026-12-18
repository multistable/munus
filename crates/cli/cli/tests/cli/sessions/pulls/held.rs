// SPDX-License-Identifier: Apache-2.0
//! A pull of new work by a session that started again: what its registration holds still at the
//! seat, as the seat's `held` says, is pulled with no take, beside what waits; and a server written
//! before `held`, which says none, leaves the pull to what the session's file names.

use serde_json::json;

use super::super::acts::scripted;
use super::super::{Failed, KEY, Place, answered};
use super::{TURN, at, heard, names, once, pulled, tree_of};

/// Returns the scripted answer of a read of the seat with `waiting` waiting and `held` held.
fn seat(waiting: &[&str], held: &[&str]) -> scripted::Step {
    let open = (waiting.len() + held.len()).to_string();
    let seat = json!({ "unattended": open, "gated": "0", "waiting": waiting, "held": held });
    scripted::Step::Answer(200, json!({ "seat": seat }).to_string())
}

/// A pull of new work names each task the seat says its registration holds, once, taking none of
/// them, then what it takes; and the session's file keeps each as the session's.
///
/// Scenario: the client's scripted server, which answers a read of the seat with `task-1` and
/// `task-2` held and `task-3` waiting, the take with its receipt, and the pull with all three
/// shown; a session `ana` whose file names `task-2`, taken since it started, and not `task-1`,
/// which the session before it took; `munus pull`.
///
/// Expected behavior:
/// - the server hears a read, one act, the take of `task-3`, and a signal: a pull naming `task-2`,
///   `task-1` and `task-3`;
/// - the session's file keeps the three named and taken, in that order.
#[test]
fn a_pull_of_new_work_names_what_the_registration_holds_and_takes_none_of_it() -> Result<(), Failed>
{
    let place = Place::new("pulls-held")?;
    let shown = pulled(&["task-2", "task-1", "task-3"]);
    let server = scripted::Scripted::start(vec![
        seat(&["task-3"], &["task-1", "task-2"]),
        scripted::Step::Receipt,
        scripted::Step::Answer(200, shown.to_string()),
    ]);
    let mut session = at(&place, server.address());
    session.named = vec!["task-2".to_owned()];
    session.taken = vec!["task-2".to_owned()];
    let tree = tree_of(&place, &session, once())?;

    let line = answered(&tree, &["pull"])?;

    assert_eq!(line["result"], shown, "{line}");
    let calls = heard(&server, 3)?;
    let routes: Vec<&str> = calls.iter().map(|(route, _)| route.as_str()).collect();
    assert_eq!(routes, ["reads", "acts", "signals"]);
    assert_eq!(calls[1].1["declared"], json!([["task", "task-3"]]));
    assert_eq!(names(&calls[2].1), json!(["task-2", "task-1", "task-3"]));
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    let all = ["task-2", "task-1", "task-3"].map(str::to_owned).to_vec();
    assert_eq!((&kept.named, &kept.taken), (&all, &all));
    Ok(())
}

/// Against a server written before `held`, a pull of new work by a session that started again
/// names what its file names, as it did: here nothing, so it calls nothing after its read.
///
/// Scenario: the client's scripted server, which answers a read of the seat with one task
/// unattended, nothing waiting, and no `held`; a session `ana` whose file names no task; `munus
/// pull`.
///
/// Expected behavior:
/// - it prints the turn its next pull opens, with nothing shown;
/// - the server hears the read alone, and the session's file opens no turn.
#[test]
fn a_seat_that_does_not_say_what_is_held_leaves_the_pull_as_it_was() -> Result<(), Failed> {
    let place = Place::new("pulls-held-older")?;
    let older = json!({ "seat": { "unattended": "1", "gated": "0", "waiting": [] } });
    let server = scripted::Scripted::start(vec![scripted::Step::Answer(200, older.to_string())]);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    let line = answered(&tree, &["pull"])?;

    assert_eq!(line["result"], pulled(&[]), "{line}");
    assert_eq!(line["result"]["pull"]["turn"], TURN, "{line}");
    assert_eq!(heard(&server, 1)?[0].0, "reads");
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!((kept.open, kept.named), (None, Vec::new()));
    Ok(())
}
