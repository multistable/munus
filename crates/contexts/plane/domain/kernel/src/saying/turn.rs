// SPDX-License-Identifier: Apache-2.0
//! Turns (§4.5, §4.6): a turn belongs to the registration of the agent's seat its pull is made
//! as, at its incarnation, and is open at every seat that registration covers; it ends by its
//! runtime's `attend`, by its hour, or by its registration's end or new start. Its showings are
//! counted for the line that sets a task aside, and an `attend` completes what it fetched and
//! showed that the seat has not taken on.

pub mod news;

use alloc::vec::Vec;

use crate::saying::parent::HOUR;
use crate::seats::region;
use crate::shape::ask::Fault;
use crate::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Time};
use crate::shape::seats::{Hold, Holder, Live, Seat};
use crate::shape::task::Acted;
use crate::shape::turn::{By, Ended, Fetched, Head, Open, Served, Turn};

/// How many showings in a row, each ended unfinished, set a task aside, by default: the line of
/// showings (§4.5, §6.7).
pub const SHOWINGS: u32 = 3;

/// Returns, among `holders`, the holds of `seat`, a seat that parties hold, the live bindings by
/// which a signal there may be made, in the order they are tried (§4.6): those an agent's seat
/// holds, the one of exactly `seat` first, then by the place in the order at which each was taken,
/// as the chain of holds reads a capacity (§2).
#[must_use]
pub fn holders<'h>(holders: &'h [Hold], seat: &Seat) -> Vec<&'h Live> {
    let mut bound: Vec<&Live> = holders
        .iter()
        .filter_map(|hold| match hold {
            Hold::Live(live) => match live.holder {
                Holder::Seat(_) => Some(live),
                Holder::Principal(_) => None,
            },
            Hold::Ended(_) => None,
        })
        .collect();
    bound.sort_by_key(|binding| (!region::exactly(&binding.region, seat), binding.taken));
    bound
}

/// How many releases set a task aside, by default: the line of releases (§4.5, §6.7).
pub const RELEASES: u32 = 12;

/// Returns a turn's key: the registration that pulled it, its incarnation and its name (§4.6).
#[must_use]
pub fn key(turn: &Turn) -> (Id, Generation, Name) {
    match turn {
        Turn::Open(Open {
            name,
            registration,
            incarnation,
            opened: _,
            fetched: _,
        })
        | Turn::Ended(Ended {
            name,
            registration,
            incarnation,
            opened: _,
            fetched: _,
            ended: _,
            by: _,
        }) => (registration.clone(), *incarnation, name.clone()),
    }
}

/// Returns what a turn fetched, in the order fetched.
#[must_use]
pub fn fetched(turn: &Turn) -> &[Fetched] {
    match turn {
        Turn::Open(open) => &open.fetched,
        Turn::Ended(ended) => &ended.fetched,
    }
}

/// Returns the tasks of `fetched`, each once, in the order first fetched: what a read of a turn
/// names, and what an act made in it may be about, however often the turn pulled one (§4.6, §10).
#[must_use]
pub fn tasks(fetched: &[Fetched]) -> Vec<&Id> {
    let mut tasks: Vec<&Id> = Vec::new();
    for Fetched {
        task,
        revision: _,
        time: _,
    } in fetched
    {
        if !tasks.contains(&task) {
            tasks.push(task);
        }
    }
    tasks
}

/// Returns `turn` as one that fetched `task` since the place `since`, where the task was last
/// offered again, or ever for a task never redriven, and the revision of its first pull of it since:
/// without the pulls of the task before that place, which count for nothing since (§4.5); none for a
/// turn that has not fetched it since.
#[must_use]
pub fn since(mut turn: Turn, task: &Id, since: Option<Revision>) -> Option<(Revision, Turn)> {
    let kept = match &mut turn {
        Turn::Open(open) => &mut open.fetched,
        Turn::Ended(ended) => &mut ended.fetched,
    };
    kept.retain(|fetched| {
        fetched.task != *task || since.is_none_or(|since| fetched.revision > since)
    });
    let first = kept.iter().find(|fetched| fetched.task == *task)?.revision;
    Some((first, turn))
}

