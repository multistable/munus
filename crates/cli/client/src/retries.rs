// SPDX-License-Identifier: Apache-2.0
//! How a call is tried again: a connection refused, or not made within the time to connect, for as
//! long as the caller lets such failures in a row go on; never a host that cannot be reached; and
//! on no answer, or on a refusal whose code says the same call may succeed later, after a pause that doubles, drawn at random under it, until its attempts or its deadline run out.
//!
//! Every attempt sends the same bytes, so an act is tried again under its id,
//! and the server answers a retry as the act was recorded. A refusal of any
//! other code is the server's decision, and is never tried again. A pause is
//! drawn at random between nothing and its cap ("full jitter"), so that clients
//! that failed together do not come back together. A call that the server
//! holds asks, in each attempt, for the whole seconds that are left of it, so
//! that it ends within its own time whenever an attempt dropped. An answer
//! that asks for a pause in `Retry-After`, as a `busy` does, is tried again no
//! sooner than that; one that asks past the call's deadline ends it at once,
//! as the deadline would. Time is read from tokio's timers alone.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::num::NonZeroU32;
use std::time::Duration;

use tokio::time::Instant;
use wire::Code;

use crate::failure::{Class, Transport};
use crate::verdict::{Ended, Landed};

/// How a call is timed and tried again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Retries {
    /// The most attempts a call makes; one turns retries off.
    pub(crate) attempts: NonZeroU32,
    /// The cap on the pause after the first attempt, doubled after each.
    pub(crate) first: Duration,
    /// The most a pause's cap grows to.
    pub(crate) most: Duration,
    /// How long after its first attempt a call is cut, beyond what it holds.
    pub(crate) deadline: Duration,
    /// How long an attempt waits for its connection to be made.
    pub(crate) connect: Duration,
    /// How long an attempt waits for its whole answer once its connection is made, beyond what it
    /// holds.
    pub(crate) answer: Duration,
    /// How long connections refused, or not made within the time to connect, are tried again in a
    /// row, from the first of them, before the call ends; within the deadline, which bounds it too.
    pub(crate) refused: Duration,
}

impl Retries {
    /// Attempts until the deadline, after 100 ms doubling to 2 s, within 30 s; a connection
    /// within 10 s, and an answer within 10 s.
    pub(crate) const DEFAULT: Self = Self {
        attempts: NonZeroU32::MAX,
        first: Duration::from_millis(100),
        most: Duration::from_secs(2),
        deadline: Duration::from_secs(30),
        connect: Duration::from_secs(10),
        answer: Duration::from_secs(10),
        refused: Duration::MAX,
    };
}

/// An attempt that came to no answer of its call's shape: how, and the pause its answer asked for
/// before the next attempt, where it asked one.
#[derive(Clone, Debug)]
pub(crate) struct Missed {
    /// How it failed.
    pub(crate) class: Class,
    /// The pause its answer asked for, by `Retry-After`.
    pub(crate) asked: Option<Duration>,
}

impl From<Class> for Missed {
    fn from(class: Class) -> Self {
        Self { class, asked: None }
    }
}

