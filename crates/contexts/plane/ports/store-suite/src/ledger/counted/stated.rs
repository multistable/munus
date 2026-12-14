// SPDX-License-Identifier: Apache-2.0
//! The clauses of what a fact states it counts in, of one id it states twice, of the ids counted
//! once, and of a fact left out (§1.4, §6.7).

use kernel::shape::ledger::{Time, Window};
use store::{Counted, Ledger};

use super::{Asked, Clause, counted, counting, counts, writing};
use crate::calls::{commit, opened};
use crate::fixture::{EMPTY, at, space};
use crate::{Broken, Factory, Ran, judge};

/// Holds that what a fact's last step states it counts in is what it counts in, in each group, each
/// measure and each space apart, with the era and the head the count was read at, and that a
/// refused step changes nothing of it (§1.4).
///
/// In the space `a`, a first step makes `f`, which counts in `m` at `s1` and in `n` at `s1`, and
/// `g`, which counts in `m` at `s1` and at `s2`. A second states that `f` counts in `n` at `s2`
/// alone. A step on a moved head states that `g` counts in nothing, and is refused. In the space
/// `b`, a step makes `f`, which counts in `m` at `s1`. Then `m` counts 1 at `s1` and 1 at `s2`, `n`
/// none at `s1` and 1 at `s2`, a group and a measure never stated none, and `m` at `s1` counts 1 in
/// `b`, at its head. A third step states that `g` counts in nothing, and `m` counts none in `a`.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_fact_counts_in_each_group_it_states_until_its_next_step<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AFactCountsInEachGroupItStatesUntilItsNextStep;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let b = space("b");
            let in_both = |name: &str, one, two| counting(name, vec![one, two]);
            let first = vec![
                in_both("f", counts("m", "s1", "f", 1), counts("n", "s1", "f", 1)),
                in_both("g", counts("m", "s1", "g", 1), counts("m", "s2", "g", 1)),
            ];
            let first = writing(&a, era, EMPTY, "one", first);
            judge::landed(&commit(&store, first).await, at(1, 1))?;
            let moved = vec![counting("f", vec![counts("n", "s2", "f", 2)])];
            let moved = writing(&a, era, at(1, 1), "two", moved);
            judge::landed(&commit(&store, moved).await, at(1, 2))?;
            let late = vec![counting("g", Vec::new())];
            let late = writing(&a, era, at(1, 1), "late", late);
            judge::moved_head(&commit(&store, late).await, at(1, 2))?;
            let beside = vec![counting("f", vec![counts("m", "s1", "f", 1)])];
            let beside = writing(&b, era, EMPTY, "b", beside);
            judge::landed(&commit(&store, beside).await, at(1, 1))?;

            let due = |head, count| Counted { era, head, count };
            let reads: [(_, Asked<'_>, _); 7] = [
                (&a, ("m", "s1", None, 9, None), due(at(1, 2), 1)),
                (&a, ("m", "s2", None, 9, None), due(at(1, 2), 1)),
                (&a, ("n", "s1", None, 9, None), due(at(1, 2), 0)),
                (&a, ("n", "s2", None, 9, None), due(at(1, 2), 1)),
                (&a, ("m", "s3", None, 9, None), due(at(1, 2), 0)),
                (&a, ("o", "s1", None, 9, None), due(at(1, 2), 0)),
                (&b, ("m", "s1", None, 9, None), due(at(1, 1), 1)),
            ];
            for (in_space, asked, read) in reads {
                let what = format!("the count of {asked:?} in `{}`", in_space.0.0);
                judge::equal(&what, &counted(&store, in_space, asked).await?, &read)?;
            }
            let ended = vec![counting("g", Vec::new())];
            let ended = writing(&a, era, at(1, 2), "three", ended);
            judge::landed(&commit(&store, ended).await, at(1, 3))?;
            for point in ["s1", "s2"] {
                let now = counted(&store, &a, ("m", point, None, 9, None)).await?;
                judge::equal("the count once `g` ended", &now, &due(at(1, 3), 0))?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a fact that states one id twice in one group counts it from the later of the two times
/// it states, whichever it states first, as the kernel's `Counts` says (§1.4).
///
/// In the space `a`, a step makes `f`, which counts `x` in `m` at `s` from 9 and then from 5, and
/// `g`, which counts `y` there from 5 and then from 9. Read at 20, a fixed window from 9 up to 10
/// holds both, and one from 5 up to 9 neither.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_fact_that_states_one_id_twice_in_a_group_counts_it_from_the_later<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AFactThatStatesOneIdTwiceInAGroupCountsItFromTheLater;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let twice = |fact: &str, once: &str, first, then| {
                let each = vec![counts("m", "s", once, first), counts("m", "s", once, then)];
                counting(fact, each)
            };
            let facts = vec![twice("f", "x", 9, 5), twice("g", "y", 5, 9)];
            let made = writing(&a, era, EMPTY, "one", facts);
            judge::landed(&commit(&store, made).await, at(1, 1))?;
            let fixed = |from, to| {
                Some(Window::Fixed {
                    from: Time(from),
                    to: Time(to),
                })
            };
            for (window, count) in [(fixed(9, 10), 2), (fixed(5, 9), 0)] {
                let what = format!("the count in {window:?} at 20");
                let found = counted(&store, &a, ("m", "s", window, 20, None)).await?;
                judge::equal(&what, &found.count, &count)?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an id counts once whatever facts count it, until the last of them stops, and that a
/// fact left out leaves the others that count the same id (§1.4, §6.7).
///
/// `f1` and `f2` count `x`, and `f3` counts `y`, in one group: the group counts 2, and 2 without `f1`
/// and without `x`, which is no fact, and 1 without `f3`. Once `f1` counts in nothing it counts 2 still, and without `f2`
/// 1; once `f2` does too, 1.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_id_counts_once_and_a_fact_is_left_out_by_its_own_id<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AnIdCountsOnceAndAFactIsLeftOutByItsOwnId;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let one = |fact: &str, once| counting(fact, vec![counts("m", "s", once, 1)]);
            let first = vec![one("f1", "x"), one("f2", "x"), one("f3", "y")];
            let ended = |fact: &str| vec![counting(fact, Vec::new())];
            let steps = [
                (
                    first,
                    vec![(None, 2), (Some("f1"), 2), (Some("x"), 2), (Some("f3"), 1)],
                ),
                (ended("f1"), vec![(None, 2), (Some("f2"), 1)]),
                (ended("f2"), vec![(None, 1), (Some("f3"), 0)]),
            ];
            let mut on = EMPTY;
            for (n, (facts, reads)) in steps.into_iter().enumerate() {
                let next = at(1, on.revision.0 + 1);
                let made = writing(&a, era, on, &format!("step {n}"), facts);
                judge::landed(&commit(&store, made).await, next)?;
                on = next;
                for (without, count) in reads {
                    let what = format!("the count without {without:?} after step {n}");
                    let found = counted(&store, &a, ("m", "s", None, 9, without)).await?;
                    judge::equal(
                        &what,
                        &found,
                        &Counted {
                            era,
                            head: on,
                            count,
                        },
                    )?;
                }
            }
            Ok(Ran::Held)
        }
        .await,
    )
}
