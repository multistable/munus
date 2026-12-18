// SPDX-License-Identifier: Apache-2.0
//! The first pull of new work of a session that started again: what its registration holds still at
//! the seat, as the seat's `held` says, is pulled with no take, beside what waits, until a pull is
//! answered, and by none after it, nor by a replica that joined; and a server written before
//! `held`, which says none, leaves the pull to what the session's file names.

use munus_cli::SystemRandom;
use munus_cli::session::Sessions;
use serde_json::{Value, json};

use super::super::acts::scripted;
use super::super::{Failed, KEY, Place, answered};
use super::{TURN, at, heard, names, once, pulled, tree_of};

/// Returns the scripted answer of a read of the seat with `waiting` waiting and `held` held.
fn seat(waiting: &[&str], held: &[&str]) -> scripted::Step {
    let open = (waiting.len() + held.len()).to_string();
    let seat = json!({ "unattended": open, "gated": "0", "waiting": waiting, "held": held });
    scripted::Step::Answer(200, json!({ "seat": seat }).to_string())
}

/// The first pull of new work of a session that started anew names each task the seat says its
/// registration holds, once, taking none of them, then what it takes; and the session's file keeps
/// each as the session's, and that the first pull is made.
///
/// Scenario: the client's scripted server, which answers a read of the seat with `task-1` and
/// `task-2` held and `task-3` waiting, the take with its receipt, and the pull with all three
/// shown; a session `ana` that took its registration anew, whose file names `task-2`, taken since
/// it started, and not `task-1`, which the session before it took; `munus pull`.
///
/// Expected behavior:
/// - the server hears a read, one act, the take of `task-3`, and a signal: a pull naming `task-2`,
///   `task-1` and `task-3`;
/// - the session's file keeps the three named and taken, in that order, and nothing to inherit.
#[test]
fn a_first_pull_names_what_the_registration_holds_and_takes_none_of_it() -> Result<(), Failed> {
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
    session.inherits = true;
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
    assert!(!kept.inherits);
    Ok(())
}

/// A first pull whose answer was lost is made again whole: it names what the registration holds by
/// then, though its turn is open already; and the pull after the one answered names none of it.
///
/// Scenario: the client's scripted server, which answers a read of the seat with `task-1` held and
/// drops the pull; answers the next read with `task-1` and `task-2` held, which a door took in
/// between, and the pull with both shown; and the third read with `task-3` held too, which a
/// replica took, and the pull with the same two; a session `ana` that took its registration anew;
/// `munus pull`, three times.
///
/// Expected behavior:
/// - the first is refused `unavailable`, and the session still inherits;
/// - the pulls name `task-1`; then `task-1` and `task-2`; then the same two, all in one turn.
#[test]
fn a_first_pull_whose_answer_was_lost_names_again_all_that_is_held() -> Result<(), Failed> {
    let place = Place::new("pulls-held-again")?;
    let both = pulled(&["task-1", "task-2"]);
    let server = scripted::Scripted::start(vec![
        seat(&[], &["task-1"]),
        scripted::Step::Drop,
        seat(&[], &["task-1", "task-2"]),
        scripted::Step::Answer(200, both.to_string()),
        seat(&[], &["task-1", "task-2", "task-3"]),
        scripted::Step::Answer(200, both.to_string()),
    ]);
    let mut session = at(&place, server.address());
    session.inherits = true;
    let tree = tree_of(&place, &session, once())?;

    let lost = answered(&tree, &["pull"])?;
    let after = place.kept(KEY)?.ok_or("ana's session")?;
    let again = [answered(&tree, &["pull"])?, answered(&tree, &["pull"])?];

    assert_eq!(lost["error"]["reason"], "unavailable", "{lost}");
    assert!(after.inherits);
    let signals: Vec<(Value, Value)> = heard(&server, 6)?
        .into_iter()
        .filter(|(route, _)| route == "signals")
        .map(|(_, body)| (body["pull"]["turn"].clone(), names(&body)))
        .collect();
    let two = json!(["task-1", "task-2"]);
    let named = [json!(["task-1"]), two.clone(), two].map(|tasks| (json!(TURN), tasks));
    assert_eq!(signals, named);
    assert_eq!(
        again.map(|line| line["result"].clone()),
        [both.clone(), both]
    );
    Ok(())
}

