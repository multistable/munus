// SPDX-License-Identifier: Apache-2.0
//! A take that loses a race fails no pull: a task that has ended, or that another holds, is passed
//! over, and every task the session holds in its open turn is named; and two pulls of one session
//! at once each end well, naming nothing the session does not hold.

use std::sync::{Arc, Barrier, Mutex, PoisonError};

use munus_cli::{Call, Plane, Unanswered};
use serde_json::{Value, json};
use wire::{
    Act, Problem, Read, Receipt, Refusal, Seen, Signal, Signalled, Text, Thing, Until, Waited,
};

use super::super::{Failed, KEY, Place, answered};
use super::{TURN, at, heard, names, once, pulled, scripted, seat, tree_of};

/// The stop the plane gives a take of a task another holds, a code its registry does not hold.
const ANOTHER_S: &str =
    "the plane refused the act `taken`, a code the wire's registry does not hold";

/// A pull passes over a task whose take is refused as ended or as another's, and names every task
/// the session holds in its open turn, not only those it took.
///
/// Scenario: `ana`'s session with the turn `0123456789abcdef-1` open, naming `task-0`, which it
/// took; the client's scripted server, which answers a read of the seat with `task-1`, `task-2`
/// and `task-3` waiting, refuses the take of `task-1` `closed` and that of `task-2` as not built,
/// another holding it, answers the take of `task-3` with its receipt, and the pull with `task-0`
/// and `task-3` shown; `munus pull`.
///
/// Expected behavior:
/// - it prints what the pull answered;
/// - the pull names `task-0`, then `task-3`;
/// - the session's file names those two, keeps `task-0` and `task-3` taken, and no act unsure.
#[test]
fn a_take_that_loses_a_race_is_passed_over_and_every_held_task_is_named() -> Result<(), Failed> {
    let place = Place::new("raced")?;
    let problem = |refusal: Refusal, status: u16| -> Result<scripted::Step, Failed> {
        let written = serde_json::to_string(&Problem::new(refusal, status, None)?)?;
        Ok(scripted::Step::Answer(status, written))
    };
    let shown = pulled(&["task-0", "task-3"]);
    let server = scripted::Scripted::start(vec![
        seat(&["task-1", "task-2", "task-3"]),
        problem(Refusal::closed(), 409)?,
        problem(Refusal::not_built(&Text::new(ANOTHER_S)?), 501)?,
        scripted::Step::Receipt,
        scripted::Step::Answer(200, shown.to_string()),
    ]);
    let mut session = at(&place, server.address());
    session.count = 1;
    session.open = Some(TURN.to_owned());
    session.named = vec!["task-0".to_owned()];
    session.taken = vec!["task-0".to_owned()];
    let tree = tree_of(&place, &session, once())?;

    let line = answered(&tree, &["pull"])?;

    assert_eq!(line["result"], shown, "{line}");
    let calls = heard(&server, 5)?;
    assert_eq!(names(&calls[4].1), json!(["task-0", "task-3"]));
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(
        (kept.named, kept.taken, kept.unsure.len()),
        (
            vec!["task-0".to_owned(), "task-3".to_owned()],
            vec!["task-0".to_owned(), "task-3".to_owned()],
            0
        )
    );
    Ok(())
}

/// A plane on which one task waits, `task-1`, until a take lands: a read of the seat meets the
/// other pull's at a barrier before it answers, so two pulls read before either takes; a second
/// take of it is refused as one its taker holds already, as the plane stops on it, and a take
/// sent again under the id of one that landed is answered as recorded; a pull shows each task it
/// names that was taken.
#[derive(Default)]
struct Racing {
    /// The tasks taken.
    taken: Mutex<Vec<String>>,
    /// The ids of the takes that landed, which a take sent again is answered as.
    ids: Mutex<Vec<String>>,
    /// What each pull named.
    pulls: Mutex<Vec<Vec<String>>>,
}

/// The racing plane, as each of two worlds holds it, with the barrier its reads meet at.
struct Raced(Arc<Racing>, Arc<Barrier>);

