// SPDX-License-Identifier: Apache-2.0
//! What a pull names once an answer was lost: a pull whose answer was lost, or that no server
//! heard, is made again naming the same tasks and any taken since; a take whose answer was lost
//! and that landed is named by the next pull once `munus again` settles it.

use std::sync::atomic::{AtomicUsize, Ordering};

use munus_cli::{Call, Plane, SystemPlane, Unanswered};
use serde_json::json;
use wire::{Act, Read, Receipt, Seen, Signal, Signalled, Until, Waited};

use super::super::{Failed, KEY, Place, answered};
use super::{TURN, at, heard, names, once, pulled, scripted, seat, tree_of};

/// The client of munus over HTTP, whose first pull no server hears: it is unreached, as where no
/// connection was made.
struct Deaf {
    /// The client.
    plane: SystemPlane,
    /// How many pulls it was given.
    pulls: AtomicUsize,
}

impl Plane for Deaf {
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        self.plane.act(call, act)
    }

    fn again(&self, call: &Call<'_>, retry: &client::Retry) -> Result<Receipt, Unanswered> {
        self.plane.again(call, retry)
    }

    fn signal(&self, call: &Call<'_>, signal: &Signal) -> Result<Signalled, Unanswered> {
        if self.pulls.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(Unanswered::Unreached);
        }
        self.plane.signal(call, signal)
    }

    fn read(&self, call: &Call<'_>, read: &Read) -> Result<Seen, Unanswered> {
        self.plane.read(call, read)
    }

    fn wait(
        &self,
        call: &Call<'_>,
        read: &Read,
        until: (u16, Until),
    ) -> Result<Waited, Unanswered> {
        self.plane.wait(call, read, until)
    }

    fn ready(&self, call: &Call<'_>) -> Result<(), Unanswered> {
        self.plane.ready(call)
    }

    fn health(&self, call: &Call<'_>) -> Result<wire::Health, Unanswered> {
        self.plane.health(call)
    }
}

/// A pull whose answer was lost is made again naming the same tasks, and any taken since.
///
/// Scenario: the client's scripted server, which answers a read of the seat with `task-1` waiting
/// and its take with a receipt, then drops the pull; then answers a read with `task-2` waiting,
/// its take, and the pull with both shown; `munus pull`, twice.
///
/// Expected behavior:
/// - the first is refused `unavailable`, its pull into the turn `0123456789abcdef-1` naming
///   `task-1`, and the session's file then names `task-1` in that turn;
/// - the second pull is into the same turn and names `task-1`, then `task-2`;
/// - it prints both shown, and the file names both.
#[test]
fn a_pull_whose_answer_was_lost_is_made_again_naming_its_tasks_and_more() -> Result<(), Failed> {
    let place = Place::new("pull-lost")?;
    let shown = pulled(&["task-1", "task-2"]);
    let server = scripted::Scripted::start(vec![
        seat(&["task-1"]),
        scripted::Step::Receipt,
        scripted::Step::Drop,
        seat(&["task-2"]),
        scripted::Step::Receipt,
        scripted::Step::Answer(200, shown.to_string()),
    ]);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    let lost = answered(&tree, &["pull"])?;
    let between = place.kept(KEY)?.ok_or("ana's session")?;
    let again = answered(&tree, &["pull"])?;

    assert_eq!(lost["error"]["reason"], "unavailable", "{lost}");
    assert_eq!(
        (between.open.as_deref(), between.named),
        (Some(TURN), vec!["task-1".to_owned()])
    );
    let calls = heard(&server, 6)?;
    assert_eq!(names(&calls[2].1), json!(["task-1"]));
    assert_eq!(
        (&calls[5].1["pull"]["turn"], names(&calls[5].1)),
        (&json!(TURN), json!(["task-1", "task-2"]))
    );
    assert_eq!(again["result"], shown, "{again}");
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(kept.named, ["task-1", "task-2"]);
    Ok(())
}

/// A pull that no server heard is made again naming the same tasks, and any taken since.
///
/// Scenario: the client's scripted server, which answers a read of the seat with `task-1` waiting
/// and its take, then a read with `task-2` waiting, its take, and a pull with both shown; a client
/// that reaches no server with its first pull; `munus pull`, twice.
///
/// Expected behavior:
/// - the first is refused `not_running`, and the server hears no pull of it;
/// - the second pull names `task-1`, then `task-2`, and prints both shown.
#[test]
fn a_pull_no_server_heard_is_made_again_naming_its_tasks_and_more() -> Result<(), Failed> {
    let place = Place::new("pull-unheard")?;
    let shown = pulled(&["task-1", "task-2"]);
    let server = scripted::Scripted::start(vec![
        seat(&["task-1"]),
        scripted::Step::Receipt,
        seat(&["task-2"]),
        scripted::Step::Receipt,
        scripted::Step::Answer(200, shown.to_string()),
    ]);
    let deaf = Deaf {
        plane: once(),
        pulls: AtomicUsize::new(0),
    };
    let tree = tree_of(&place, &at(&place, server.address()), deaf)?;

    let unheard = answered(&tree, &["pull"])?;
    let again = answered(&tree, &["pull"])?;

    assert_eq!(unheard["error"]["reason"], "not_running", "{unheard}");
    let calls = heard(&server, 5)?;
    let routes: Vec<&str> = calls.iter().map(|(route, _)| route.as_str()).collect();
    assert_eq!(routes, ["reads", "acts", "reads", "acts", "signals"]);
    assert_eq!(names(&calls[4].1), json!(["task-1", "task-2"]));
    assert_eq!(again["result"], shown, "{again}");
    Ok(())
}

