// SPDX-License-Identifier: Apache-2.0
//! The clauses of what a step and a pull keep of a turn, read back by each key; of a turn a step
//! names twice; of a pull's keep over the turn it read; and of the bound on a turn's numbers.

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Space};
use store::{Beside, Era, Error, Keep, Ledger, Step, TurnBy, TurnOver, Turns};

use super::{Clause, ended, key, pulled, read, turn, written_over};
use crate::calls::{commit, opened};
use crate::fixture::{EMPTY, at, author, entry, space, step};
use crate::{Broken, Factory, Ran, judge};

/// Returns a step of one entry on a head, keeping the turns given, each over the turn read.
pub(super) fn turning(s: &Space, era: Era, on: Bookmark, name: &str, turns: Vec<TurnOver>) -> Step {
    let next = at(1, on.revision.0 + 1);
    let made = vec![entry(next, 2, &author("p"), name, name.as_bytes())];
    let mut one = step(s, era, on, made, Vec::new());
    one.turns = turns;
    one
}

/// Holds that the turns a step and a pull keep read back by their own key, by a task each fetched
/// and by the registration of those open, each space apart, that a refused step keeps none, and
/// that a pull moves no head (§4.6).
///
/// In the space `a`, a first step keeps `u` of `r1`, open, which fetched `t1` at revision 1, and
/// `v` of `r2`, open, which fetched `t2` at 1 and `t1` at 1; a pull keeps `w` of `r1`, open,
/// which fetched `t1` at 2, over none; a second step keeps `u` ended; a third, on a head that has
/// moved, keeps `x` of `r3` and is refused. In the space `b`, a step keeps a `u` of `r1` of its
/// own. Then in `a`: `u` by its key reads ended, at the second step's head; a key nothing holds
/// reads none; `t1` reads `u` and `v`, both fetched it at 1, by their keys, then `w`, which
/// fetched it at 2; `t2` reads `v`; `r1`'s open turns are `w` alone, `r2`'s `v`, and `r3`'s none.
/// `u` in `b` reads `b`'s own, at `b`'s head.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_turns_steps_and_pulls_keep_read_back_by_each_key<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::TheTurnsStepsAndPullsKeepReadBackByEachKey;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let other = space("b");
            let opened_u = turn(("r1", "u"), &[("t1", 1)], "u open");
            let opened_v = turn(("r2", "v"), &[("t2", 1), ("t1", 1)], "v open");
            let pulled_w = turn(("r1", "w"), &[("t1", 2)], "w open");
            let ended_u = ended(turn(("r1", "u"), &[("t1", 1)], "u ended"));
            let refused_x = turn(("r3", "x"), &[], "x open");
            let theirs = turn(("r1", "u"), &[], "b's u");
            let first = turning(
                &a,
                era,
                EMPTY,
                "one",
                vec![
                    written_over(opened_u.clone(), None),
                    written_over(opened_v.clone(), None),
                ],
            );
            judge::landed(&commit(&store, first).await, at(1, 1))?;
            let kept = pulled(&store, &a, &pulled_w, None).await?;
            judge::equal("the pull of `w` over none", &kept, &Keep::Kept)?;
            let second = turning(
                &a,
                era,
                at(1, 1),
                "two",
                vec![written_over(ended_u.clone(), Some(&opened_u))],
            );
            judge::landed(&commit(&store, second).await, at(1, 2))?;
            let late = turning(
                &a,
                era,
                at(1, 1),
                "late",
                vec![written_over(refused_x, None)],
            );
            judge::moved_head(&commit(&store, late).await, at(1, 2))?;
            let beside = turning(
                &other,
                era,
                EMPTY,
                "b",
                vec![written_over(theirs.clone(), None)],
            );
            judge::landed(&commit(&store, beside).await, at(1, 1))?;

            let found = |head, turns| Turns { era, head, turns };
            let id = |text: &str| Id(text.to_owned());
            let in_a = |turns| found(at(1, 2), turns);
            let reads = [
                (&a, key("r1", "u"), in_a(vec![ended_u.clone()])),
                (&a, key("r9", "u"), in_a(Vec::new())),
                (
                    &a,
                    TurnBy::Fetched(id("t1")),
                    in_a(vec![ended_u, opened_v.clone(), pulled_w.clone()]),
                ),
                (&a, TurnBy::Fetched(id("t2")), in_a(vec![opened_v.clone()])),
                (&a, TurnBy::Open(id("r1")), in_a(vec![pulled_w])),
                (&a, TurnBy::Open(id("r2")), in_a(vec![opened_v])),
                (&a, TurnBy::Open(id("r3")), in_a(Vec::new())),
                (&other, key("r1", "u"), found(at(1, 1), vec![theirs])),
            ];
            for (in_space, by, due) in reads {
                let what = format!("the turns of `{}` by {by:?}", in_space.0.0);
                judge::equal(&what, &read(&store, in_space, by).await?, &due)?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a turn a step names twice is kept at its last, each task it fetched twice at its first
/// place (§4.6).
///
/// In the space `a`, a step keeps `u` of `r1` as `u first`, which fetched `t1` at revision 1, and
/// then as `u last`, which fetched `t2` at 1, `t3` at 2, `t2` again at 3 and `t4` at 4, each over
/// none. Then `u` reads as `u last`, which fetched `t2` at 1, `t3` at 2 and `t4` at 4; `t2` reads
/// it, and `t1` none.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_turn_named_twice_in_one_step_is_kept_at_its_last<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::ATurnNamedTwiceInOneStepIsKeptAtItsLast;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let first = turn(("r1", "u"), &[("t1", 1)], "u first");
            let fetched = [("t2", 1), ("t3", 2), ("t2", 3), ("t4", 4)];
            let last = turn(("r1", "u"), &fetched, "u last");
            let over = vec![written_over(first, None), written_over(last, None)];
            let twice = turning(&a, era, EMPTY, "one", over);
            judge::landed(&commit(&store, twice).await, at(1, 1))?;
            let kept = turn(("r1", "u"), &[("t2", 1), ("t3", 2), ("t4", 4)], "u last");
            let found = |turns| Turns {
                era,
                head: at(1, 1),
                turns,
            };
            let id = |text: &str| Id(text.to_owned());
            let reads = [
                (key("r1", "u"), found(vec![kept.clone()])),
                (TurnBy::Fetched(id("t2")), found(vec![kept])),
                (TurnBy::Fetched(id("t1")), found(Vec::new())),
            ];
            for (by, due) in reads {
                let what = format!("the turns by {by:?}");
                judge::equal(&what, &read(&store, &a, by).await?, &due)?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a pull's turn is kept only where the turn under its key is still the one read, or
/// none was read and none stands, and that a turn a step or another pull moved since is not
/// written (§1.3, §4.6).
///
/// In the space `a`, a pull keeps `u` of `r1` over none; a second pull of `u` over none, and a
/// third over bytes `u` never held, each find it moved; a step ends `u`; a pull over the open `u`
/// it read before finds it moved; a pull over the ended `u` keeps it. In the space `b`, a pull of
/// the same key over none keeps it. Then `u` reads as the last pull kept it, at the step's head,
/// and `b`'s as its own pull kept it, at the empty head.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_pull_keeps_its_turn_only_over_the_turn_it_read<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::APullKeepsItsTurnOnlyOverTheTurnItRead;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let other = space("b");
            let open = turn(("r1", "u"), &[("t1", 0)], "u open");
            let again = turn(("r1", "u"), &[("t1", 0), ("t2", 0)], "u again");
            let never = turn(("r1", "u"), &[], "never held");
            let ended_u = ended(turn(("r1", "u"), &[("t1", 0)], "u ended"));
            let after = ended(turn(("r1", "u"), &[("t1", 0)], "u after"));
            let pulls = [
                (&a, &open, None, Keep::Kept),
                (&a, &again, None, Keep::Moved),
                (&a, &again, Some(&never), Keep::Moved),
            ];
            for (in_space, kept, over, due) in pulls {
                let what = format!(
                    "the pull of `{}` over {over:?}",
                    String::from_utf8_lossy(&kept.written)
                );
                judge::equal(&what, &pulled(&store, in_space, kept, over).await?, &due)?;
            }
            let ending = turning(
                &a,
                era,
                EMPTY,
                "end",
                vec![written_over(ended_u.clone(), Some(&open))],
            );
            judge::landed(&commit(&store, ending).await, at(1, 1))?;
            let stale = pulled(&store, &a, &again, Some(&open)).await?;
            judge::equal("the pull over the turn a step ended", &stale, &Keep::Moved)?;
            let over = pulled(&store, &a, &after, Some(&ended_u)).await?;
            judge::equal("the pull over the ended turn", &over, &Keep::Kept)?;
            let apart = pulled(&store, &other, &open, None).await?;
            judge::equal("the pull in `b` over none", &apart, &Keep::Kept)?;
            let in_a = Turns {
                era,
                head: at(1, 1),
                turns: vec![after],
            };
            judge::equal(
                "`u` in `a`",
                &read(&store, &a, key("r1", "u")).await?,
                &in_a,
            )?;
            let in_b = Turns {
                era,
                head: EMPTY,
                turns: vec![open],
            };
            judge::equal(
                "`u` in `b`",
                &read(&store, &other, key("r1", "u")).await?,
                &in_b,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a step or a pull whose turn names an incarnation or a revision not below 2^63 is
/// refused whole as `too_large`, before a moved head, and so is a read by such a key.
///
/// In the space `a`: a step on a head that has not been reached keeps a turn at the incarnation
/// 2^63; another, on the empty head, one that fetched a task at the revision 2^63; a pull keeps a
/// turn at the incarnation 2^63; the turns are read by the key of that incarnation. Then a step
/// that keeps no turn lands at revision 1, and the turn `u` reads none.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_number_past_a_store_s_integer_in_a_turn_is_refused_whole<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::ANumberPastAStoreSIntegerInATurnIsRefusedWhole;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let past = 1_u64 << 63;
            let mut far = turn(("r1", "u"), &[], "far");
            far.incarnation = Generation(past);
            let mut late = turn(("r1", "u"), &[("t1", 0)], "late");
            if let Some(fetched) = late.fetched.first_mut() {
                fetched.revision = Revision(past);
            }
            let unreached = turning(
                &a,
                era,
                at(1, 5),
                "far",
                vec![written_over(far.clone(), None)],
            );
            judge::refused(&commit(&store, unreached).await, Error::TooLarge)?;
            let fetching = turning(&a, era, EMPTY, "late", vec![written_over(late, None)]);
            judge::refused(&commit(&store, fetching).await, Error::TooLarge)?;
            let pull = store.pull(&a, far, None).await;
            judge::equal(
                "the pull at the incarnation 2^63",
                &pull,
                &Err(Error::TooLarge),
            )?;
            let by = TurnBy::Key(Id("r1".to_owned()), Generation(past), Name("u".to_owned()));
            let asked = store.turns(&a, by).await;
            judge::equal(
                "the read at the incarnation 2^63",
                &asked.err(),
                &Some(Error::TooLarge),
            )?;
            let plain = turning(&a, era, EMPTY, "plain", Vec::new());
            judge::landed(&commit(&store, plain).await, at(1, 1))?;
            let none = Turns {
                era,
                head: at(1, 1),
                turns: Vec::new(),
            };
            judge::equal(
                "`u` after the refusals",
                &read(&store, &a, key("r1", "u")).await?,
                &none,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}