/// Returns the answer of the first attempt that `attempt` makes whole, or how the call ended: by a failure the server decided, the last attempt's, or the one that stood when the deadline passed.
///
/// `held` is how long the call holds the server, which every time is given
/// beyond its own: the deadline the whole of it, and each attempt what is left
/// of it, which `attempt` is called with, beside the instant by which its
/// connection is made: its time to connect, cut at the deadline, so that a
/// call cut as it connects ends as a connection not made, never as a late
/// answer. `landed` is what was known of an act before the call. `told` is
/// told once, the first time the call is tried again after a connection
/// refused or not made, how long it goes on trying.
pub(crate) async fn tried<T, F, A, E>(
    retries: &Retries,
    held: Duration,
    mut landed: Landed,
    (mut attempt, told): (F, Option<&Told>),
) -> Result<T, Ended>
where
    F: FnMut(Duration, Instant) -> A,
    A: Future<Output = Result<T, E>>,
    E: Into<Missed>,
{
    let begun = Instant::now();
    let deadline = retries.deadline.saturating_add(held).min(NEVER);
    let cut = begun.checked_add(deadline).unwrap_or(begun);
    let mut standing: Option<Class> = None;
    let calls = async {
        let mut made = 0_u32;
        let mut refusing: Option<Instant> = None;
        let mut telling = told;
        loop {
            standing = None;
            // The first attempt begins the call, so that it asks for all that the call holds.
            let now = if made == 0 { begun } else { Instant::now() };
            let left = left(held, now.duration_since(begun));
            let connected = now
                .checked_add(retries.connect)
                .map_or(cut, |by| by.min(cut));
            // The attempt times its connection and its answer; this bounds the whole of it.
            let whole = (retries.connect.saturating_add(retries.answer)).saturating_add(left);
            let timed = tokio::time::timeout(whole, attempt(left, connected)).await;
            let Missed {
                class: failed,
                asked,
            } = match timed {
                Ok(Ok(answer)) => return Ok(answer),
                Ok(Err(missed)) => missed.into(),
                Err(_) => Class::Transport(Transport::Late).into(),
            };
            landed = landed.after(&failed);
            made = made.saturating_add(1);
            if !worth_again(&failed) || made >= retries.attempts.get() || Instant::now() >= cut {
                return Err(failed);
            }
            if let Class::Transport(Transport::Refused | Transport::Unconnected) = failed {
                let since = *refusing.get_or_insert(now);
                if Instant::now().duration_since(since) >= retries.refused {
                    return Err(failed);
                }
                if let Some(tell) = telling.take() {
                    tell(retries.refused.min(retries.deadline.saturating_add(held)));
                }
            } else {
                refusing = None;
            }
            // A pause the answer asked for past the deadline ends the call at once, as the
            // deadline would; one of its own is cut by the deadline as it comes.
            if let Some(asked) = asked
                && Instant::now()
                    .checked_add(asked)
                    .is_none_or(|then| then > cut)
            {
                return Err(failed);
            }
            let wait = pause(retries, made, draw()).max(asked.unwrap_or_default());
            // While refusals go on, no pause outlasts the time they may, and no attempt starts
            // after it: the call ends at that time, not a pause later.
            let ends = refusing.and_then(|since| since.checked_add(retries.refused));
            let wait = ends.map_or(wait, |ends| {
                wait.min(ends.saturating_duration_since(Instant::now()))
            });
            standing = Some(failed.clone());
            tokio::time::sleep(wait).await;
            if ends.is_some_and(|ends| Instant::now() >= ends) {
                return Err(failed);
            }
        }
    };
    let ended = tokio::time::timeout_at(cut, calls).await;
    let class = match ended {
        Ok(Ok(answer)) => return Ok(answer),
        Ok(Err(class)) => class,
        Err(_) => standing.unwrap_or(Class::Transport(Transport::Late)),
    };
    Err(Ended {
        landed: landed.after(&class),
        class,
    })
}

/// The longest a call runs, thirty years: a deadline past it is one that never comes, as tokio
/// takes one.
const NEVER: Duration = Duration::from_hours(24 * 365 * 30);

/// What a call tells, once, as it starts to try again after a refused connection: how long it goes
/// on trying.
pub type Told = dyn Fn(Duration) + Send + Sync;

/// Returns what is left of `held` once `elapsed` has passed, in whole seconds, and never more than is left.
fn left(held: Duration, elapsed: Duration) -> Duration {
    Duration::from_secs(held.saturating_sub(elapsed).as_secs())
}

/// Says whether the same call may succeed later: no answer came, but from a host that cannot be
/// reached or a server that is not trusted, or the server refused it with the code `transient`.
fn worth_again(class: &Class) -> bool {
    match class {
        Class::Transport(transport) => {
            !matches!(transport, Transport::Nowhere | Transport::Untrusted { .. })
        }
        Class::Refused(problem) => problem.refusal().code() == Code::Transient,
        Class::Unauthenticated | Class::NotTheShape { .. } | Class::Withheld(_) => false,
    }
}

/// Returns the pause after the `made`-th attempt: `draw` brought under its cap, which is `first` doubled for each attempt after the first, and at most `most`.
fn pause(retries: &Retries, made: u32, draw: u64) -> Duration {
    let doublings = made.saturating_sub(1).min(31);
    let cap = retries
        .first
        .saturating_mul(1_u32 << doublings)
        .min(retries.most);
    let nanos = u64::try_from(cap.as_nanos()).unwrap_or(u64::MAX);
    Duration::from_nanos(draw % nanos.saturating_add(1))
}

