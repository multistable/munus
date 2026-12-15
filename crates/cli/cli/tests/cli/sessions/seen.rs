// SPDX-License-Identifier: Apache-2.0
//! An attend ends only what the agent saw, against the client's scripted server: a task the duty's
//! own pull lists and no leaf printed is answered to the agent, and nothing is attended; and after
//! an attend, the session's file stops naming only the tasks the attend ended, as a read of each
//! printed task tells, so a cursor that never landed, a task printed out of the head's order, and
//! a task taken on each stay named for the next pull.

use munus_cli::session::{STATE_DIR, Session, Sessions};
use munus_cli::{SystemPlane, SystemRandom, World};
use serde_json::Value;
use wire::{
    CursorKept, MessageSeen, Natural, Position, PullKept, SeatSeen, Seen, Shown, Signalled,
    TaskSeen, Text,
};

use super::acts::scripted::{Scripted, Step};
use super::{Failed, KEY, Place, answered};

/// The nonce of a place's session.
const NONCE: &str = "0123456789abcdef";

/// Returns a place whose session `ana`, at `server`'s address, holds `named`, has printed
/// `shown`, and has its first turn open where `open` says, with the tree of a
/// client that makes one attempt of each call.
pub fn at(
    server: &Scripted,
    (named, shown, open): (&[&str], &[&str], bool),
) -> Result<(Place, munus_cli::Tree), Failed> {
    let place = Place::new("seen")?;
    let mut session: Session = place.session(KEY);
    session.server = format!("http://{}", server.address());
    let texts =
        |tasks: &[&str]| -> Vec<String> { tasks.iter().map(|task| (*task).to_owned()).collect() };
    session.named = texts(named);
    session.taken = texts(named);
    session.shown = texts(shown);
    if open {
        session.count = 1;
        session.open = Some(format!("{}-1", session.nonce));
    }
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
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    ))?;
    Ok((place, tree))
}

/// Returns the answer of 200 carrying `value`.
fn answer(value: &Value) -> Step {
    Step::Answer(200, value.to_string())
}

/// Returns a pull's answer in the turn `turn` that lists `tasks`.
fn pulled(turn: &str, tasks: &[&str]) -> Result<Step, Failed> {
    let shown = (tasks.iter())
        .map(|task| {
            Ok(Shown::new(
                Text::new(task)?,
                MessageSeen::new(Text::new("agent/bo")?),
            ))
        })
        .collect::<Result<Vec<Shown>, wire::Error>>()?;
    Ok(answer(&serde_json::to_value(Signalled::Pull(
        PullKept::new(Text::new(turn)?, shown),
    ))?))
}

/// Returns what a read of a task at `position` answers.
fn task(position: Position) -> Result<Step, Failed> {
    Ok(answer(&serde_json::to_value(Seen::Task(TaskSeen::new(
        position,
    )))?))
}

/// Returns what a read of a seat where nothing waits answers.
fn seat() -> Result<Step, Failed> {
    Ok(answer(&serde_json::to_value(Seen::Seat(SeatSeen::new(
        Natural::from(0),
        Natural::from(0),
    )))?))
}

/// Returns what a cursor answers.
fn cursor() -> Result<Step, Failed> {
    Ok(answer(&serde_json::to_value(Signalled::Cursor(
        CursorKept::new(Some(Natural::from(1))),
    ))?))
}

