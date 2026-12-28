// SPDX-License-Identifier: Apache-2.0
//! An attend ends only what the agent saw, against the client's scripted server: a task the duty's
//! own pull lists and no leaf printed is answered to the agent, and nothing is attended; and after
//! an attend, the session's file stops naming only the tasks the attend ended, as a read of each
//! printed task tells, so a task whose cursor never landed or was never sent, and a task taken on,
//! each stay named for the next pull. A cursor is sent for each printed task, in the order printed,
//! but for one the session answered, refused or gave back, or whose such act is left unsure; one it
//! gave back and took again is printed again first.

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

/// Returns what the next `count` requests `server` heard are: the task of a cursor, or the word of
/// an act.
fn reported(server: &Scripted, count: usize) -> Result<Vec<String>, Failed> {
    (0..count)
        .map(|_| {
            let body: Value = serde_json::from_str(&server.heard().body)?;
            let said = body.pointer("/cursor/task").or_else(|| body.get("act"));
            let said = said.and_then(Value::as_str);
            Ok(said.ok_or("neither a cursor nor an act")?.to_owned())
        })
        .collect()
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

/// Tasks printed out of the head's order: the attend is made once a cursor of each has landed, and
/// neither stays named.
///
/// Scenario: a session in its open turn, holding `task-1` and `task-2`, printed `task-2` then
/// `task-1`; `munus attend`, whose cursors and attend land, and whose reads find both closed.
///
/// Expected behavior:
/// - the attend prints its receipt;
/// - the server hears a cursor of `task-2`, one of `task-1`, then the attend;
/// - the file names no task.
#[test]
fn a_cursor_of_each_printed_task_is_sent_in_the_order_printed() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        cursor()?,
        cursor()?,
        Step::Receipt,
        task(Position::Closed)?,
    ]);
    let (place, tree) = at(
        &server,
        (&["task-1", "task-2"], &["task-2", "task-1"], true),
    )?;

    let attend = answered(&tree, &["attend"])?;

    assert!(attend["result"]["id"].is_string(), "{attend}");
    assert_eq!(reported(&server, 3)?, ["task-2", "task-1", "attend"]);
    let named = place.kept(KEY)?.ok_or("ana's session")?.named;
    assert_eq!(named, Vec::<String>::new());
    Ok(())
}

/// A task the session answered, refused or gave back is reported by no cursor, whether the session
/// took it or a door did for it.
///
/// Scenario: in a place, `munus take task-1` and `munus take task-2`; `munus pull`, which prints
/// both, and `munus pull task-3`, which the session never took; the session answers `task-1`,
/// refuses `task-2`, gives `task-3` back, and attends.
///
/// Expected behavior:
/// - the attend prints its receipt, and is the one call after the three acts: no cursor.
#[test]
fn a_task_the_session_ended_or_gave_back_is_reported_by_no_cursor() -> Result<(), Failed> {
    let place = Place::new("given-back")?;
    let tree = place.tree(&[])?;
    for words in [
        &["take", "task-1"][..],
        &["take", "task-2"],
        &["pull"],
        &["pull", "task-3"],
        &["answer", "task-1", "--text", "done"],
        &["refuse", "task-2", "--reason", "declined"],
        &["release", "task-3"],
    ] {
        let line = answered(&tree, words)?;
        assert_eq!(line["ok"], true, "{line}");
    }

    let attend = answered(&tree, &["attend"])?;

    assert!(attend["result"]["id"].is_string(), "{attend}");
    let order = place.plane.order();
    let ending = order.iter().skip(4).collect::<Vec<_>>();
    assert_eq!(
        ending,
        ["act answer", "act refuse", "act release", "act attend"]
    );
    Ok(())
}