impl Plane for Raced {
    fn act(&self, _: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        let task = (act.declared.first())
            .and_then(|pair| pair.get(1))
            .and_then(Value::as_str);
        let mut taken = self.0.taken.lock().unwrap_or_else(PoisonError::into_inner);
        match task {
            Some(task) if !taken.iter().any(|one| one == task) => {
                taken.push(task.to_owned());
                (self.0.ids.lock().unwrap_or_else(PoisonError::into_inner))
                    .push(act.id.as_str().to_owned());
                Receipt::new(act).map_err(|error| Unanswered::Fault(error.to_string()))
            }
            _ => {
                let stop = Text::new("a take of a task its taker holds already, a repeated hand")
                    .map_err(|error| Unanswered::Fault(error.to_string()))?;
                Err(Unanswered::Refused {
                    refusal: Box::new(Refusal::not_built(&stop)),
                    kept: false,
                })
            }
        }
    }

    fn again(&self, call: &Call<'_>, retry: &client::Retry) -> Result<Receipt, Unanswered> {
        let act: Act = serde_json::from_str(retry.body())
            .map_err(|error| Unanswered::Fault(error.to_string()))?;
        let landed = (self.0.ids.lock().unwrap_or_else(PoisonError::into_inner))
            .contains(&act.id.as_str().to_owned());
        if landed {
            return Receipt::new(&act).map_err(|error| Unanswered::Fault(error.to_string()));
        }
        self.act(call, &act)
    }

    fn signal(&self, _: &Call<'_>, signal: &Signal) -> Result<Signalled, Unanswered> {
        let Signal::Pull(pull) = signal else {
            return Err(Unanswered::Unreached);
        };
        let named: Vec<String> = pull
            .tasks
            .iter()
            .map(|task| task.as_str().to_owned())
            .collect();
        let taken = self
            .0
            .taken
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let shown: Vec<&String> = named.iter().filter(|task| taken.contains(task)).collect();
        (self.0.pulls.lock().unwrap_or_else(PoisonError::into_inner)).push(named.clone());
        let answer = json!({ "pull": { "turn": pull.turn.as_str(), "shown": shown.iter().map(|task| json!({ "task": task, "message": { "author": "agent/bo" } })).collect::<Vec<_>>() } });
        serde_json::from_value(answer).map_err(|error| Unanswered::Fault(error.to_string()))
    }

    fn read(&self, _: &Call<'_>, read: &Read) -> Result<Seen, Unanswered> {
        if !matches!(read.of, Thing::Seat(_)) {
            return Err(Unanswered::Unreached);
        }
        self.1.wait();
        let taken = self
            .0
            .taken
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let waiting: Vec<&str> = ["task-1"]
            .into_iter()
            .filter(|task| !taken.iter().any(|one| one == task))
            .collect();
        let seen = json!({ "seat": { "unattended": waiting.len().to_string(), "gated": "0", "waiting": waiting } });
        serde_json::from_value(seen).map_err(|error| Unanswered::Fault(error.to_string()))
    }

    fn wait(&self, _: &Call<'_>, _: &Read, _: (u16, Until)) -> Result<Waited, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn ready(&self, _: &Call<'_>) -> Result<(), Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn health(&self, _: &Call<'_>) -> Result<wire::Health, Unanswered> {
        Err(Unanswered::Unreached)
    }
}

