// SPDX-License-Identifier: Apache-2.0
//! The server's two loops, the space's follower and the courier's loop, each kept running: a loop
//! that fails is told to the log, `follower.failed` or `courier.failed`, but on a store put back,
//! which the server's `server.stopped` alone says as it ends itself, and started again
//! after a pause that doubles at each failure, to at most [`LONGEST`]; a space's pass that fails
//! within the courier's loop is told too, and the loop goes on; and what a pass held at a reaction
//! not built is told as `courier.held`, a line for each such reaction. Each failure is told through
//! [`Repeats`], which says it once and then counts it while it repeats, and whose ticks run
//! beside the loops. The courier's reports tell the held clock each pass's time, and each bell a
//! landed pass leaves to ring, and each wake's call it recorded, is rung at its door on a task of
//! its own, so that no door holds the loop back; a ring or a call that fails is told as the
//! courier's (§8.4, rules 1 and 7). A bell that got no reply is told as `bell.unanswered`, a line
//! each, folded by nothing: its attempt and when its key is tried again differ from one line to
//! the next, and the door's schedule spaces them (rules 2 and 9).

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use api_http::HeldClock;
use cli::serve::{BellUnanswered, Event, Failed as Said, Failure, NoReply};
use door_http::DoorHttp;
use door_http::Unrung;
use kernel::seats::door::{self as schedule, Next};
use kernel::shape::hand::{Call, Outstanding};
use kernel::shape::seats::Door;
use machine::{Called, Failed, Machine, Pass, Refuses, Rung, Unreplied, courier, follow};
use store::{Anchor, Beside, Courier, Followers, Ledger};
use tokio::runtime::Runtime;

use super::repeats::{Repeats, ticking};
use super::seam::Seam;

/// The first pause before a loop that failed starts again.
const FIRST: Duration = Duration::from_millis(100);

/// The longest pause before a loop that failed starts again.
const LONGEST: Duration = Duration::from_secs(5);

/// The machine served, as the loops share it.
type Served<S, A> = Arc<Machine<S, A>>;

/// What a store a server is served on gives: every group the follower, the courier's loop and the
/// machine read through, on any thread.
pub trait Kept: Ledger + Beside + Followers + Courier + Send + Sync + 'static {}

impl<S: Ledger + Beside + Followers + Courier + Send + Sync + 'static> Kept for S {}

/// Spawns on `runtime` the follower of the space `machine` serves and the courier's loop over
/// `courier`, a handle of the same store, both on `seam`, telling `held` each pass's time where
/// the clock is held, and ringing each bell and making each wake's call a pass leaves at `door`;
/// each failure told to
/// `repeats` for `space`, whose ticks are spawned too.
pub fn spawn<S: Kept, A: Anchor + Send + Sync + 'static>(
    runtime: &Runtime,
    (machine, courier, seam, held): (&Served<S, A>, S, &Seam, Option<&Arc<HeldClock>>),
    (space, repeats, door): (&str, &Arc<Repeats>, &Arc<DoorHttp>),
) {
    drop(runtime.spawn(ticking(Arc::clone(repeats), tokio::time::sleep)));
    let following = (Arc::clone(machine), seam.clone());
    let logged = (Arc::clone(repeats), space.to_owned());
    drop(runtime.spawn(kept(
        move || {
            let (machine, seam) = following.clone();
            async move { follow::follow(&*machine, &seam).await }
        },
        move |failed| told(&logged.0, &logged.1, Event::FollowerFailed, &failed),
        tokio::time::sleep,
    )));
    let passing = (Arc::new(courier), Arc::clone(machine), seam.clone());
    let reporting = (held.cloned(), Arc::clone(repeats), space.to_owned());
    let ringing = Arc::clone(door);
    let logged = (Arc::clone(repeats), space.to_owned());
    drop(runtime.spawn(kept(
        move || {
            let (store, machine, seam) = passing.clone();
            let (held, repeats, space) = reporting.clone();
            let door = Arc::clone(&ringing);
            async move {
                let machines = [&*machine];
                courier::run(&*store, &machines, &seam, |passes| {
                    if let Some(held) = &held {
                        held.reported(passes.at.0);
                    }
                    for passed in passes.spaces {
                        match passed.pass {
                            Ok(pass) => {
                                for said in holds(&space, &pass) {
                                    repeats.told(Event::CourierHeld, said);
                                }
                                rings(&pass, (&machine, &door), (&repeats, &space));
                            }
                            Err(failed) => told(&repeats, &space, Event::CourierFailed, &failed),
                        }
                    }
                })
                .await
            }
        },
        move |failed| told(&logged.0, &logged.1, Event::CourierFailed, &failed),
        tokio::time::sleep,
    )));
}