/// After a pull whose answer was lost, an attend answers with the task its duty's pull lists and no
/// leaf printed, and makes no attend and moves no cursor.
///
/// Scenario: a session holding `task-1`; `munus pull`, whose read of the seat finds nothing new
/// and whose pull's connection drops; then `munus attend`, whose pull again lists `task-1`.
///
/// Expected behavior:
/// - the pull answers `unavailable`;
/// - the attend answers as a pull would, showing `task-1`;
/// - the server hears three calls: the read, the pull and the pull again, and no cursor or act;
/// - the file now counts `task-1` printed.
#[test]
fn a_lost_pull_then_an_attend_answers_the_unseen_task_and_attends_nothing() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        seat()?,
        Step::Drop,
        pulled(&format!("{NONCE}-1"), &["task-1"])?,
    ]);
    let (place, tree) = at(&server, (&["task-1"], &[], false))?;

    let pull = answered(&tree, &["pull"])?;
    let attend = answered(&tree, &["attend"])?;

    assert_eq!(pull["error"]["reason"], "unavailable", "{pull}");
    assert_eq!(
        attend["result"]["pull"]["shown"][0]["task"], "task-1",
        "{attend}"
    );
    let heard: Vec<String> = (0..3).map(|_| server.heard().line).collect();
    assert!(
        heard.iter().all(|line| !line.contains("/acts")),
        "{heard:?}"
    );
    assert_eq!(server.rest().len(), 0);
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.shown, ["task-1"]);
    Ok(())
}

/// A cursor that never lands, then an attend: the task the attend did not end stays named, and
/// the next pull shows it.
///
/// Scenario: a session in its open turn, holding `task-1`, printed; `munus attend`, whose cursor's
/// connection drops, whose attend lands, and whose read of `task-1` finds it still taken; then `munus
/// pull`.
///
/// Expected behavior:
/// - the attend prints its receipt, and the file still names `task-1`;
/// - the pull shows `task-1` in the next turn.
#[test]
fn a_cursor_that_never_lands_leaves_the_task_named_for_the_next_pull() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        Step::Drop,
        Step::Receipt,
        task(Position::Taken)?,
        seat()?,
        pulled(&format!("{NONCE}-2"), &["task-1"])?,
    ]);
    let (place, tree) = at(&server, (&["task-1"], &["task-1"], true))?;

    let attend = answered(&tree, &["attend"])?;
    let named = place.kept(KEY)?.ok_or("ana's session")?.named;
    let pull = answered(&tree, &["pull"])?;

    assert!(attend["result"]["id"].is_string(), "{attend}");
    assert_eq!(named, ["task-1"]);
    assert_eq!(
        pull["result"]["pull"]["shown"][0]["task"], "task-1",
        "{pull}"
    );
    Ok(())
}

/// Tasks printed out of the head's order: the attend ends the one the cursor passed, and the other
/// stays named.
///
/// Scenario: a session in its open turn, holding `task-1` and `task-2`, printed `task-2` then
/// `task-1`; `munus attend`, whose cursor goes through `task-1`, whose attend lands, and whose reads
/// find `task-2` still taken and `task-1` closed.
///
/// Expected behavior:
/// - the attend prints its receipt;
/// - the file names `task-2` alone.
#[test]
fn tasks_printed_out_of_order_keep_the_one_the_cursor_did_not_pass() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        cursor()?,
        Step::Receipt,
        task(Position::Taken)?,
        task(Position::Closed)?,
    ]);
    let (place, tree) = at(
        &server,
        (&["task-1", "task-2"], &["task-2", "task-1"], true),
    )?;

    let attend = answered(&tree, &["attend"])?;

    assert!(attend["result"]["id"].is_string(), "{attend}");
    let cursor: Value = serde_json::from_str(&server.heard().body)?;
    assert_eq!(cursor["cursor"]["task"], "task-1");
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.named, ["task-2"]);
    Ok(())
}

/// A task taken on with `report` is not ended by the attend, and stays named.
///
/// Scenario: a session in its open turn, holding `task-1`, printed; `munus report task-1`, which
/// lands; then `munus attend`, whose cursor and attend land, and whose read finds `task-1` working.
///
/// Expected behavior:
/// - the attend prints its receipt;
/// - the file still names `task-1`.
#[test]
fn a_task_taken_on_with_report_stays_named() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        Step::Receipt,
        cursor()?,
        Step::Receipt,
        task(Position::Working)?,
    ]);
    let (place, tree) = at(&server, (&["task-1"], &["task-1"], true))?;

    let report = answered(&tree, &["report", "task-1"])?;
    let attend = answered(&tree, &["attend"])?;

    assert!(report["result"]["id"].is_string(), "{report}");
    assert!(attend["result"]["id"].is_string(), "{attend}");
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.named, ["task-1"]);
    Ok(())
}
