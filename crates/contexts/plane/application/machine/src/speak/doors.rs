// SPDX-License-Identifier: Apache-2.0
//! A registration's door, read by its registrant (§8.4; §13, the read `{door}`): §13's fields, as
//! the kernel's projection shows them, and what waits behind it, read beside them at the same
//! head.
//!
//! The projection decides who sees a door: its registrant alone, as the registration it attends
//! the seat it reads as by; another reader stops as not built, with the projection's reason,
//! whether or not a door is there (`kernel::project::door`). What waits behind it is munus's own
//! read, made once the projection has shown the door: the tasks waiting under the registration's
//! region, from one read by overlap of regions, and the last hand ended at each key where one of
//! them waits, from one read by the ids of those keys' rows, asked together. The first is sized by
//! what waits, the second by the keys it waits at, and nothing is kept.

use kernel::project::{self, Read, Seen as Shown};
use kernel::saying::task;
use kernel::seats::door::{self as schedule, Next};
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::hand::{Carries, Ended, Hands};
use kernel::shape::ledger::Time;
use kernel::shape::parties::Principal;
use kernel::shape::seats::{Hold, Seat};
use kernel::shape::task::Task;
use store::{Anchor, Beside, Ledger};
use wire::{DoorSeen, DoorState, Natural, Open, Text};