/// Returns what `courier.held` says of what `pass` held in `space`: a line for each reaction not
/// built that it met, in the order it first met each, naming the first fact held there and how
/// many more, in the kernel's words of what is not built, which name its step.
fn holds(space: &str, pass: &Pass) -> Vec<Said> {
    let mut each: Vec<(&str, &str, usize)> = Vec::new();
    for held in pass.held() {
        match each.iter_mut().find(|(words, _, _)| *words == held.words) {
            Some((_, _, count)) => *count = count.saturating_add(1),
            None => each.push((held.words, held.fact.0.as_str(), 1)),
        }
    }
    (each.into_iter())
        .map(|(words, first, count)| {
            let more = match count.saturating_sub(1) {
                0 => String::new(),
                more => format!(" and {more} more"),
            };
            Said {
                space: space.to_owned(),
                kind: Failure::NotBuilt,
                note: format!(
                    "the pass held `{first}`{more} at what is not built, left due, and went on: \
                     {words}"
                ),
                repeated: 0,
            }
        })
        .collect()
}

/// What a landed pass leaves to be made at a door: a bell, or a wake's call.
enum Made {
    /// A bell for a hand the pass recorded.
    Bell(Outstanding),
    /// A wake's call the pass recorded.
    Call(Call),
}

/// Makes at `door` each bell `pass` leaves and each wake's call it recorded, each on a task of its
/// own on the runtime the caller runs on, telling `repeats` of each that fails, for `space`, and
/// of each refused before it left, naming the door and why and never the token, by what it was
/// ([`refusal`]): a call travels as a bell does; and of each bell that got no reply otherwise, as
/// `bell.unanswered` ([`unanswered`]). A door's `ok` to a call is taken by the machine as it
/// comes.
fn rings<S: Kept, A: Anchor + Send + Sync + 'static>(
    pass: &Pass,
    (machine, door): (&Served<S, A>, &Arc<DoorHttp>),
    (repeats, space): (&Arc<Repeats>, &str),
) {
    let made = (pass.bells().into_iter().map(Made::Bell))
        .chain(pass.calls().iter().cloned().map(Made::Call));
    for made in made {
        let (machine, door) = (Arc::clone(machine), Arc::clone(door));
        let (repeats, space) = (Arc::clone(repeats), space.to_owned());
        drop(tokio::spawn(async move {
            let came = match &made {
                Made::Bell(bell) => (machine.ring(&*door, bell).await).map(|rung| {
                    if let Some(unanswered) = unanswered(&space, bell, &rung) {
                        repeats.unfolded(&Event::BellUnanswered(unanswered));
                    }
                    refused(&space, bell, &rung)
                }),
                Made::Call(call) => (machine.call(&*door, call).await).map(|called| match called {
                    Called::Unanswered(unreplied) => unsent(&space, &call.door, &unreplied),
                    Called::Woke(_) => None,
                }),
            };
            match came {
                Ok(Some(said)) => repeats.told(refusal(&made), said),
                Ok(None) => {}
                Err(failed) => told(&repeats, &space, Event::CourierFailed, &failed),
            }
        }));
    }
}

/// Returns the event that tells of `made` refused before it left: `bell.refused` for a bell, and
/// `wake.refused` for a wake's call, whose name is its own.
const fn refusal(made: &Made) -> fn(Said) -> Event {
    match made {
        Made::Bell(_) => Event::BellRefused,
        Made::Call(_) => Event::WakeRefused,
    }
}

/// Returns what `bell.refused` says of `rung`, what came of `bell` in `space`, where the bell was
/// refused before it left: the door's registration and URL, and why, never the token.
fn refused(space: &str, bell: &Outstanding, rung: &Rung) -> Option<Said> {
    match rung {
        Rung::Unreplied(unreplied) => unsent(space, &bell.door, unreplied),
        Rung::Replied(_) => None,
    }
}