/// Returns the position a cursor for what came back, reported at `reported`, leaves at its seat,
/// over the position `kept` where one was: the furthest, so that one behind leaves it where it is
/// (§4.6).
#[must_use]
pub fn furthest(kept: Option<Head>, reported: Head) -> Head {
    kept.map_or(reported, |kept| kept.max(reported))
}

/// Returns whether a turn is open at `now`: not ended by `attend`, and within its hour (§4.6). Its
/// registration's end or new start is read by the caller, which knows the registration.
#[must_use]
pub const fn open(turn: &Turn, now: Time) -> bool {
    match turn {
        Turn::Open(open) => now.0 < open.opened.0.saturating_add(HOUR.0),
        Turn::Ended(_) => false,
    }
}

/// Returns the turn that its runtime's `attend` ends at `now`, at the revision of the attend's
/// entry (§4.6).
///
/// # Errors
///
/// A [`Fault`] for a turn that has already ended: whether it may be attended is admission's.
pub fn attended(turn: Turn, at: Revision, now: Time) -> Result<Turn, Fault> {
    match turn {
        Turn::Open(Open {
            name,
            registration,
            incarnation,
            opened,
            fetched,
        }) => Ok(Turn::Ended(Ended {
            name,
            registration,
            incarnation,
            opened,
            fetched,
            ended: now,
            by: By::Attend(at),
        })),
        Turn::Ended(_) => Err(Fault("an `attend` of a turn that has ended")),
    }
}

/// Where a showing's turn stands for its task (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It finished for the task: its runtime ended it by `attend`, or acted on the task while it
    /// was open.
    Finished,
    /// It ended otherwise: by its hour, or by its registration's end or new start.
    Unfinished,
    /// It is open: it counts for nothing until it ends.
    Open,
}

/// Returns where a turn that fetched `task` at `fetched` stands for it at `now` (§4.5): it
/// finished where its `attend` came after the pull, or where the same registration at the same
/// incarnation acted on the task after the pull while the turn was open; it ended unfinished past
/// its hour, or once `registration`, the registration that pulled it as it now stands, is no longer
/// live at that incarnation.
#[must_use]
pub fn standing(
    turn: &Turn,
    fetched: Revision,
    acts: &[Acted],
    registration: Option<&Live>,
    now: Time,
) -> Standing {
    let (pulled, incarnation, _) = key(turn);
    let live = registration.is_some_and(|live| live.id == pulled && live.generation == incarnation);
    let (opened, end) = match turn {
        Turn::Open(open) => (open.opened, None),
        Turn::Ended(ended) => (
            ended.opened,
            match ended.by {
                By::Attend(at) => Some(at),
                By::Hour | By::Registration => None,
            },
        ),
    };
    let until = opened.0.saturating_add(HOUR.0);
    if end.is_some_and(|at| at > fetched) {
        return Standing::Finished;
    }
    let acted = acts.iter().any(|act| {
        act.registration == pulled
            && act.incarnation == incarnation
            && act.revision > fetched
            && act.time.0 < until
            && end.is_none_or(|at| act.revision <= at)
    });
    if acted {
        return Standing::Finished;
    }
    if !open(turn, now) || !live {
        return Standing::Unfinished;
    }
    Standing::Open
}

/// Returns a task's showings in a row: of `shown`, the turns that fetched it since it was last
/// offered again ([`since`]), each with its registration as it now stands, where it stands, those
/// whose turn ended unfinished since the last that finished, in the order of the pulls (§4.5). A turn
/// is one showing, made by its first pull of the task, however often it pulled it.
#[must_use]
pub fn showings(task: &Id, shown: &[(Turn, Option<Live>)], acts: &[Acted], now: Time) -> u32 {
    let mut pulls: Vec<(Revision, Standing)> = shown
        .iter()
        .filter_map(|(turn, registration)| {
            fetched(turn)
                .iter()
                .find(|fetched| fetched.task == *task)
                .map(|fetched| {
                    (
                        fetched.revision,
                        standing(turn, fetched.revision, acts, registration.as_ref(), now),
                    )
                })
        })
        .collect();
    pulls.sort_by_key(|(revision, _)| *revision);
    pulls.iter().fold(0, |count, (_, standing)| match standing {
        Standing::Finished => 0,
        Standing::Unfinished => count.saturating_add(1),
        Standing::Open => count,
    })
}