/// A take whose answer was lost and that landed is named by the next pull, once `munus again`
/// settles it.
///
/// Scenario: the client's scripted server, which answers a read of the seat with `task-1` waiting,
/// drops its take, answers the take sent again with its receipt, then a read with nothing waiting
/// and a pull with `task-1` shown; `munus pull`, `munus again <id>` with the take's id, then
/// `munus pull`.
///
/// Expected behavior:
/// - the first pull is refused `unsure`, naming the take's id, and sends no pull;
/// - once settled, the session's file names `task-1` and keeps it taken, with no act unsure;
/// - the last pull names `task-1`, and prints it shown.
#[test]
fn a_take_whose_answer_was_lost_and_that_landed_is_named_once_settled() -> Result<(), Failed> {
    let place = Place::new("take-lost")?;
    let shown = pulled(&["task-1"]);
    let server = scripted::Scripted::start(vec![
        seat(&["task-1"]),
        scripted::Step::Drop,
        scripted::Step::Receipt,
        seat(&[]),
        scripted::Step::Answer(200, shown.to_string()),
    ]);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    let lost = answered(&tree, &["pull"])?;
    let id = lost["error"]["details"]["id"]
        .as_str()
        .ok_or("the take's id")?;
    let settled = answered(&tree, &["again", id])?;
    let between = place.kept(KEY)?.ok_or("ana's session")?;
    let pull = answered(&tree, &["pull"])?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    assert_eq!(settled["ok"], true, "{settled}");
    assert_eq!(
        (between.named, between.taken, between.unsure.len()),
        (vec!["task-1".to_owned()], vec!["task-1".to_owned()], 0)
    );
    let calls = heard(&server, 5)?;
    let routes: Vec<&str> = calls.iter().map(|(route, _)| route.as_str()).collect();
    assert_eq!(routes, ["reads", "acts", "acts", "reads", "signals"]);
    assert_eq!(names(&calls[4].1), json!(["task-1"]));
    assert_eq!(pull["result"], shown, "{pull}");
    Ok(())
}

/// Of two waiting tasks, the first taken and the second's take lost, the next pull names both once
/// the second is settled.
///
/// Scenario: the client's scripted server, which answers a read of the seat with `task-1` and
/// `task-2` waiting, the take of `task-1` with its receipt, drops the take of `task-2`, answers it
/// sent again with its receipt, then a read with nothing waiting and a pull with both shown;
/// `munus pull`, `munus again <id>` with the second take's id, then `munus pull`.
///
/// Expected behavior:
/// - the first pull is refused `unsure` and sends no pull, the session's file naming `task-1`;
/// - once settled, the file names `task-1`, then `task-2`;
/// - the last pull names `task-1`, then `task-2`, and prints both shown.
#[test]
fn of_two_waiting_tasks_the_second_take_lost_the_next_pull_names_both() -> Result<(), Failed> {
    let place = Place::new("second-lost")?;
    let shown = pulled(&["task-1", "task-2"]);
    let server = scripted::Scripted::start(vec![
        seat(&["task-1", "task-2"]),
        scripted::Step::Receipt,
        scripted::Step::Drop,
        scripted::Step::Receipt,
        seat(&[]),
        scripted::Step::Answer(200, shown.to_string()),
    ]);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    let lost = answered(&tree, &["pull"])?;
    let first = place.kept(KEY)?.ok_or("ana's session")?;
    let id = lost["error"]["details"]["id"]
        .as_str()
        .ok_or("the take's id")?;
    answered(&tree, &["again", id])?;
    let both = place.kept(KEY)?.ok_or("ana's session")?;
    let pull = answered(&tree, &["pull"])?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    assert_eq!(first.named, ["task-1"]);
    assert_eq!(both.named, ["task-1", "task-2"]);
    let calls = heard(&server, 6)?;
    let routes: Vec<&str> = calls.iter().map(|(route, _)| route.as_str()).collect();
    assert_eq!(
        routes,
        ["reads", "acts", "acts", "acts", "reads", "signals"]
    );
    assert_eq!(names(&calls[5].1), json!(["task-1", "task-2"]));
    assert_eq!(pull["result"], shown, "{pull}");
    Ok(())
}