use crate::converse::{AGAIN, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Returns what `read`, a read of a registration's door made by `acting`, shows in the wire's
    /// words: none where no door was opened on it, or where its reader may not see it as the
    /// kernel says which stops those are (`kernel::project::unseen`). It writes nothing.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a reader by another registration than the door's, with the
    /// projection's reason; a fault, where a row read back is none the machine writes; and the
    /// store's error, where a call fails, its `unavailable` where the head moves under 64 reads
    /// in a row.
    pub(super) async fn door_seen(
        &self,
        acting: &Principal,
        read: &Read,
    ) -> Result<Option<DoorSeen>, Failed> {
        for _ in 0..AGAIN {
            match self.door_at(acting, read).await {
                Ok(seen) => return Ok(seen),
                Err(Halt::Failed(Failed::NotBuilt(stop))) if project::unseen(&stop) => {
                    return Ok(None);
                }
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Returns what [`Machine::door_seen`] returns, read at one head.
    async fn door_at(&self, acting: &Principal, read: &Read) -> Result<Option<DoorSeen>, Halt> {
        let now = self.store.time().await?;
        let (shown, mut asking) = match self
            .converse::<project::Project>(read, acting, &UNASSERTED, now)
            .await?
        {
            Conversed::Gave { output, asking, .. } => (output, asking),
            Conversed::Stopped(stop) => return Err(Halt::Failed(Failed::NotBuilt(stop))),
        };
        let (registration, hands, wait, carries) = match shown {
            Shown::Door { door, hands } => (door.registration, hands, door.wait, door.carries),
            Shown::Nothing => return Ok(None),
            other @ (Shown::Task { .. }
            | Shown::Message(_)
            | Shown::Seat { .. }
            | Shown::Head(_)
            | Shown::Hold { .. }
            | Shown::Gated(_)
            | Shown::Budget(_)
            | Shown::Turn { .. }
            | Shown::Set(_)
            | Shown::Wakes(_)) => {
                return Err(Halt::fault(format!("a read of a door showed {other:?}")));
            }
        };
        let mut known = Answers::default();
        let question = Question::Hold(registration.clone());
        self.answer(&mut asking, &question, &mut known).await?;
        let region = match known.get::<kind::Hold>(&registration).cloned().flatten() {
            Some(Hold::Live(live)) => live.region,
            Some(Hold::Ended(ended)) => ended.region,
            None => {
                return Err(Halt::fault(format!(
                    "the door of `{}` names no registration",
                    registration.0
                )));
            }
        };
        let question = Question::Under(region.clone());
        self.answer(&mut asking, &question, &mut known).await?;
        let under = known
            .get::<kind::Under>(&region)
            .cloned()
            .unwrap_or_default();
        let mut keys: Vec<(kernel::shape::ledger::Id, Seat)> = (under.iter())
            .map(|found| (registration.clone(), task::to(found).clone()))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let asked: Vec<Question> = keys.iter().cloned().map(Question::Keyed).collect();
        self.gather(&mut asking, &asked.iter().collect::<Vec<_>>())
            .await?;
        for question in &asked {
            self.answer(&mut asking, question, &mut known).await?;
        }
        let ended: Vec<Ended> = (keys.iter())
            .filter_map(|key| known.get::<kind::Keyed>(key).cloned().flatten())
            .collect();
        let behind = Behind::of(&hands, &under, &ended, now);
        seen(&hands, (wait, carries), &behind)
            .map(Some)
            .map_err(Halt::Failed)
    }
}

/// What waits behind a door, by its keys: how many tasks, since when the oldest, the attempt
/// reached at the keys where they wait and when the next falls due.
struct Behind {
    /// How many tasks wait at a key it still serves.
    waiting: usize,
    /// How long the oldest of them has been open.
    oldest: Option<Time>,
    /// The attempt reached at the keys where a task waits.
    attempt: u32,
    /// When a key's next attempt first falls due.
    next: Option<Time>,
}

impl Behind {
    /// Returns what waits behind a door whose hands are `hands`, of `under`, the tasks waiting
    /// under its registration's region, where `ended` holds the last hand ended at each key where
    /// one of them waits, at `now`: a key where it said `gone` hands nothing more, so what waits
    /// there is left out, and the attempt is of the keys where a task waits (§8.4, rules 2, 4 and
    /// 9).
    fn of(hands: &Hands, under: &[Task], ended: &[Ended], now: Time) -> Self {
        let last = |key: &Seat| ended.iter().find(|last| last.key == *key);
        let served: Vec<&Task> = (under.iter())
            .filter(|found| schedule::next(last(task::to(found))) != Next::Never)
            .collect();
        let started = |found: &&Task| task::envelope(found).lifetime.started;
        let oldest = (served.iter().map(started).min()).map(|at| Time(now.0.saturating_sub(at.0)));
        let ran_out = (ended.iter()).filter(|last| last.reply.is_none());
        let attempt = (hands.outstanding.iter().map(|hand| hand.attempt))
            .chain(ran_out.map(|last| last.attempt))
            .max()
            .unwrap_or(0);
        let next = (served.iter())
            .filter_map(|found| {
                let key = task::to(found);
                match schedule::standing(hands, key, last(key), now) {
                    schedule::Standing::Again(at) => Some(at),
                    schedule::Standing::Busy
                    | schedule::Standing::Gone
                    | schedule::Standing::Ready => None,
                }
            })
            .min();
        Self {
            waiting: served.len(),
            oldest,
            attempt,
            next,
        }
    }
}

/// Returns what is seen of a door whose hands are `hands`, which waits `wait` for a reply and
/// carries `carries`, with `behind` behind it.
///
/// # Errors
///
/// A fault, where a task's id is no text the wire carries.
fn seen(
    hands: &Hands,
    (wait, carries): (Time, Carries),
    behind: &Behind,
) -> Result<DoorSeen, Failed> {
    let state = if hands.unreached {
        DoorState::Unreached
    } else {
        DoorState::Present
    };
    let outstanding = (hands.outstanding.iter())
        .map(|hand| {
            let task = Text::new(&hand.task.0).map_err(|error| {
                Failed::Fault(format!("a task's id `{}`: {error}", hand.task.0))
            })?;
            Ok((task, Natural::from(u64::from(hand.attempt))))
        })
        .collect::<Result<_, Failed>>()?;
    let count = |n: usize| Natural::from(u64::try_from(n).unwrap_or(u64::MAX));
    let seen = DoorSeen::new(
        Open::Known(state),
        outstanding,
        Natural::from(wait.0),
        count(behind.waiting),
        Natural::from(u64::from(behind.attempt)),
    );
    let seen = match carries {
        Carries::Bell => seen,
        Carries::Push => seen.pushed(),
    };
    let seen = match behind.oldest {
        Some(oldest) => seen.oldest(Natural::from(oldest.0)),
        None => seen,
    };
    Ok(match behind.next {
        Some(next) => seen.next(Natural::from(next.0)),
        None => seen,
    })
}