/// A task whose answer, refusal or give-back was left unsure is reported by no cursor, as it may be
/// another's since.
///
/// Scenario: for an answer, a refusal and a give-back, in a place of its own: `munus pull task-1`,
/// and `munus pull task-once` twice, as the plane loses the first answer to each call that names
/// `task-once`; the session makes the act on `task-once`, and attends.
///
/// Expected behavior:
/// - the second pull of `task-once` prints it, and the file counts both tasks printed;
/// - each act answers `unsure`;
/// - each attend prints its receipt, after one cursor, `task-1`'s;
/// - the session's file still keeps each act.
#[test]
fn a_task_whose_act_is_left_unsure_is_reported_by_no_cursor() -> Result<(), Failed> {
    for words in [
        &["answer", "task-once", "--text", "done"][..],
        &["refuse", "task-once", "--reason", "declined"],
        &["release", "task-once"],
    ] {
        let place = Place::new("left-unsure")?;
        let tree = place.tree(&[])?;
        answered(&tree, &["pull", "task-1"])?;
        answered(&tree, &["pull", "task-once"])?;
        let pull = answered(&tree, &["pull", "task-once"])?;
        let shown = place.kept(KEY)?.ok_or("ana's session")?.shown;
        let before = place.plane.order().len();

        let act = answered(&tree, words)?;
        let attend = answered(&tree, &["attend"])?;

        assert_eq!(pull["result"]["pull"]["shown"][0]["task"], "task-once");
        assert_eq!(shown, ["task-1", "task-once"]);
        assert_eq!(act["error"]["reason"], "unsure", "{act}");
        assert!(attend["result"]["id"].is_string(), "{attend}");
        assert_eq!(place.plane.order()[before + 1..], ["cursor", "act attend"]);
        assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 1);
    }
    Ok(())
}

/// A task the session gave back that a later pull of the turn lists, as the plane does while its
/// seat holds the task by another's take, is not counted printed: no cursor reports it.
///
/// Scenario: a session in its open turn that holds `task-2`, printed, and gave `task-1` back;
/// `munus pull`, whose read of the seat finds nothing new and whose answer lists `task-1` and
/// `task-2`; then `munus attend`, whose cursor and attend land, and whose read finds `task-2`
/// closed.
///
/// Expected behavior:
/// - the pull prints its answer, and the file still counts `task-2` alone printed;
/// - the attend prints its receipt;
/// - after the read and the pull, the server hears one cursor, `task-2`'s, then the attend.
#[test]
fn a_task_given_back_that_a_later_pull_lists_is_reported_by_no_cursor() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        seat()?,
        pulled(&format!("{NONCE}-1"), &["task-1", "task-2"])?,
        cursor()?,
        Step::Receipt,
        task(Position::Closed)?,
    ]);
    let (place, tree) = at(&server, (&["task-2"], &["task-2"], true))?;

    let pull = answered(&tree, &["pull"])?;
    let shown = place.kept(KEY)?.ok_or("ana's session")?.shown;
    let attend = answered(&tree, &["attend"])?;

    assert_eq!(pull["ok"], true, "{pull}");
    assert_eq!(shown, ["task-2"]);
    assert!(attend["result"]["id"].is_string(), "{attend}");
    let before: Vec<String> = (0..2).map(|_| server.heard().line).collect();
    assert!(
        before.iter().all(|line| !line.contains("/acts")),
        "{before:?}"
    );
    assert_eq!(reported(&server, 2)?, ["task-2", "attend"]);
    Ok(())
}