/// Two pulls of one session at once each end well, and between them the task is taken once and
/// named, and no pull names a task the session does not hold.
///
/// Scenario: a plane on which `task-1` waits, whose reads of the seat meet so that both pulls see
/// it waiting before either takes it, and which refuses the second take as one its taker holds
/// already; `ana`'s session; `munus pull` twice at once, each in a world of its own.
///
/// Expected behavior:
/// - each pull prints its result;
/// - one take lands, and some pull names `task-1`, and none names another task;
/// - the session's file keeps the one turn `0123456789abcdef-1` open, names `task-1`, keeps it
///   taken, and holds no act unsure.
#[test]
fn two_pulls_of_one_session_at_once_each_end_well() -> Result<(), Failed> {
    let place = Place::new("at-once")?;
    let racing = Arc::new(Racing::default());
    let barrier = Arc::new(Barrier::new(2));
    let session = place.session(KEY);
    let trees = [
        tree_of(
            &place,
            &session,
            Raced(Arc::clone(&racing), Arc::clone(&barrier)),
        )?,
        tree_of(
            &place,
            &session,
            Raced(Arc::clone(&racing), Arc::clone(&barrier)),
        )?,
    ];

    let lines: Vec<Result<Value, String>> = std::thread::scope(|scope| {
        let pulling: Vec<_> = (trees.iter())
            .map(|tree| {
                scope.spawn(|| answered(tree, &["pull"]).map_err(|error| error.to_string()))
            })
            .collect();
        pulling
            .into_iter()
            .map(|pull| {
                pull.join()
                    .unwrap_or_else(|_| Err("a pull panicked".to_owned()))
            })
            .collect()
    });

    for line in &lines {
        let line = line.as_ref().map_err(String::as_str)?;
        assert_eq!(line["ok"], true, "{line}");
    }
    let taken = racing
        .taken
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(taken, ["task-1"]);
    let pulls = racing
        .pulls
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert!(pulls.iter().any(|named| named == &["task-1"]), "{pulls:?}");
    assert!(
        pulls.iter().flatten().all(|task| task == "task-1"),
        "{pulls:?}"
    );
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(
        (
            kept.open.as_deref(),
            kept.count,
            kept.named,
            kept.taken,
            kept.unsure.len()
        ),
        (
            Some(TURN),
            1,
            vec!["task-1".to_owned()],
            vec!["task-1".to_owned()],
            0
        )
    );
    Ok(())
}

/// A pull refused `not_held` is made again a task at a time, as that reason's fix says, each task
/// refused given up, then once more naming the rest; and a task the session answers is named no
/// more.
///
/// Scenario: `ana`'s session with the turn `0123456789abcdef-1` open, naming `task-0`, `task-1` and
/// `task-2`, each taken; the client's scripted server, which answers a read of the seat with
/// nothing waiting, refuses the pull of the three `not_held`, shows `task-0` alone, refuses
/// `task-1` alone `not_held`, shows `task-2` alone, shows `task-0` and `task-2` together, then
/// answers an act with its receipt; `munus pull`, then `munus answer task-2 --text done`.
///
/// Expected behavior:
/// - the pulls name all three, then each alone, then `task-0` and `task-2`;
/// - the pull prints what the last pull answered;
/// - the session's file then names `task-0` and `task-2`, and once `task-2` is answered,
///   `task-0` alone.
#[test]
fn a_pull_refused_not_held_gives_up_each_task_refused_alone() -> Result<(), Failed> {
    let place = Place::new("not-held")?;
    let not_held = serde_json::to_string(&Problem::new(Refusal::not_held(), 409, None)?)?;
    let both = pulled(&["task-0", "task-2"]);
    let server = scripted::Scripted::start(vec![
        seat(&[]),
        scripted::Step::Answer(409, not_held.clone()),
        scripted::Step::Answer(200, pulled(&["task-0"]).to_string()),
        scripted::Step::Answer(409, not_held),
        scripted::Step::Answer(200, pulled(&["task-2"]).to_string()),
        scripted::Step::Answer(200, both.to_string()),
        scripted::Step::Receipt,
    ]);
    let held: Vec<String> = ["task-0", "task-1", "task-2"].map(str::to_owned).to_vec();
    let mut session = at(&place, server.address());
    session.count = 1;
    session.open = Some(TURN.to_owned());
    session.named.clone_from(&held);
    session.taken = held;
    let tree = tree_of(&place, &session, once())?;

    let line = answered(&tree, &["pull"])?;
    let after = place.kept(KEY)?.ok_or("ana's session")?;
    answered(&tree, &["answer", "task-2", "--text", "done"])?;

    let calls = heard(&server, 7)?;
    let named: Vec<Value> = calls[1..6].iter().map(|(_, body)| names(body)).collect();
    assert_eq!(
        named,
        [
            json!(["task-0", "task-1", "task-2"]),
            json!(["task-0"]),
            json!(["task-1"]),
            json!(["task-2"]),
            json!(["task-0", "task-2"])
        ]
    );
    assert_eq!(line["result"], both, "{line}");
    assert_eq!(after.named, ["task-0", "task-2"]);
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(kept.named, ["task-0"]);
    Ok(())
}
