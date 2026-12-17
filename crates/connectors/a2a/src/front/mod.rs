// SPDX-License-Identifier: Apache-2.0
//! `munus front`: a runtime that attends a munus address for an A2A agent, beside it.
//!
//! At start it reads the agent's card, once, at the URL its operator gave, through an `egress`
//! that allows the public addresses and those that URL's host resolved to then, beside the
//! ranges of `--allow`; it chooses the card's interface ([`crate::card::interface`]) and the header
//! the agent's credential goes in, read from its file at each call; and states what the card says
//! of the agent as its registration's card at munus (`stated`). Then it waits on its seat, a
//! held call that munus answers once a task waits there, takes each task that waits, up to its
//! bound at once, and carries each to the agent and back (`carry`). It calls nothing else: the
//! card's URL and the interface the card names, each call checked again by `egress`, no redirect
//! followed, a part's `url` passed on and never fetched, no push configuration made.

mod carry;
mod ending;
mod give;
mod munus;
mod said;
mod start;
mod state;
mod stated;
mod take;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cli::front::{Front, Fronting};
use cli::serve::{Event, Failed as Told, Failure, FrontReady, Logs, Why};
use cli::{Error, Noting};
use tokio::sync::{Notify, watch};
use wire::Reason;

use self::give::{Given, carried_out, chosen, give_back};
use self::munus::{Missed, Munus};
use self::state::State;
use self::take::{Took, took};
use crate::{Agent, Failed};

pub use start::{policy, reached};

/// The program's front: what [`cli::main`] hands each start of `munus front`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fronts;

impl Front for Fronts {
    fn front(
        &self,
        start: &Fronting,
        log: Arc<dyn Logs>,
        noting: Arc<Noting>,
    ) -> Result<Why, Error> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|_| Error::Thread)?;
        let fronted = runtime.block_on(fronted(start.clone(), log, &*noting));
        // A held wait on munus runs on a blocking thread until munus answers it, up to five
        // minutes: the front ends without waiting for it, as its process does.
        runtime.shutdown_background();
        fronted
    }
}

/// What carries the tasks of one start: the start, munus, the agent, the state file, the log, and
/// whether a signal has stopped it.
pub(crate) struct Fronted {
    /// The start.
    pub(crate) start: Arc<Fronting>,
    /// munus, at the seat.
    pub(crate) munus: Munus,
    /// The agent, at its interface.
    pub(crate) agent: Agent,
    /// The state file.
    pub(crate) state: State,
    /// The log.
    log: Arc<dyn Logs>,
    /// Whether a signal has stopped the front, and which.
    stopped: watch::Receiver<Option<Why>>,
    /// Whether munus is out of reach now, so that the log says it once, not at each try.
    away: std::sync::atomic::AtomicBool,
    /// What stops the front, sent by a signal or by what no wait mends.
    stop: watch::Sender<Option<Why>>,
    /// What no wait mends, which ends the command with this refusal, where it came.
    ended: Mutex<Option<Box<wire::Refusal>>>,
    /// The tasks it gave back to munus.
    given_back: Mutex<BTreeSet<String>>,
    /// What tells this start's acts from another's: its time and its process.
    run: String,
    /// How many takes and releases it has made.
    made: std::sync::atomic::AtomicU64,
}

impl Fronted {
    /// Waits `pause`, or less where a signal stops the front first.
    ///
    /// # Errors
    ///
    /// That the front stopped.
    pub(crate) async fn paused(&self, pause: Duration) -> Result<(), String> {
        let mut stopped = self.stopped.clone();
        tokio::select! {
            () = tokio::time::sleep(pause) => Ok(()),
            _ = stopped.wait_for(Option::is_some) => Err("the front stopped".to_owned()),
        }
    }

    /// Waits after a call to munus that came to nothing, `tries` in a row: from a second, twice
    /// as long each time, thirty at most, munus's own `Retry-After` the least; says once that
    /// munus is out of reach, however long it stays so.
    ///
    /// # Errors
    ///
    /// That the front stopped.
    pub(crate) async fn away(&self, asked: Duration, tries: u32) -> Result<(), String> {
        use std::sync::atomic::Ordering;
        if !self.away.swap(true, Ordering::SeqCst) {
            self.fail(
                Failure::Unsure,
                "munus is out of reach: the front keeps its state and tries again",
            );
        }
        self.paused(backoff(asked, tries)).await
    }