/// Returns what `bell.unanswered` says of `rung`, what came of `bell` in `space`, where the bell
/// got no reply and was not refused before it left: its door's registration, its task and attempt,
/// why, and when its key is next tried, as the kernel's schedule says of a hand that ran out
/// unanswered at its time (§8.4, rule 9). None for a reply, and for a bell `bell.refused` tells.
fn unanswered(space: &str, bell: &Outstanding, rung: &Rung) -> Option<BellUnanswered> {
    let why = match rung {
        Rung::Replied(_)
        | Rung::Unreplied(Unreplied::Door(Unrung::Refused(_) | Unrung::Credential(_))) => {
            return None;
        }
        Rung::Unreplied(Unreplied::Door(Unrung::Status(status))) => NoReply::Status(*status),
        Rung::Unreplied(Unreplied::Door(Unrung::TimedOut)) => NoReply::TimedOut,
        Rung::Unreplied(Unreplied::Door(Unrung::Unreached)) => NoReply::Unreached,
        Rung::Unreplied(Unreplied::Door(Unrung::TooLarge)) => NoReply::TooLarge,
        Rung::Unreplied(Unreplied::Door(Unrung::Broken)) => NoReply::Broken,
        Rung::Unreplied(Unreplied::Garbled) => NoReply::Garbled,
        Rung::Unreplied(Unreplied::Late) => NoReply::Late,
    };
    let ran_out = schedule::ended(bell, bell.counts_until, None);
    let next = match schedule::next(Some(&ran_out)) {
        Next::Again { n: _, at } => at.0,
        // A hand that ran out with no reply is always tried again (rule 9): neither comes here.
        Next::First | Next::Never => bell.counts_until.0,
    };
    Some(BellUnanswered {
        space: space.to_owned(),
        registration: bell.door.registration.0.clone(),
        task: bell.task.0.clone(),
        attempt: bell.attempt,
        why,
        next,
    })
}

/// Returns what `bell.refused` or `wake.refused` says of what came of a bell or a call at `door`
/// in `space`, where it was refused before it left: the door's registration and URL, and why,
/// never the token.
fn unsent(space: &str, door: &Door, unreplied: &Unreplied) -> Option<Said> {
    match unreplied {
        Unreplied::Door(Unrung::Refused(why) | Unrung::Credential(why)) => Some(Said {
            space: space.to_owned(),
            kind: Failure::Refused,
            note: format!(
                "the door of the registration `{}` at `{}`: {why}",
                door.registration.0, door.address.0
            ),
            repeated: 0,
        }),
        Unreplied::Door(_) | Unreplied::Late | Unreplied::Garbled => None,
    }
}

/// Runs what `run` starts, again each time it ends, which it does only on a failure: tells
/// `failed` of it, then waits `pause` for [`FIRST`], doubled at each failure, to at most
/// [`LONGEST`].
pub async fn kept<R, P>(
    mut run: impl FnMut() -> R,
    mut failed: impl FnMut(Failed),
    pause: impl Fn(Duration) -> P,
) where
    R: Future<Output = Failed>,
    P: Future<Output = ()>,
{
    let mut after = FIRST;
    loop {
        failed(run().await);
        pause(after).await;
        after = after.saturating_mul(2).min(LONGEST);
    }
}

/// Tells `repeats` the event `event` makes of `failed` in `space`; of a store put back, nothing.
pub fn told(repeats: &Repeats, space: &str, event: fn(Said) -> Event, failed: &Failed) {
    if let Some(said) = said(space, failed) {
        repeats.told(event, said);
    }
}

/// Returns `failed`, in `space`, as an event of the log says it: its kind and its own words; none
/// for a store put back, of which the server, ending itself, says `server.stopped` alone.
fn said(space: &str, failed: &Failed) -> Option<Said> {
    let (kind, note) = match failed {
        Failed::PutBack(_) => return None,
        Failed::NotBuilt(words) | Failed::Refuses(Refuses { words, .. }) => {
            (Failure::NotBuilt, words.clone())
        }
        Failed::Fault(words) => (Failure::Fault, words.clone()),
        Failed::Store(error) => (Failure::Store, error.to_string()),
        Failed::Unsure(error) => (Failure::Unsure, error.to_string()),
    };
    Some(Said {
        space: space.to_owned(),
        kind,
        note,
        repeated: 0,
    })
}

#[cfg(test)]
mod tests;
