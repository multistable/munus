// SPDX-License-Identifier: Apache-2.0
//! An attend, once the duty before it is met from the session's file: a pull whose answer was lost
//! is pulled again, a take whose answer was lost is settled through `again`, a cursor is
//! reported for each task shown while the run's time leaves the attend its own, and eight pulls
//! unanswered in a row give the attend up.
//! And two rules of an act's retry: a different line is a new act, and a plane's refusal after a
//! lost attempt keeps the retry; and what follows a guard's refusal that says when it admits the
//! act again.

use std::sync::Arc;

use munus_cli::session::{DUTY, STATE_DIR, Sessions};
use munus_cli::{SystemPlane, SystemRandom, World};
use serde_json::{Value, json};
use wire::{Natural, Text};

use super::acts::scripted;
use super::plane::Shared;
use super::{Failed, KEY, Place, answered};

/// Returns the reason a line refused with; null for a result.
fn reason(line: &Value) -> Value {
    (line
        .get("error")
        .and_then(|error| error.get("reason"))
        .cloned())
    .unwrap_or(Value::Null)
}

/// Before it attends a turn whose pull went unanswered, the session pulls again, naming what that
/// pull named; a task that pull lists and no leaf printed is answered to the agent, and nothing is
/// attended until the agent has seen it.
///
/// Scenario: in a place, `munus take task-flaky`, then `munus pull`, which pulls it into the turn
/// `<nonce>-1`, its answer lost the first time, so the turn owes `task-flaky`; then `munus
/// attend`, and `munus attend` again.
///
/// Expected behavior:
/// - the pull answers `unavailable`, and the file keeps the turn open, owing `task-flaky`;
/// - the first attend answers as a pull would, showing `task-flaky`, and the plane is given only
///   the take, the pull and the pull again: no cursor, no attend;
/// - the second attend prints the attend's receipt, after the cursor of `task-flaky`, now
///   printed; the `attend` names `<nonce>-1`;
/// - the file keeps no turn open after it.
#[test]
fn an_attend_pulls_again_what_an_unanswered_pull_named_before_it_attends() -> Result<(), Failed> {
    let place = Place::new("duty")?;
    let tree = place.tree(&[])?;
    let nonce = place.session(KEY).nonce;

    answered(&tree, &["take", "task-flaky"])?;
    let pulled = answered(&tree, &["pull"])?;
    let owing = place.kept(KEY)?.ok_or("ana's session")?;
    let unseen = answered(&tree, &["attend"])?;
    let before = place.plane.order();
    let attended = answered(&tree, &["attend"])?;

    assert_eq!(reason(&pulled), "unavailable");
    assert_eq!(
        (owing.open.clone(), owing.owed()),
        (Some(format!("{nonce}-1")), vec!["task-flaky".to_owned()])
    );
    assert_eq!(
        unseen["result"]["pull"]["shown"][0]["task"], "task-flaky",
        "{unseen}"
    );
    assert_eq!(before, ["act take", "pull", "pull"]);
    assert!(attended["result"]["id"].is_string(), "{attended}");
    assert_eq!(
        place.plane.order(),
        ["act take", "pull", "pull", "cursor", "act attend"]
    );
    let attend: Value = serde_json::from_str(place.plane.given().last().ok_or("an attend")?)?;
    assert_eq!(attend["declared"], json!([format!("{nonce}-1")]));
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.open, None);
    Ok(())
}