/// A task whose pull by name went unanswered, and that a later pull prints, is counted printed,
/// though the session does not name it: its cursor is reported, so it ends with its turn.
///
/// Scenario: a session in its open turn that holds `task-2`, printed; `munus pull task-1`, a task a
/// door took for the session, whose connection drops; `munus pull`, whose read of the seat finds
/// nothing new and whose answer lists both tasks; `munus answer task-2`, which lands; then `munus
/// attend`, whose cursor and attend land.
///
/// Expected behavior:
/// - the pull of `task-1` answers `unavailable`, and the later one's answer is printed;
/// - the file then counts both tasks printed;
/// - the server hears the answer, one cursor, `task-1`'s, then the attend.
#[test]
fn a_task_whose_pull_went_unanswered_and_a_later_pull_prints_is_reported() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        Step::Drop,
        seat()?,
        pulled(&format!("{NONCE}-1"), &["task-1", "task-2"])?,
        Step::Receipt,
        cursor()?,
        Step::Receipt,
    ]);
    let (place, tree) = at(&server, (&["task-2"], &["task-2"], true))?;

    let lost = answered(&tree, &["pull", "task-1"])?;
    let pull = answered(&tree, &["pull"])?;
    let shown = place.kept(KEY)?.ok_or("ana's session")?.shown;
    answered(&tree, &["answer", "task-2", "--text", "done"])?;
    let attend = answered(&tree, &["attend"])?;

    assert_eq!(lost["error"]["reason"], "unavailable", "{lost}");
    assert_eq!(pull["ok"], true, "{pull}");
    assert_eq!(shown, ["task-2", "task-1"]);
    assert!(attend["result"]["id"].is_string(), "{attend}");
    let before: Vec<String> = (0..3).map(|_| server.heard().line).collect();
    assert!(
        before.iter().all(|line| !line.contains("/acts")),
        "{before:?}"
    );
    assert_eq!(reported(&server, 3)?, ["answer", "task-1", "attend"]);
    Ok(())
}

/// A task whose pull went unanswered and that the session then answered, refused or gave back is
/// not counted printed when a later pull lists it, as another may have taken it since.
///
/// Scenario: for an answer, a refusal and a give-back: a session in its open turn that holds
/// `task-2`, printed; `munus pull task-1`, whose connection drops; the act on `task-1`, which lands;
/// then `munus pull`, whose read of the seat finds nothing new and whose answer lists both tasks.
///
/// Expected behavior:
/// - each act lands, and each later pull's answer is printed;
/// - the file still counts `task-2` alone printed.
#[test]
fn a_task_given_up_after_its_pull_went_unanswered_is_not_counted_printed() -> Result<(), Failed> {
    for words in [
        &["answer", "task-1", "--text", "done"][..],
        &["refuse", "task-1", "--reason", "declined"],
        &["release", "task-1"],
    ] {
        let server = Scripted::start(vec![
            Step::Drop,
            Step::Receipt,
            seat()?,
            pulled(&format!("{NONCE}-1"), &["task-1", "task-2"])?,
        ]);
        let (place, tree) = at(&server, (&["task-2"], &["task-2"], true))?;

        answered(&tree, &["pull", "task-1"])?;
        let act = answered(&tree, words)?;
        let pull = answered(&tree, &["pull"])?;

        assert_eq!((&act["ok"], &pull["ok"]), (&true.into(), &true.into()));
        let shown = place.kept(KEY)?.ok_or("ana's session")?.shown;
        assert_eq!(shown, ["task-2"], "{words:?}");
    }
    Ok(())
}

