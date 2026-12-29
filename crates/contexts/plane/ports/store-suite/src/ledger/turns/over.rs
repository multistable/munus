// SPDX-License-Identifier: Apache-2.0
//! The clauses of what rests on what was read beside the ledger: a step's turn, written only over
//! the turn it read; a signal's last value, kept over the value read and rested on by its bytes;
//! one that states a due time, kept only where the fact it names has not moved since; and several kept
//! at once, each apart.

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Signal, Space, Time};
use store::{Beside, Era, Keep, Kept, Keys, Ledger, Step, Turns, ValueOver};

use super::kept::turning;
use super::{Clause, ended, key, pulled, read, turn, written_over};
use crate::calls::{commit, due_by, opened};
use crate::factory::answered;
use crate::fixture::{EMPTY, at, author, entry, fact, step};
use crate::{Broken, Factory, Ran, judge};

/// A keep over a value read: the bytes kept, the bytes read, and what is due of it.
type Keeping<'a> = (&'a [u8], Option<&'a [u8]>, Keep);

/// Holds that a step's turn lands only where the turn under its key is still the one the step
/// read, or none stands where none was read, and that a moved head is found before a moved turn
/// (§4.6, §10).
///
/// In the space `a`, a pull keeps `u` of `r1`, open. A step that ends `u` over none, and one over
/// bytes `u` never held, each find it moved, and write nothing; a second pull moves `u`; a step
/// that ends `u` over the first `u` finds it moved; one over the `u` the second pull kept lands
/// at revision 1; and a step on the empty head over the first `u` finds the head moved. Then `u`
/// reads ended, as the step that landed wrote it.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_step_s_turn_lands_only_over_the_turn_it_read<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::AStepSTurnLandsOnlyOverTheTurnItRead;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let first = turn(("r1", "u"), &[("t1", 0)], "u first");
            let second = turn(("r1", "u"), &[("t1", 0), ("t2", 0)], "u second");
            let never = turn(("r1", "u"), &[], "never held");
            let closing = ended(turn(("r1", "u"), &[("t1", 0), ("t2", 0)], "u ended"));
            let moved = vec![(Id("r1".to_owned()), Generation(1), Name("u".to_owned()))];
            judge::equal(
                "the first pull",
                &pulled(&store, &a, &first, None).await?,
                &Keep::Kept,
            )?;
            let stale = [None, Some(&never)];
            for (n, read) in stale.into_iter().enumerate() {
                let step = turning(
                    &a,
                    era,
                    EMPTY,
                    &format!("stale{n}"),
                    vec![written_over(closing.clone(), read)],
                );
                judge::moved_turns(&commit(&store, step).await, moved.clone())?;
            }
            let again = pulled(&store, &a, &second, Some(&first)).await?;
            judge::equal("the second pull", &again, &Keep::Kept)?;
            let behind = turning(
                &a,
                era,
                EMPTY,
                "behind",
                vec![written_over(closing.clone(), Some(&first))],
            );
            judge::moved_turns(&commit(&store, behind).await, moved)?;
            let ending = turning(
                &a,
                era,
                EMPTY,
                "end",
                vec![written_over(closing.clone(), Some(&second))],
            );
            judge::landed(&commit(&store, ending).await, at(1, 1))?;
            let late = turning(
                &a,
                era,
                EMPTY,
                "late",
                vec![written_over(closing.clone(), Some(&first))],
            );
            judge::moved_head(&commit(&store, late).await, at(1, 1))?;
            let due = Turns {
                era,
                head: at(1, 1),
                turns: vec![closing],
            };
            judge::equal(
                "`u` after the step",
                &read(&store, &a, key("r1", "u")).await?,
                &due,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a signal's last value is kept over the value read only while it still stands, or
/// none stands where none was read, and that a step resting on a value by its bytes lands only
/// while that value stands; neither takes a revision of its own (§1.3).
///
/// In the space `a`, the cursor `c`'s value `1` is kept over none; `2` over none, and over `0`,
/// each find it moved; `2` over `1` is kept. A step resting on `c`'s value `1`, and one resting on
/// none of it, each find the signal changed; one resting on `c`'s `2` and on none of `d` lands at
/// revision 1. Then `c` reads `2`.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_value_is_kept_and_rested_on_only_as_it_was_read<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::AValueIsKeptAndRestedOnOnlyAsItWasRead;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let (c, d) = (Id("c".to_owned()), Id("d".to_owned()));
            let value = |bytes: &[u8]| Kept {
                at: kernel::shape::ledger::Time(1),
                value: bytes.to_vec(),
                due: None,
            };
            let keeps: [Keeping<'_>; 4] = [
                (b"1", None, Keep::Kept),
                (b"2", None, Keep::Moved),
                (b"2", Some(b"0"), Keep::Moved),
                (b"2", Some(b"1"), Keep::Kept),
            ];
            for (kept, over_read, due) in keeps {
                let answer = store
                    .keep_over(&a, (Signal::Cursor, &c), value(kept), EMPTY, over_read)
                    .await;
                let what = format!("the keep of {kept:?} over {over_read:?}");
                judge::equal(&what, &answered("keep_over", answer)?, &due)?;
            }
            let resting = |name: &str, rests: Vec<(&Id, Option<&[u8]>)>| {
                let mut step = turning(&a, era, EMPTY, name, Vec::new());
                step.values = (rests.into_iter())
                    .map(|(about, read)| ValueOver {
                        signal: Signal::Cursor,
                        about: about.clone(),
                        read: read.map(<[u8]>::to_vec),
                    })
                    .collect();
                step
            };
            let changed = vec![(Signal::Cursor, c.clone())];
            let stale = resting("stale", vec![(&c, Some(b"1"))]);
            judge::moved_signals(&commit(&store, stale).await, changed.clone())?;
            let unread = resting("unread", vec![(&c, None)]);
            judge::moved_signals(&commit(&store, unread).await, changed)?;
            let standing = resting("standing", vec![(&c, Some(b"2")), (&d, None)]);
            judge::landed(&commit(&store, standing).await, at(1, 1))?;
            let last = store.signal(&a, Signal::Cursor, &c).await;
            let last = answered("signal", last)?.map(|kept| kept.value);
            judge::equal("`c`'s last value", &last, &Some(b"2".to_vec()))?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Returns a step of one entry on a head that writes the fact `h`, due at `due`.
fn holding(s: &Space, era: Era, on: Bookmark, name: &str, due: u64) -> Step {
    let next = at(1, on.revision.0 + 1);
    let keys = Keys {
        due: Some(Time(due)),
        ..Keys::default()
    };
    step(
        s,
        era,
        on,
        vec![entry(next, 1, &author("p"), name, name.as_bytes())],
        vec![fact("h", b"h", keys)],
    )
}

/// The value that came at `when`, its bytes its time, stating the due time `due` or none.
fn came(when: u64, due: Option<u64>) -> Kept {
    Kept {
        at: Time(when),
        value: when.to_string().into_bytes(),
        due: due.map(Time),
    }
}

/// Holds that a keep over a value read in the space `s`, of the signal and what it names, of the
/// value that came at `when` stating `due`, decided at `decided` over the bytes `read`, answers
/// `due_answer`; `what` says which keep it is.
async fn keeps<B: Beside>(
    store: &B,
    (s, what): (&Space, &str),
    (signal, about): (Signal, &Id),
    (when, due): (u64, Option<u64>),
    (decided, read, due_answer): (Bookmark, Option<&[u8]>, Keep),
) -> Result<(), String> {
    let answer = store
        .keep_over(s, (signal, about), came(when, due), decided, read)
        .await;
    judge::equal(what, &answered("keep_over", answer)?, &due_answer)
}

/// Holds that a signal's last value kept over the value read, where it states a due time, is kept
/// only where the fact it names has not moved after the place it was decided at, and then moves
/// that fact's due time; where it moved, nothing is written, the value nor the due time (§1.3,
/// §3.2).
///
/// In the space `a`, a step writes the fact `h`, due at 100, at (1, 1). A heartbeat about `h`
/// decided there, due at 150, is kept over none, and `h` falls due by 150. A second step moves `h`
/// to 200 at (1, 2). A heartbeat decided at (1, 1), due at 300, kept over the first, finds `h`
/// moved and writes nothing: the first is still kept, and `h` falls due by 200. One decided at
/// (1, 2), due at 250, is kept, and `h` falls due by 250. One decided at (1, 9), past the head, a
/// place the space does not hold, due at 400, finds `h` moved, as decided on what is gone, and
/// writes nothing: the one decided at (1, 2) is still kept. Progress about `h` decided at (1, 1),
/// stating 350, over none, finds `h` moved, as a first value does, and writes nothing; stating no
/// due time, it is kept over none, since it says nothing of when `h` falls due; and a heartbeat
/// about `ghost`, which no fact is, stating 5, is kept over none and moves nothing.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_value_that_states_a_due_time_is_kept_only_where_its_fact_has_not_moved<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::AValueThatStatesADueTimeIsKeptOnlyWhereItsFactHasNotMoved;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let (h, ghost) = (Id("h".to_owned()), Id("ghost".to_owned()));
            let beat = (Signal::Heartbeat, &h);
            let one = holding(&a, era, EMPTY, "one", 100);
            judge::landed(&commit(&store, one).await, at(1, 1))?;
            let (what, first) = ((&a, "the first heartbeat"), (at(1, 1), None, Keep::Kept));
            keeps(&store, what, beat, (10, Some(150)), first).await?;
            due_by(&store, &a, 150).await?;
            let two = holding(&a, era, at(1, 1), "two", 200);
            judge::landed(&commit(&store, two).await, at(1, 2))?;
            let stale = (at(1, 1), Some(&b"10"[..]), Keep::Moved);
            let what = (&a, "a heartbeat on a moved fact");
            keeps(&store, what, beat, (20, Some(300)), stale).await?;
            let last = answered("signal", store.signal(&a, Signal::Heartbeat, &h).await)?;
            judge::equal("the heartbeat kept", &last, &Some(came(10, Some(150))))?;
            due_by(&store, &a, 200).await?;
            let fresh = (at(1, 2), Some(&b"10"[..]), Keep::Kept);
            let what = (&a, "a heartbeat on the fact");
            keeps(&store, what, beat, (30, Some(250)), fresh).await?;
            due_by(&store, &a, 250).await?;
            let past = (at(1, 9), Some(&b"30"[..]), Keep::Moved);
            let what = (&a, "a heartbeat decided past the head");
            keeps(&store, what, beat, (60, Some(400)), past).await?;
            let last = answered("signal", store.signal(&a, Signal::Heartbeat, &h).await)?;
            judge::equal(
                "the heartbeat still kept",
                &last,
                &Some(came(30, Some(250))),
            )?;
            let progress = (Signal::Progress, &h);
            let first = (at(1, 1), None, Keep::Moved);
            let what = (&a, "a first value on a moved fact");
            keeps(&store, what, progress, (35, Some(350)), first).await?;
            let none = answered("signal", store.signal(&a, Signal::Progress, &h).await)?;
            judge::equal("no progress kept", &none, &None)?;
            let none = (at(1, 1), None, Keep::Kept);
            keeps(
                &store,
                (&a, "progress stating none"),
                progress,
                (40, None),
                none,
            )
            .await?;
            let nowhere = (Signal::Heartbeat, &ghost);
            let none = (at(1, 2), None, Keep::Kept);
            keeps(
                &store,
                (&a, "a heartbeat about no fact"),
                nowhere,
                (50, Some(5)),
                none,
            )
            .await?;
            due_by(&store, &a, 250).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that several values kept at once, each over the value read, are each kept as one kept alone is
/// ([`Beside::keep_each`]): one that was not read as it stands, and one whose fact moved since, are not
/// kept, and keep none of the rest out; the answer says whether every one was (§1.3).
///
/// In the space `a`, a step writes the fact `h`, due at 100, at (1, 1). Two heartbeats kept at once and
/// decided there, about `h` over none, due at 150, and about `ghost`, which no fact is, over none, are
/// both kept, and `h` falls due by 150. A second step moves `h` to 200 at (1, 2). Three kept at once and
/// decided at (1, 1), about `h` over the first, about `ghost` over the first and about `other` over
/// bytes it never held, find that some moved: the one about `ghost` is kept, those about `h` and `other`
/// are not, and `h` falls due by 200. None kept at once answers that every one was kept.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn several_values_kept_at_once_each_stand_apart<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::SeveralValuesKeptAtOnceEachStandApart;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let over = |about: &str, read: Option<&[u8]>| ValueOver {
                signal: Signal::Heartbeat,
                about: Id(about.to_owned()),
                read: read.map(<[u8]>::to_vec),
            };
            let one = holding(&a, era, EMPTY, "one", 100);
            judge::landed(&commit(&store, one).await, at(1, 1))?;
            let first = vec![
                (over("h", None), came(10, Some(150))),
                (over("ghost", None), came(10, None)),
            ];
            let answer = store.keep_each(&a, first, at(1, 1)).await;
            let answer = answered("keep_each", answer)?;
            judge::equal("the first two", &answer, &Keep::Kept)?;
            due_by(&store, &a, 150).await?;
            let two = holding(&a, era, at(1, 1), "two", 200);
            judge::landed(&commit(&store, two).await, at(1, 2))?;
            let next = vec![
                (over("h", Some(b"10")), came(20, Some(300))),
                (over("ghost", Some(b"10")), came(20, None)),
                (over("other", Some(b"10")), came(20, None)),
            ];
            let answer = store.keep_each(&a, next, at(1, 1)).await;
            let answer = answered("keep_each", answer)?;
            judge::equal("the next three", &answer, &Keep::Moved)?;
            let stand = [
                ("h", Some(came(10, Some(150)))),
                ("ghost", Some(came(20, None))),
                ("other", None),
            ];
            for (about, kept) in stand {
                let last = store
                    .signal(&a, Signal::Heartbeat, &Id(about.to_owned()))
                    .await;
                let what = format!("the value kept about `{about}`");
                judge::equal(&what, &answered("signal", last)?, &kept)?;
            }
            due_by(&store, &a, 200).await?;
            let answer = store.keep_each(&a, Vec::new(), at(1, 1)).await;
            let answer = answered("keep_each", answer)?;
            judge::equal("none at once", &answer, &Keep::Kept)?;
            Ok(Ran::Held)
        }
        .await,
    )
}