/// A take whose answer was lost is settled through `again` before the attend, and the task it
/// holds is then owed a pull where a pull of the turn named it.
///
/// Scenario: in a place, `munus pull task-1`, which opens the turn and shows `task-1`; `munus take
/// task-once`, whose answer the plane loses the first time; then `munus attend`.
///
/// Expected behavior:
/// - the take answers `unsure`, its retry kept;
/// - the attend prints the attend's receipt;
/// - the plane is given, in order: the pull, the take, the take again, the cursor, the attend;
/// - the session keeps no act unsure after it.
#[test]
fn an_unsure_take_is_settled_through_again_before_the_attend() -> Result<(), Failed> {
    let place = Place::new("settled")?;
    let tree = place.tree(&[])?;

    answered(&tree, &["pull", "task-1"])?;
    let took = answered(&tree, &["take", "task-once"])?;
    let attended = answered(&tree, &["attend"])?;

    assert_eq!(reason(&took), "unsure");
    assert!(attended["result"]["id"].is_string(), "{attended}");
    assert_eq!(
        place.plane.order(),
        ["pull", "act take", "again take", "cursor", "act attend"]
    );
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 0);
    Ok(())
}

/// A cursor for the seat's news, run in an open turn, stands for no task the turn showed: the
/// attend still reports each of them.
///
/// Scenario: in a place, `munus pull task-1`, which opens the turn and shows `task-1`; `munus read
/// news` and the cursor it offers; then `munus attend` (§4.6).
///
/// Expected behavior:
/// - the read offers the cursor for the last item last;
/// - the plane is given, in order: the pull, the cursor for the news, the cursor for `task-1`, the
///   attend.
#[test]
fn a_cursor_for_the_news_stands_for_no_task_the_turn_showed() -> Result<(), Failed> {
    let place = Place::new("news")?;
    let tree = place.tree(&[])?;

    answered(&tree, &["pull", "task-1"])?;
    let news = answered(&tree, &["read", "news"])?;
    let offered = (news["next_actions"].as_array())
        .and_then(|offered| offered.last()?["command"].as_str())
        .ok_or("the cursor")?;
    let words: Vec<&str> = offered.split(' ').skip(1).collect();
    let reported = answered(&tree, &words)?;
    let attended = answered(&tree, &["attend"])?;

    assert_eq!(words[..2], ["cursor", "--news"], "{news}");
    assert_eq!(reported["result"], json!({ "news": { "kept": "2" } }));
    assert!(attended["result"]["id"].is_string(), "{attended}");
    assert_eq!(
        place.plane.order(),
        ["pull", "news", "cursor", "act attend"]
    );
    Ok(())
}

/// Eight pulls unanswered in a row while the duty is met give the attend up, and no attend is
/// made.
///
/// Scenario: in a place, `munus take task-dropped`, then `munus pull`, whose answer the plane
/// always loses; then `munus attend`.
///
/// Expected behavior:
/// - the attend answers `unavailable`;
/// - the plane is given the take, the first pull and eight pulls again, and no other act;
/// - the turn stays open, owing `task-dropped`.
#[test]
fn eight_unanswered_pulls_give_the_attend_up() -> Result<(), Failed> {
    let place = Place::new("cap")?;
    let tree = place.tree(&[])?;

    answered(&tree, &["take", "task-dropped"])?;
    answered(&tree, &["pull"])?;
    let attended = answered(&tree, &["attend"])?;

    assert_eq!(reason(&attended), "unavailable");
    let mut pulls = vec!["act take".to_owned()];
    pulls.extend(vec!["pull".to_owned(); DUTY + 1]);
    assert_eq!(place.plane.order(), pulls);
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(kept.owed(), ["task-dropped"]);
    Ok(())
}