    /// Ends the front on what no wait mends, `refusal`: it gives back every task it holds, and
    /// writes that one refusal in place of `front.stopped`. The first such refusal stands.
    pub(crate) fn end(&self, refusal: Box<wire::Refusal>) {
        if let Ok(mut ended) = self.ended.lock() {
            ended.get_or_insert(refusal);
        }
        let _ = self.stop.send(Some(Why::Terminated));
    }

    /// Whether the front is ending on what no wait mends.
    fn ending(&self) -> bool {
        self.ended.lock().is_ok_and(|ended| ended.is_some())
    }

    /// Notes that `task` was given back to munus, so that no carry still running keeps it in the
    /// state file again.
    fn given(&self, task: &str) {
        if let Ok(mut given) = self.given_back.lock() {
            given.insert(task.to_owned());
        }
    }

    /// Returns the id of a new `word` act on `task`: a take or a release is a new decision each
    /// time, so its id is this start's and counted, never one an earlier start or decision used,
    /// which munus would answer as that act, made again, and do nothing.
    pub(crate) fn decided(&self, task: &str, word: &str) -> String {
        let made = self.made.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        format!("front-{task}-{word}-{}-{made}", self.run)
    }

    /// Whether the front holds `task` still, or gave it back to munus.
    pub(crate) fn holding(&self, task: &str) -> state::Holding {
        if self
            .given_back
            .lock()
            .is_ok_and(|given| given.contains(task))
        {
            state::Holding::GivenBack
        } else {
            state::Holding::Held
        }
    }

    /// Notes that munus answered, so that the next time it is out of reach is said again.
    pub(crate) fn back(&self) {
        self.away.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// Tells the log that a call to the agent for `task` failed: the task and the kind of failure,
    /// never what the agent said.
    pub(crate) fn told(&self, task: &str, failed: &Failed) {
        let kind = match failed {
            Failed::Unreached(unanswered) => format!("unreached: {}", start::missed(unanswered)),
            Failed::Refused { status, .. } => format!("refused: {status}"),
            Failed::Rejected { code, .. } => format!("rejected: {code}"),
            Failed::NotTheShape(_) => "not the shape".to_owned(),
            Failed::Uncredentialed => "the agent's credential could not be read".to_owned(),
        };
        self.fail(Failure::Refused, &format!("{task}: {kind}"));
    }

    /// Writes `front.failed` with `note`, ids and states only.
    fn fail(&self, kind: Failure, note: &str) {
        let told = Told {
            space: self.start.seat.clone(),
            kind,
            note: note.to_owned(),
            repeated: 0,
        };
        let _ = self.log.event(&Event::FrontFailed(told));
    }
}

/// Returns the pause after `tries` calls in a row to munus came to nothing: from a second, twice
/// as long each time, thirty at most, and no less than `asked`.
fn backoff(asked: Duration, tries: u32) -> Duration {
    let doubled = tries.saturating_sub(1).min(5);
    Duration::from_secs(1u64 << doubled)
        .min(Duration::from_secs(30))
        .max(asked)
}

/// Fronts `start`, telling `log`, and `noting` what is to be said before the log opens, until a
/// signal stops it.
async fn fronted(start: Fronting, log: Arc<dyn Logs>, noting: &Noting) -> Result<Why, Error> {
    let start = Arc::new(start);
    let (agent, card) = start::agent(&start).await.map_err(Error::Unfronted)?;
    let state = State::open(&start.state)
        .map_err(|_| Error::Unfronted(Box::new(wire::Refusal::data_unusable())))?;
    let (stop, stopped) = watch::channel(None);
    let front = Arc::new(Fronted {
        munus: Munus::new(Arc::clone(&start)),
        start: Arc::clone(&start),
        agent,
        state,
        log: Arc::clone(&log),
        stopped,
        away: std::sync::atomic::AtomicBool::new(false),
        stop: stop.clone(),
        ended: Mutex::new(None),
        given_back: Mutex::new(BTreeSet::new()),
        run: started()?,
        made: std::sync::atomic::AtomicU64::new(0),
    });
    stated::stated(&front, card.purpose, noting)
        .await
        .map_err(Error::Unfronted)?;
    log.event(&Event::FrontReady(FrontReady {
        card: card.name,
        binding: card.binding,
        seat: start.seat.clone(),
        at_once: start.at_once,
    }))?;
    tokio::spawn(signalled(stop));
    let why = attend(Arc::clone(&front)).await;
    let ended = front.ended.lock().ok().and_then(|mut ended| ended.take());
    if let Some(refusal) = ended {
        return Err(Error::Unfronted(refusal));
    }
    log.event(&Event::FrontStopped(why))?;
    Ok(why)
}

/// Returns what tells this start from another of the same front: 64 bits drawn from the system's
/// source of random bytes, as hexadecimal; none where it gives none, which fails the start.
fn started() -> Result<String, Error> {
    use std::fmt::Write as _;

    use cli::Random as _;
    let mut bytes = [0_u8; 8];
    cli::SystemRandom.fill(&mut bytes)?;
    Ok(bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    }))
}