/// A task the session took and gave back, whose pull by name then went unanswered, is not counted
/// printed when a later pull lists it, as another may have taken it since: no cursor reports it.
///
/// Scenario: a session in its open turn that holds `task-2`, printed; `munus take task-1` and
/// `munus release task-1`, which land; `munus pull task-1`, whose connection drops; `munus pull`,
/// whose read of the seat finds nothing new and whose answer lists both tasks; then `munus attend`,
/// whose cursor and attend land, and whose read finds `task-2` closed.
///
/// Expected behavior:
/// - the pull of `task-1` answers `unavailable`, and the later one's answer is printed;
/// - the file still counts `task-2` alone printed;
/// - after the first five calls, the server hears one cursor, `task-2`'s, then the attend.
#[test]
fn a_task_given_back_then_pulled_by_name_unanswered_is_reported_by_no_cursor() -> Result<(), Failed>
{
    let server = Scripted::start(vec![
        Step::Receipt,
        Step::Receipt,
        Step::Drop,
        seat()?,
        pulled(&format!("{NONCE}-1"), &["task-1", "task-2"])?,
        cursor()?,
        Step::Receipt,
        task(Position::Closed)?,
    ]);
    let (place, tree) = at(&server, (&["task-2"], &["task-2"], true))?;

    let took = answered(&tree, &["take", "task-1"])?;
    let gave = answered(&tree, &["release", "task-1"])?;
    let lost = answered(&tree, &["pull", "task-1"])?;
    let pull = answered(&tree, &["pull"])?;
    let shown = place.kept(KEY)?.ok_or("ana's session")?.shown;
    let attend = answered(&tree, &["attend"])?;

    assert_eq!(lost["error"]["reason"], "unavailable", "{lost}");
    assert_eq!(shown, ["task-2"]);
    for landed in [&took, &gave, &pull, &attend] {
        assert_eq!(landed["ok"], true, "{landed}");
    }
    for _ in 0..5 {
        server.heard();
    }
    assert_eq!(reported(&server, 2)?, ["task-2", "attend"]);
    Ok(())
}

/// A task given back and taken again is printed again before the turn is attended, and then ends
/// with it.
///
/// Scenario: in a place, `munus take task-1` and `munus pull`; the session gives the task back,
/// takes it again, and attends twice.
///
/// Expected behavior:
/// - the first attend answers as a pull would, showing `task-1`, and makes no cursor and no attend;
/// - the second makes the cursor of it, then the attend, and prints its receipt.
#[test]
fn a_task_given_back_and_taken_again_is_printed_again_before_the_attend() -> Result<(), Failed> {
    let place = Place::new("taken-again")?;
    let tree = place.tree(&[])?;
    for words in [
        &["take", "task-1"][..],
        &["pull"],
        &["release", "task-1"],
        &["take", "task-1"],
    ] {
        let line = answered(&tree, words)?;
        assert_eq!(line["ok"], true, "{line}");
    }

    let unseen = answered(&tree, &["attend"])?;
    let between = place.plane.order().len();
    let attended = answered(&tree, &["attend"])?;

    let shown = &unseen["result"]["pull"]["shown"];
    assert_eq!(shown[0]["task"], "task-1", "{unseen}");
    assert!(attended["result"]["id"].is_string(), "{attended}");
    let order = place.plane.order();
    assert_eq!(order[4..between], ["pull"]);
    assert_eq!(order[between..], ["cursor", "act attend"]);
    Ok(())
}

/// The first cursor that comes to no answer is the last sent, and the attend is made all the same:
/// each task it did not end stays named.
///
/// Scenario: a session in its open turn, holding `task-1`, `task-2` and `task-3`, printed in that
/// order; `munus attend`, whose first cursor lands, whose second's connection is closed at once,
/// whose attend lands, and whose reads find `task-1` closed and the others still taken.
///
/// Expected behavior:
/// - the attend prints its receipt;
/// - the server hears a cursor of `task-1`, one of `task-2`, then the attend, and none of `task-3`;
/// - the file names `task-2` and `task-3`.
#[test]
fn a_cursor_with_no_answer_is_the_last_sent_and_the_attend_is_made() -> Result<(), Failed> {
    let tasks = ["task-1", "task-2", "task-3"];
    let server = Scripted::start(vec![
        cursor()?,
        Step::Drop,
        Step::Receipt,
        task(Position::Closed)?,
        task(Position::Taken)?,
    ]);
    let (place, tree) = at(&server, (&tasks, &tasks, true))?;

    let attend = answered(&tree, &["attend"])?;

    assert!(attend["result"]["id"].is_string(), "{attend}");
    assert_eq!(reported(&server, 3)?, ["task-1", "task-2", "attend"]);
    let named = place.kept(KEY)?.ok_or("ana's session")?.named;
    assert_eq!(named, ["task-2", "task-3"]);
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