/// Against a slow server, the reports of an attend stop once the run's time left is what the attend
/// is kept, and the attend is made: however many tasks the turn showed, a run ends the turn.
///
/// Scenario: a session in its open turn, which printed twenty tasks, at a plane each of whose calls
/// takes 4 seconds of the world's clock; `munus attend`. The same where each call takes 12 seconds
/// and the turn owes a pull of the first task, which is made before the reports.
///
/// Expected behavior:
/// - each attend prints its receipt;
/// - in the first, the plane is given a cursor at 0, at 4 and at 8 seconds, then the attend;
/// - in the second, the pull, then the attend: its time was gone before a cursor;
/// - no turn is open after it, and each task is still named for the next pull.
#[test]
fn an_attend_is_made_though_the_time_left_ends_its_reports() -> Result<(), Failed> {
    let tasks: Vec<String> = (1..=20).map(|n| format!("task-{n}")).collect();
    for (name, takes, owes, calls) in [
        (
            "slow",
            4,
            0,
            &["cursor", "cursor", "cursor", "act attend"][..],
        ),
        ("slower", 12, 1, &["pull", "act attend"]),
    ] {
        let place = Place::new(name)?;
        let mut session = place.session(KEY);
        session.count = 1;
        session.open = Some(format!("{}-1", session.nonce));
        session.named.clone_from(&tasks);
        session.taken.clone_from(&tasks);
        session.shown.clone_from(&tasks);
        session.pulled.clone_from(&tasks);
        session.owed = tasks[..owes].to_vec();
        Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
        let (state, clock) = (place.state(), Arc::clone(&place.plane));
        let tree = munus_cli::tree_in(World::timed(
            move |name| match name {
                STATE_DIR => Some(state.clone().into_os_string()),
                "MUNUS_KEY" => Some(KEY.into()),
                _ => None,
            },
            Some(place.root().to_path_buf()),
            SystemRandom,
            Shared(Arc::clone(&place.plane)),
            move || 1_800_000_000 + takes * clock.order().len() as u64,
        ))?;

        let attended = answered(&tree, &["attend"])?;

        assert!(attended["result"]["id"].is_string(), "{attended}");
        assert_eq!(place.plane.order(), calls, "{name}");
        let kept = place.kept(KEY)?.ok_or("ana's session")?;
        assert_eq!((kept.open, kept.named), (None, tasks.clone()));
    }
    Ok(())
}

/// A different line is a new act, even where an earlier line's answer was lost: only the same
/// line goes through `again`.
///
/// Scenario: in a place, `munus send agent/lost --text first`, whose answer is lost; then `munus
/// send agent/lost --text second`.
///
/// Expected behavior:
/// - the plane is given two acts as never sent, under two ids, and nothing again;
/// - the session keeps both.
#[test]
fn a_different_line_makes_a_new_act() -> Result<(), Failed> {
    let place = Place::new("different")?;
    let tree = place.tree(&[])?;

    let first = answered(&tree, &["send", "agent/lost", "--text", "first"])?;
    let second = answered(&tree, &["send", "agent/lost", "--text", "second"])?;

    assert_ne!(
        first["error"]["details"]["id"],
        second["error"]["details"]["id"]
    );
    assert_eq!(
        (place.plane.given().len(), place.plane.again().len()),
        (2, 0)
    );
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 2);
    Ok(())
}

