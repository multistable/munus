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
mod held;
mod munus;
mod passes;
mod said;
mod start;
mod state;
mod stated;
mod take;

use std::collections::BTreeSet;
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cli::front::{Front, Fronting};
use cli::serve::{Event, Failed as Told, Failure, FrontReady, FrontThrough, Logs, Why};
use cli::{Error, Noting};
use tokio::sync::watch;
use wire::{Open, Reason, Refusal};

use self::give::{Given, chosen, give_back};
use self::held::Held;
use self::munus::{Away, Missed, Munus, Says, says};
use self::state::State;
use crate::Agent;

pub use start::{policy, reached, reached_by};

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
    away: AtomicBool,
    /// Whether the state file could not be written last, so that the log says it once too.
    unwritten: AtomicBool,
    /// What stops the front, sent by a signal or by what no wait mends.
    stop: watch::Sender<Option<Why>>,
    /// What no wait mends, which ends the command with this refusal, where it came.
    ended: Mutex<Option<Box<Refusal>>>,
    /// What tells this start's acts from another's: its time and its process.
    run: String,
    /// How many takes and releases it has made.
    made: AtomicU64,
    /// The tasks no carry holds whose end at munus is waited for, each by one wait, so that what
    /// the agent said of them is kept no longer.
    outlived: Mutex<BTreeSet<String>>,
    /// Whether the front is over: a call its end cuts short is no failure of munus's or the agent's.
    over: AtomicBool,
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
    /// as long each time, thirty at most, munus's own `Retry-After` the least; says once why, that
    /// munus is out of reach or not trusted with the token, however long it stays so.
    ///
    /// # Errors
    ///
    /// That the front stopped.
    pub(crate) async fn away(&self, asked: Duration, tries: u32, why: Away) -> Result<(), String> {
        if !self.away.swap(true, Ordering::SeqCst) {
            let why = match why {
                Away::Unreached => "munus is out of reach".to_owned(),
                Away::Untrusted(cause) => format!(
                    "munus is not trusted with the token, `server_untrusted`, its cause `{cause}`"
                ),
            };
            let note = format!("{why}: the front keeps its state and tries again");
            self.fail(Failure::Unsure, &note);
        }
        self.paused(backoff(asked, tries)).await
    }

    /// Ends the front on what no wait mends, `refusal`: it gives back every task it holds, and
    /// writes that one refusal in place of `front.stopped`. The first such refusal stands.
    pub(crate) fn end(&self, refusal: Box<Refusal>) {
        if let Ok(mut ended) = self.ended.lock() {
            ended.get_or_insert(refusal);
        }
        let _ = self.stop.send(Some(Why::Terminated));
    }

    /// Whether the front stops, by a signal or on what no wait mends.
    pub(crate) fn stopping(&self) -> bool {
        self.stopped.borrow().is_some()
    }

    /// Returns what its stop gives back.
    fn giving(&self) -> Given {
        let ending = (self.ended.lock().ok()).and_then(|ended| ended.as_deref().map(says));
        match ending {
            None => Given::Unsent,
            Some(Says::NotHeld) => Given::Nothing,
            Some(Says::NoTurn | Says::Limited | Says::Recorded | Says::ForGood) => Given::Every,
        }
    }

    /// Returns the id of a new `word` act on `task`, or of a new turn: a take, a release, a report
    /// or a turn is a new one each time, so its id is this start's and counted, never one an
    /// earlier start or decision used, which munus would answer as that act, made again, and do
    /// nothing.
    pub(crate) fn decided(&self, task: &str, word: &str) -> String {
        let made = self.made.fetch_add(1, Ordering::SeqCst);
        format!("front-{task}-{word}-{}-{made}", self.run)
    }

    /// Notes that munus answered, so that the next time it is out of reach is said again.
    pub(crate) fn back(&self) {
        self.away.store(false, Ordering::SeqCst);
    }

    /// Tells the log that a call to the agent for `task` failed: the task and the failure as it
    /// names itself, never what the agent said.
    pub(crate) fn told(&self, task: &str, failed: &impl Display) {
        self.fail(Failure::Refused, &format!("{task}: {failed}"));
    }

    /// Tells the log that munus did not take `what` of `task`: the reason of its `refusal` alone.
    pub(crate) fn untaken(&self, task: &str, what: &str, refusal: &Refusal) {
        let reason = word(refusal);
        self.fail(
            Failure::Refused,
            &format!("{task}: munus did not take {what}: {reason}"),
        );
    }

    /// Tells the log that munus took `what` of `task`, which one of its limits held back till now:
    /// `front.through`, no failure.
    pub(crate) fn let_through(&self, task: &str, what: &str) {
        let through = FrontThrough {
            seat: self.start.seat.clone(),
            note: format!("{task}: munus took {what}, which a limit had held back"),
        };
        let _ = self.log.event(&Event::FrontThrough(through));
    }

    /// Tells the log once, until a write passes, that what is kept of `task` was not `written`: the
    /// front goes on, and a start after this one may send the agent a message again.
    pub(crate) fn kept(&self, task: &str, written: Result<(), String>) {
        match written {
            Ok(()) => self.unwritten.store(false, Ordering::SeqCst),
            Err(why) => {
                if !self.unwritten.swap(true, Ordering::SeqCst) {
                    self.fault(&format!("{task}: {why}"));
                }
            }
        }
    }

    /// Writes `front.failed` for a fault, with `note`.
    pub(crate) fn fault(&self, note: &str) {
        self.fail(Failure::Fault, note);
    }

    /// Writes `front.failed` for what the front cannot be sure of, with `note`.
    pub(crate) fn unsure(&self, note: &str) {
        self.fail(Failure::Unsure, note);
    }

    /// Writes `front.failed` with `note`, ids and states only; nothing once the front is over.
    fn fail(&self, kind: Failure, note: &str) {
        if self.over.load(Ordering::SeqCst) {
            return;
        }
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
    // Written once as it stands, so that a start whose file cannot be kept is refused here, not
    // once a task is at the agent and nothing says so to the next start.
    let state = State::open(&start.state)
        .and_then(|state| state.change(|_| {}).map(|()| state))
        .map_err(|_| Error::Unfronted(Box::new(state::unusable(&start.state))))?;
    let (stop, stopped) = watch::channel(None);
    let front = Arc::new(Fronted {
        munus: Munus::new(Arc::clone(&start)),
        start: Arc::clone(&start),
        agent,
        state,
        log: Arc::clone(&log),
        stopped,
        away: AtomicBool::new(false),
        unwritten: AtomicBool::new(false),
        stop: stop.clone(),
        ended: Mutex::new(None),
        run: started()?,
        made: AtomicU64::new(0),
        outlived: Mutex::default(),
        over: AtomicBool::new(false),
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
    // Set before the runtime ends, so that whatever its end cuts short finds it set.
    front.over.store(true, Ordering::SeqCst);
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
    let held = Held::default();
    let mut stopped = front.stopped.clone();
    let mut tries = 0_u32;
    for task in front.state.kept().tasks.into_keys() {
        launch(&front, &held, task);
    }
    // A task the seat holds that the state file does not name is this front's already: it is
    // carried again with no take, which munus would refuse as held.
    for task in forgotten(&front).await {
        if !held.has(&task) {
            launch(&front, &held, task);
        }
    }
    loop {
        if let Some(why) = *stopped.borrow() {
            // A stop gives back what it never sent on, within a few seconds: a munus out of
            // reach then keeps those tasks until they are taken back.
            let giving = front.giving();
            let tasks = (held.tasks.lock())
                .map_or_default(|tasks| chosen(&tasks.held, &front.state.kept(), giving));
            give_back(&front, tasks).await;
            return why;
        }
        let full = held.full(front.start.at_once);
        let waited = tokio::select! {
            _ = stopped.wait_for(Option::is_some) => continue,
            () = held.room.notified(), if full => continue,
            waited = front.munus.waiting(), if !full => waited,
        };
        if waited.is_ok() {
            tries = 0;
            front.back();
        }
        match waited {
            Ok(tasks) => passes::pass(&front, &held, tasks).await,
            Err(Missed::Later(pause, why)) => {
                tries = tries.saturating_add(1);
                let _ = front.away(pause, tries, why).await;
            }
            Err(Missed::Refused(refusal)) if says(&refusal) == Says::Limited => {
                front.untaken("the seat", "its wait", &refusal);
                let _ = front.paused(Duration::from_secs(1)).await;
            }
            // No wait mends any other: the seat is no longer this front's, released, ended or
            // another's; this munus, older than the front, has not built the wait on a seat; or
            // the session is gone.
            Err(Missed::Refused(refusal) | Missed::Ended(refusal)) => front.end(refusal),
            Err(Missed::Unmade(why)) => {
                front.fault(&format!("the seat's wait: {why}"));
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
            Err(Missed::Later(pause, why)) => {
                tries = tries.saturating_add(1);
                front.away(pause, tries, why).await.ok()?;
            }
            Err(Missed::Ended(refusal)) => {
                front.end(refusal);
                return None;
            }
            Err(Missed::Refused(..) | Missed::Unmade(_)) => return None,
        }
    }
}

/// Carries `task` on a task of its own, held among `held` until it ends, its `room` told then;
/// carried again where its carry stopped as lost after a seat pass took it again ([`Held::out`]).
/// What it leaves kept of what the agent said is forgotten as munus has the task's end.
fn launch(front: &Arc<Fronted>, held: &Held, task: String) {
    held.add(&task);
    let (front, held) = (Arc::clone(front), held.clone());
    tokio::spawn(async move {
        loop {
            let carried = carry::carry(Arc::clone(&front), task.clone()).await;
            if !held.out(&task, carried) {
                break;
            }
        }
        held.room.notify_one();
        carry::outlived(&front, &task).await;
    });
}

/// Returns the word of `refusal`'s reason; of one that says munus has not built what the call meets,
/// with what munus stopped at.
fn word(refusal: &Refusal) -> String {
    match refusal.reason() {
        Open::Known(reason @ Reason::NotBuilt) => {
            let stop = (refusal.details().get("stop")).and_then(serde_json::Value::as_str);
            format!("{}: {}", reason.name(), stop.unwrap_or_default())
        }
        Open::Known(reason) => reason.name().to_owned(),
        Open::Unknown(word) => word.as_str().to_owned(),
    }
}