/// Returns a number drawn at random, from the keys that the standard library draws for each of its hash maps.
fn draw() -> u64 {
    RandomState::new().build_hasher().finish()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use wire::{Problem, Refusal, Text};

    use super::{Retries, left, pause, tried};
    use crate::failure::{Class, Transport};
    use crate::verdict::{Ended, Landed};

    /// An attempt asks for the whole seconds that are left of what its call holds, and never more.
    ///
    /// Scenario: a call that the server holds for 300 s, the longest wait, and one that it does
    /// not hold; the time since the call's first attempt, from nothing to past its end.
    ///
    /// Expected behavior:
    /// - at the first attempt, all 300 s are left;
    /// - after a millisecond, 299 s are; after 250.5 s, 49 s; after 299.5 s and after 400 s, none;
    /// - of a call that is not held, nothing is ever left;
    /// - no attempt asks past the end of what its call holds.
    #[test]
    fn an_attempt_asks_for_the_whole_seconds_left_of_what_its_call_holds_and_never_more() {
        let longest = Duration::from_secs(300);
        let cases = [
            (longest, Duration::ZERO, 300),
            (longest, Duration::from_millis(1), 299),
            (longest, Duration::from_millis(250_500), 49),
            (longest, Duration::from_millis(299_500), 0),
            (longest, Duration::from_secs(400), 0),
            (Duration::ZERO, Duration::from_secs(1), 0),
        ];
        for (held, elapsed, seconds) in cases {
            let asked = left(held, elapsed);
            assert_eq!(asked, Duration::from_secs(seconds), "{elapsed:?}");
            assert!(asked.is_zero() || elapsed + asked <= held, "{elapsed:?}");
        }
    }

    /// A call's end says whether any of its attempts may have landed, and not the last alone.
    ///
    /// Scenario: a call whose first attempt finds no connection, or is dropped, and whose second is
    /// refused with a problem of 404, with no pause between them; for each, nothing known before
    /// the call, then an act that may have landed before it.
    ///
    /// Expected behavior:
    /// - each call ends refused with that problem;
    /// - after no connection, and with nothing known before, no attempt may have landed;
    /// - after a dropped attempt, or with an act that may have landed before the call, one may have.
    #[test]
    fn a_call_s_end_says_whether_any_of_its_attempts_may_have_landed() {
        let refused = Class::Refused(Box::new(
            Problem::new(Refusal::unknown_name(&Text::new("dev").unwrap()), 404, None).unwrap(),
        ));
        let cases = [
            (Landed::No, Transport::Unreached, Landed::No),
            (Landed::No, Transport::Dropped, Landed::Maybe),
            (Landed::Maybe, Transport::Unreached, Landed::Maybe),
            (Landed::Maybe, Transport::Dropped, Landed::Maybe),
        ];
        let at_once = Retries {
            first: Duration::ZERO,
            ..Retries::DEFAULT
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        for (before, first, landed) in cases {
            let made = Cell::new(0);

            let ended: Result<(), Ended> = runtime.block_on(tried(
                &at_once,
                Duration::ZERO,
                before,
                (
                    |_, _| {
                        made.set(made.get() + 1);
                        std::future::ready(Err(if made.get() == 1 {
                            Class::Transport(first)
                        } else {
                            refused.clone()
                        }))
                    },
                    None,
                ),
            ));

            assert_eq!(
                ended,
                Err(Ended {
                    class: refused.clone(),
                    landed
                }),
                "{before:?}, then {first:?}"
            );
        }
    }

    /// A host that cannot be reached is said at once: its call is never tried again.
    ///
    /// Scenario: a call whose attempts each find the server's host nowhere to reach, under the
    /// default retries, as many attempts as its deadline allows, and no pause between them.
    ///
    /// Expected behavior:
    /// - the call ends `Nowhere` after one attempt.
    #[test]
    fn a_host_that_cannot_be_reached_is_said_at_once() {
        let at_once = Retries {
            first: Duration::ZERO,
            ..Retries::DEFAULT
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let made = Cell::new(0);

        let ended: Result<(), Ended> = runtime.block_on(tried(
            &at_once,
            Duration::ZERO,
            Landed::No,
            (
                |_, _| {
                    made.set(made.get() + 1);
                    std::future::ready(Err(Class::Transport(Transport::Nowhere)))
                },
                None,
            ),
        ));

        assert_eq!(
            ended.map_err(|ended| ended.class),
            Err(Class::Transport(Transport::Nowhere))
        );
        assert_eq!(made.get(), 1);
    }

    /// A pause is drawn under a cap that doubles from the first and stops at the most.
    ///
    /// Scenario: the default retries, 100 ms first and 2 s most; after the first, second, third,
    /// sixth and thousandth attempt, a draw of the cap's own nanoseconds, then a draw of one more.
    ///
    /// Expected behavior:
    /// - a draw of the cap pauses for the cap: 100 ms, 200 ms, 400 ms, then 2 s, the most, twice;
    /// - a draw one past the cap pauses for nothing, so no pause is longer than its cap.
    #[test]
    fn a_pause_is_drawn_under_a_cap_that_doubles_from_the_first_and_stops_at_the_most() {
        let retries = Retries::DEFAULT;
        let caps = [
            (1, Duration::from_millis(100)),
            (2, Duration::from_millis(200)),
            (3, Duration::from_millis(400)),
            (6, Duration::from_secs(2)),
            (1000, Duration::from_secs(2)),
        ];
        let nanos = |cap: Duration| u64::try_from(cap.as_nanos()).unwrap();

        let at_the_cap: Vec<Duration> = caps
            .iter()
            .map(|(made, cap)| pause(&retries, *made, nanos(*cap)))
            .collect();
        let past_the_cap: Vec<Duration> = caps
            .iter()
            .map(|(made, cap)| pause(&retries, *made, nanos(*cap) + 1))
            .collect();

        assert_eq!(at_the_cap, caps.map(|(_, cap)| cap));
        assert_eq!(past_the_cap, [Duration::ZERO; 5]);
    }
}