/// The plane's refusal (409), after an attempt whose answer was lost, is relayed, and the act's
/// retry kept, as only an answer about its id settles an act that may have landed.
///
/// Scenario: the client's scripted server, which drops its first connection and answers the
/// second 409 with the problem `pair`; a session `ana` at its address, the client making two
/// attempts; `munus send agent/bo --text status`.
///
/// Expected behavior:
/// - the send answers `pair`;
/// - the session keeps the act, under its id.
#[test]
fn a_plane_refusal_after_a_lost_attempt_keeps_the_retry() -> Result<(), Failed> {
    let place = Place::new("refused")?;
    let problem = wire::Problem::new(wire::Refusal::pair(), 409, None)?;
    let server = scripted::Scripted::start(vec![
        scripted::Step::Drop,
        scripted::Step::Answer(409, serde_json::to_string(&problem)?),
    ]);
    let mut session = place.session(KEY);
    session.server = format!("http://{}", server.address());
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let state = place.state();
    let tree = munus_cli::tree_in(World::new(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(KEY.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        SystemPlane::trying(std::num::NonZeroU32::new(2).ok_or("two")?),
    ))?;

    let sent = answered(&tree, &["send", "agent/bo", "--text", "status"])?;

    assert_eq!(reason(&sent), "pair", "{sent}");
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(kept.unsure.len(), 1);
    Ok(())
}

/// A refusal by a guard on messages that says from when the guard admits the act is followed by the
/// leaf's help, saying that instant; one that says none by the help alone.
///
/// Scenario: the client's scripted server, which answers 409 with the problem `burst` past `10/1m`,
/// admitted from 120, by the guard `burst`, then with the same past no wait; a session `ana` at its
/// address; `munus send agent/bo --text status`, twice.
///
/// Expected behavior:
/// - the first answers `burst`, its details `{"line":"10/1m","until":"120"}`, and its one next
///   action is `munus send --help`, saying that `send` may be made again from 120;
/// - the second's one next action is `munus send --help`, saying what the help shows, and no time.
#[test]
fn a_refusal_by_a_guard_on_messages_says_when_to_make_the_act_again() -> Result<(), Failed> {
    let place = Place::new("burst")?;
    let past = |until: Option<u64>| -> Result<String, Failed> {
        let refusal =
            wire::Refusal::burst().at_line(&Text::new("10/1m")?, until.map(Natural::from));
        let problem = wire::Problem::new(refusal, 409, Some(Text::new("burst")?))?;
        Ok(serde_json::to_string(&problem)?)
    };
    let server = scripted::Scripted::start(vec![
        scripted::Step::Answer(409, past(Some(120))?),
        scripted::Step::Answer(409, past(None)?),
    ]);
    let mut session = place.session(KEY);
    session.server = format!("http://{}", server.address());
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let state = place.state();
    let tree = munus_cli::tree_in(World::new(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(KEY.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        SystemPlane::default(),
    ))?;

    let first = answered(&tree, &["send", "agent/bo", "--text", "status"])?;
    let second = answered(&tree, &["send", "agent/bo", "--text", "status"])?;

    assert_eq!(reason(&first), "burst", "{first}");
    assert_eq!(
        first["error"]["details"],
        json!({ "line": "10/1m", "until": "120" })
    );
    let help =
        |description: &str| json!([{ "command": "munus send --help", "description": description }]);
    assert_eq!(
        first["next_actions"],
        help(
            "Show the form that `send` takes, to make the act again from 120, in the ledger's seconds, when the guard that refused admits it"
        )
    );
    assert_eq!(
        second["next_actions"],
        help("Show the form and the options that `send` takes")
    );
    Ok(())
}

/// A pull the plane refuses as its turn has ended, whatever the turn's hour, settles that turn and
/// pulls its tasks into the next, so that what it took is shown, never kept unshown.
///
/// Scenario: in a place, `munus take task-late`, then `munus pull`, which the plane refuses in the
/// turn `<nonce>-1` as ended.
///
/// Expected behavior:
/// - the pull prints the turn `<nonce>-2`, showing `task-late`;
/// - the plane is given, in order: the take, the refused pull, the duty's pull, refused alike, and
///   the attend of the ended turn, then the pull into `<nonce>-2`;
/// - the file keeps `<nonce>-2` open, having named `task-late`.
#[test]
fn a_pull_into_a_turn_the_plane_ended_settles_it_and_pulls_into_the_next() -> Result<(), Failed> {
    let place = Place::new("ended")?;
    let tree = place.tree(&[])?;
    let nonce = place.session(KEY).nonce;

    answered(&tree, &["take", "task-late"])?;
    let late = answered(&tree, &["pull"])?;

    assert_eq!(
        late["result"]["pull"]["turn"],
        format!("{nonce}-2"),
        "{late}"
    );
    assert_eq!(late["result"]["pull"]["shown"][0]["task"], "task-late");
    assert_eq!(
        place.plane.order(),
        ["act take", "pull", "pull", "act attend", "pull"]
    );
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(
        (kept.open, kept.named),
        (Some(format!("{nonce}-2")), vec!["task-late".to_owned()])
    );
    Ok(())
}