/// Why a pull is refused, by the code of §8.1's table, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unpulled {
    /// `fetch_unnamed`: it names no task, an empty list included.
    FetchUnnamed,
    /// `turn_ended`: it names a turn that has ended, by `attend` or by its hour.
    TurnEnded,
    /// `not_held`: it names a task its registration does not hold in custody at the seat.
    NotHeld,
}

impl Unpulled {
    /// Returns the code a refusal carries (§8.1).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::FetchUnnamed => "fetch_unnamed",
            Self::TurnEnded => "turn_ended",
            Self::NotHeld => "not_held",
        }
    }
}

/// What a pull a registration makes, as it pulls, holds: its turn as it stands, where it pulled it
/// before, how each task it names stands to it, and the head of the seat pulled at.
#[derive(Clone, Debug)]
pub struct Pulling<'a> {
    /// The turn under the name, at the registration's incarnation, where it was pulled before.
    pub turn: Option<&'a Turn>,
    /// Each task named, in the order named.
    pub fetch: Vec<Named>,
    /// What was served to the head of the seat pulled at, in its order.
    pub head: &'a [Served],
}

/// How a task that a pull names stands to it (§4.5, §4.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// The task.
    pub task: Id,
    /// Whether the registration holds it in custody at the seat.
    pub held: bool,
    /// The place of its holder's take, where the task keeps it.
    pub taken: Option<Bookmark>,
    /// Whether the turn is already a showing of it, since it was last offered again.
    pub counted: bool,
    /// Its showings in a row.
    pub showings: u32,
    /// When the newest wake still owed to it at its own seat was asked for, by the place in the
    /// order, where one is.
    pub asked: Option<Revision>,
}

/// What a pull leaves (§4.5, §4.6): the turn at its new value, and the tasks it fetched that met
/// the line of showings, which are set aside in place of being shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pulled {
    /// The turn, opened or added to.
    pub turn: Turn,
    /// The tasks set aside, in the order of the head.
    pub aside: Vec<Id>,
}

/// Returns what a pull of the turn `name` by `registration` leaves at `now`, the revision it saw
/// being `at` (§4.5, §4.6), in §8.1's order: a pull that names no task is refused; one of a turn
/// that has ended is refused; one that names a task not held is refused whole. The tasks are
/// taken in the order of the head, each once, whatever the order named (see [`in_head_order`]). A
/// task the turn fetched before under the custody that holds it is not fetched again, unless a wake
/// owed to it was asked for since, which that fetch meets (§8.4, rule 7); one it fetched before under
/// another is; and either is the showing it was; of the rest, one that has met the line of
/// showings is set aside in place of being shown, and every other is fetched, and is a showing of
/// this turn.
///
/// # Errors
///
/// The refusal's [`Unpulled`] code.
pub fn pulled(
    pulling: &Pulling<'_>,
    (registration, incarnation): (&Id, Generation),
    name: &Name,
    at: Revision,
    now: Time,
) -> Result<Pulled, Unpulled> {
    if pulling.fetch.is_empty() {
        return Err(Unpulled::FetchUnnamed);
    }
    let mut open = match pulling.turn {
        None => Open {
            name: name.clone(),
            registration: registration.clone(),
            incarnation,
            opened: now,
            fetched: Vec::new(),
        },
        Some(Turn::Ended(_)) => return Err(Unpulled::TurnEnded),
        Some(Turn::Open(open)) if now.0 >= open.opened.0.saturating_add(HOUR.0) => {
            return Err(Unpulled::TurnEnded);
        }
        Some(Turn::Open(open)) => open.clone(),
    };
    if pulling.fetch.iter().any(|named| !named.held) {
        return Err(Unpulled::NotHeld);
    }
    let mut aside = Vec::new();
    for named in in_head_order(&pulling.fetch, |named| &named.task, pulling.head) {
        let last = (open.fetched.iter().rev()).find(|fetched| fetched.task == named.task);
        let kept = |last: &Fetched| {
            (named.taken).is_none_or(|taken| last.revision >= taken.revision)
                && named.asked.is_none_or(|asked| last.revision >= asked)
        };
        if last.is_some_and(kept) {
            continue;
        }
        if !named.counted && named.showings >= SHOWINGS {
            aside.push(named.task.clone());
            continue;
        }
        open.fetched.push(Fetched {
            task: named.task.clone(),
            revision: at,
            time: Some(now),
        });
    }
    Ok(Pulled {
        turn: Turn::Open(open),
        aside,
    })
}