/// A first pull answered after a newer session started at its key leaves the newer one's first pull
/// to be made: what its registration holds is still to be shown to it.
///
/// Scenario: the client's scripted server, which answers a read of the seat with `task-1` held, and
/// holds the pull's answer back; a session `ana` that took its registration anew runs `munus pull`;
/// once the server heard the pull, a newer session is written at the key, as `munus register`
/// writes it; then the pull is answered.
///
/// Expected behavior:
/// - the pull prints what it showed, and the newer session still inherits.
#[test]
fn a_first_pull_answered_after_a_newer_start_leaves_that_start_its_own() -> Result<(), Failed> {
    let place = Place::new("pulls-held-newer")?;
    let shown = pulled(&["task-1"]);
    let server = scripted::Scripted::start(vec![
        seat(&[], &["task-1"]),
        scripted::Step::Held(200, shown.to_string()),
    ]);
    let mut session = at(&place, server.address());
    session.inherits = true;
    let tree = tree_of(&place, &session, once())?;
    let mut newer = session;
    newer.nonce = "fedcba9876543210".to_owned();

    let line = std::thread::scope(|scope| -> Result<Value, Failed> {
        let pulling =
            scope.spawn(|| answered(&tree, &["pull"]).map_err(|failed| failed.to_string()));
        heard(&server, 2)?;
        Sessions::at(&place.state())?.write(&newer, &SystemRandom)?;
        server.release();
        Ok(pulling.join().map_err(|_| "the pull panicked")??)
    })?;

    assert_eq!(line["result"], shown, "{line}");
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!((kept.nonce, kept.inherits), (newer.nonce, true));
    Ok(())
}

/// A pull of a replica names nothing the registration holds, which another of its runtimes took;
/// and a first pull with nothing to show is made all the same.
///
/// Scenario: the client's scripted server, which answers each read of the seat: one with `task-1`
/// held, to a session `ana` that joined its registration; one with nothing held, to a session that
/// took it anew, and then one with `task-1` held, which a replica took since; `munus pull` each time.
///
/// Expected behavior:
/// - each pull shows nothing, and the server hears the three reads alone.
#[test]
fn a_pull_names_nothing_that_another_runtime_of_the_registration_took() -> Result<(), Failed> {
    let place = Place::new("pulls-held-joined")?;
    let held = [&["task-1"][..], &[], &["task-1"]].map(|held| seat(&[], held));
    let server = scripted::Scripted::start(held.into());
    let joined = at(&place, server.address());
    let mut anew = joined.clone();
    anew.inherits = true;

    let mut lines = vec![answered(&tree_of(&place, &joined, once())?, &["pull"])?];
    let tree = tree_of(&place, &anew, once())?;
    lines.extend([answered(&tree, &["pull"])?, answered(&tree, &["pull"])?]);

    for line in &lines {
        assert_eq!(line["result"], pulled(&[]), "{line}");
    }
    let routes: Vec<String> = heard(&server, 3)?
        .into_iter()
        .map(|(route, _)| route)
        .collect();
    assert_eq!(routes, ["reads"; 3]);
    Ok(())
}

/// Against a server written before `held`, a pull of new work by a session that started again
/// names what its file names, as it did: here nothing, so it calls nothing after its read.
///
/// Scenario: the client's scripted server, which answers a read of the seat with one task
/// unattended, nothing waiting, and no `held`; a session `ana` that took its registration anew,
/// whose file names no task; `munus pull`.
///
/// Expected behavior:
/// - it prints the turn its next pull opens, with nothing shown;
/// - the server hears the read alone, and the session's file opens no turn.
#[test]
fn a_seat_that_does_not_say_what_is_held_leaves_the_pull_as_it_was() -> Result<(), Failed> {
    let place = Place::new("pulls-held-older")?;
    let older = json!({ "seat": { "unattended": "1", "gated": "0", "waiting": [] } });
    let server = scripted::Scripted::start(vec![scripted::Step::Answer(200, older.to_string())]);
    let mut session = at(&place, server.address());
    session.inherits = true;
    let tree = tree_of(&place, &session, once())?;

    let line = answered(&tree, &["pull"])?;

    assert_eq!(line["result"], pulled(&[]), "{line}");
    assert_eq!(line["result"]["pull"]["turn"], TURN, "{line}");
    assert_eq!(heard(&server, 1)?[0].0, "reads");
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!((kept.open, kept.named), (None, Vec::new()));
    Ok(())
}