/// Sends the signal that stops the front on `stop`, `SIGINT` or `SIGTERM`.
async fn signalled(stop: watch::Sender<Option<Why>>) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut interrupt), Ok(mut terminate)) = (
            signal(SignalKind::interrupt()),
            signal(SignalKind::terminate()),
        ) else {
            return;
        };
        let why = tokio::select! {
            _ = interrupt.recv() => Why::Interrupted,
            _ = terminate.recv() => Why::Terminated,
        };
        let _ = stop.send(Some(why));
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
        let _ = stop.send(Some(Why::Interrupted));
    }
}

/// Attends the seat until a signal stops the front: carries again each task the state file names,
/// then waits on the seat and takes each task that waits there while fewer than its bound are
/// held at the agent. Returns the signal; the tasks it took and never sent on are released.
async fn attend(front: Arc<Fronted>) -> Why {
    let held: Arc<Mutex<BTreeSet<String>>> = Arc::default();
    let room = Arc::new(Notify::new());
    let mut stopped = front.stopped.clone();
    let mut tries = 0_u32;
    for task in front.state.kept().tasks.into_keys() {
        launch(&front, &held, &room, task);
    }
    // A task the seat holds that the state file does not name is this front's already: it is
    // carried again with no take, which munus would refuse as held.
    for task in forgotten(&front).await {
        if !is_held(&held, &task) {
            launch(&front, &held, &room, task);
        }
    }
    loop {
        if let Some(why) = *stopped.borrow() {
            // A stop gives back what it never sent on, within a few seconds: a munus out of
            // reach then keeps those tasks until they are taken back.
            let given = if front.ending() {
                Given::Every
            } else {
                Given::Unsent
            };
            let tasks = held
                .lock()
                .map_or_default(|held| chosen(&held, &front.state.kept(), given));
            give_back(&front, tasks).await;
            return why;
        }
        let full = count(&held) >= usize::from(front.start.at_once);
        let waited = tokio::select! {
            _ = stopped.wait_for(Option::is_some) => continue,
            () = room.notified(), if full => continue,
            waited = front.munus.waiting(), if !full => waited,
        };
        if waited.is_ok() {
            tries = 0;
            front.back();
        }
        match waited {
            Ok(tasks) => {
                for task in tasks {
                    // A stop takes nothing more: what it holds is given back as it stands.
                    if stopped.borrow().is_some()
                        || count(&held) >= usize::from(front.start.at_once)
                    {
                        break;
                    }
                    if is_held(&held, &task) {
                        continue;
                    }
                    // The task counts against the bound while its take is unknown, so that nothing
                    // is taken past it.
                    if let Ok(mut held) = held.lock() {
                        held.insert(task.clone());
                    }
                    match took(&front, &task).await {
                        Took::Taken => launch(&front, &held, &room, task),
                        Took::NotOurs => {
                            if let Ok(mut held) = held.lock() {
                                held.remove(&task);
                            }
                        }
                        // Left among those held: the stop that follows gives it back.
                        Took::Unknown => {}
                    }
                }
            }
            Err(Missed::Later(pause)) => {
                tries = tries.saturating_add(1);
                let _ = front.away(pause, tries).await;
            }
            Err(Missed::Refused(reason, _)) => {
                front.fail(
                    Failure::Refused,
                    &format!("the seat's wait: {}", word(reason)),
                );
                let _ = front.paused(Duration::from_secs(1)).await;
            }
            Err(Missed::Ended(refusal)) => front.end(refusal),
            Err(Missed::Unmade(why)) => {
                front.fail(Failure::Fault, &format!("the seat's wait: {why}"));
                let _ = front.paused(Duration::from_secs(1)).await;
            }
        }
    }
}