/// Returns `fetch`, each on the task `task` gives of it, in the order of `head`, each task once
/// (§4.6): by the first place at which the head served it, then, for a task it never served, after
/// every one it did; tasks at one place by their ids.
#[must_use]
pub fn in_head_order<'f, T>(
    fetch: &'f [T],
    task: impl Fn(&T) -> &Id,
    head: &[Served],
) -> Vec<&'f T> {
    let place = |task: &Id| {
        head.iter()
            .position(|served| served.fact == *task)
            .unwrap_or(head.len())
    };
    let mut ordered: Vec<&T> = Vec::new();
    for named in fetch {
        if !ordered.iter().any(|kept| task(kept) == task(named)) {
            ordered.push(named);
        }
    }
    ordered.sort_by(|one, other| {
        let (one, other) = (task(one), task(other));
        (place(one), one).cmp(&(place(other), other))
    });
    ordered
}

/// A pull as its runtime sends it: with its credential, made as the agent's seat it names, at the
/// seat it pulls at, naming the turn and the tasks it fetches (§4.6).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pull {
    /// The credential it is sent with.
    pub credential: crate::shape::parties::Credential,
    /// The agent's seat it is made as, whose registration's the turn is.
    pub seat: crate::shape::seats::Seat,
    /// The seat it pulls at, where its tasks are: the seat it is made as, or one that parties
    /// hold.
    pub at: crate::shape::seats::Seat,
    /// The turn it names.
    pub turn: Name,
    /// The tasks it fetches, in the order named.
    pub fetch: Vec<Id>,
}

/// A cursor that names a task, as its runtime sends it: with its credential, and the task shown
/// (§4.6).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Show {
    /// The credential it is sent with.
    pub credential: crate::shape::parties::Credential,
    /// The task shown.
    pub task: Id,
}

/// Returns a task's showings in a row at `now`, reading the turns that fetched it and, for each,
/// its registration as it now stands (§4.5): what a pull reads at the line, and a read of the task
/// shows.
///
/// # Errors
///
/// [`crate::shape::ask::Stop::Ask`] where the turns or a registration are not known.
pub fn read_showings(
    found: &crate::shape::task::Task,
    now: Time,
    round: &mut crate::shape::ask::Round<'_>,
) -> Result<u32, crate::shape::ask::Stop> {
    use crate::saying::task;
    use crate::shape::ask::kind;
    use crate::shape::seats::Hold;
    let shown = round.need::<kind::Shown>(task::id(found).clone())?;
    let mut standing = Vec::new();
    for turn in shown {
        let registration = match round.need::<kind::Hold>(key(turn).0)? {
            Some(Hold::Live(live)) => Some(live.clone()),
            Some(Hold::Ended(_)) | None => None,
        };
        standing.push((turn.clone(), registration));
    }
    Ok(showings(
        task::id(found),
        &standing,
        &task::history(found).acts,
        now,
    ))
}

/// Asks for the task `id`, and for the registration of each turn that showed it: what a read of the
/// task, and a pull that fetches it, count its showings by.
pub fn read_task(id: &Id, round: &mut crate::shape::ask::Round<'_>) {
    use crate::shape::ask::kind;
    round.read::<kind::Task>(id.clone());
    if let Some(shown) = round.read::<kind::Shown>(id.clone()) {
        for turn in shown {
            round.read::<kind::Hold>(key(turn).0);
        }
    }
}

/// What a signal on a turn is heard as: `kept`, with nothing that fell due on its way, no fact and
/// nothing served.
#[must_use]
pub const fn heard(
    kept: Result<Option<crate::shape::ledger::Signalled>, crate::shape::machine::Refusal>,
) -> crate::shape::ask::Heard {
    crate::shape::ask::Heard {
        kept,
        due: Vec::new(),
        facts: Vec::new(),
        heads: Vec::new(),
    }
}