/// Returns the tasks served to the seat that have not ended, are not waiting, and the state file
/// does not name: tasks a front took before its state file was lost, read once, at start, from
/// the seat's head, so that each is sent again under the same id.
async fn forgotten(front: &Fronted) -> Vec<String> {
    let Ok(seat) = wire::Text::new(&front.start.seat) else {
        return Vec::new();
    };
    let Some(wire::Seen::Head(head)) = read_until(front, wire::Thing::Head(seat)).await else {
        return Vec::new();
    };
    let ended: BTreeSet<&str> = (head.items.iter())
        .filter(|served| served.word == wire::Open::Known(wire::Item::Ending))
        .map(|served| served.fact.as_str())
        .collect();
    let kept = front.state.kept();
    let mut found = Vec::new();
    for served in &head.items {
        let task = served.fact.as_str();
        let open = served.word == wire::Open::Known(wire::Item::Task) && !ended.contains(task);
        if !open || kept.tasks.contains_key(task) || found.iter().any(|was| was == task) {
            continue;
        }
        let Ok(text) = wire::Text::new(task) else {
            continue;
        };
        let read = read_until(front, wire::Thing::Task(text)).await;
        let held_here = matches!(&read, Some(wire::Seen::Task(seen)) if seen.ending.is_none()
            && seen.position != wire::Open::Known(wire::Position::Waiting));
        if held_here {
            found.push(task.to_owned());
        }
    }
    found
}

/// Reads `of` as the seat until munus answers, a pause between as for anything out of reach, so
/// that a read that failed once leaves no task the seat holds behind; none where munus refuses
/// the read, or the front stops first.
async fn read_until(front: &Fronted, of: wire::Thing) -> Option<wire::Seen> {
    let mut tries = 0_u32;
    loop {
        match front.munus.read(of.clone()).await {
            Ok(seen) => return seen,
            Err(Missed::Later(pause)) => {
                tries = tries.saturating_add(1);
                front.away(pause, tries).await.ok()?;
            }
            Err(Missed::Ended(refusal)) => {
                front.end(refusal);
                return None;
            }
            Err(Missed::Refused(..) | Missed::Unmade(_)) => return None,
        }
    }
}

/// Carries `task` on a task of its own, held among `held` until it ends, `room` told then.
fn launch(
    front: &Arc<Fronted>,
    held: &Arc<Mutex<BTreeSet<String>>>,
    room: &Arc<Notify>,
    task: String,
) {
    if let Ok(mut held) = held.lock() {
        held.insert(task.clone());
    }
    let (front, held, room) = (Arc::clone(front), Arc::clone(held), Arc::clone(room));
    tokio::spawn(async move {
        let carried = carry::carry(Arc::clone(&front), task.clone()).await;
        if let Ok(mut held) = held.lock() {
            carried_out(&mut held, &task, &carried);
        }
        room.notify_one();
    });
}

/// How many tasks are held at the agent.
fn count(held: &Mutex<BTreeSet<String>>) -> usize {
    held.lock().map_or_default(|held| held.len())
}

/// Whether `task` is held at the agent.
fn is_held(held: &Mutex<BTreeSet<String>>, task: &str) -> bool {
    held.lock().is_ok_and(|held| held.contains(task))
}

/// Returns `reason`'s word.
fn word(reason: Reason) -> String {
    (serde_json::to_value(reason).ok())
        .and_then(|word| word.as_str().map(str::to_owned))
        .unwrap_or_default()
}
