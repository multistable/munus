// SPDX-License-Identifier: Apache-2.0
//! The clause of the bound on a store's numbers: a generation, a revision, a time, an era and an
//! interval of seats' first and last points are below 2^63, and a step, a read or a signal that
//! names a greater one is refused whole.

use kernel::shape::ledger::{Bookmark, Name, Signal, Space, Time};
use kernel::shape::seats::Region;
use store::{Beside, By, Era, Error, Guard, Keys, Ledger, Step};

use super::{Clause, begun, value};
use crate::calls::{commit, found, head_is, read, unwritten};
use crate::factory::answered;
use crate::fixture::{EMPTY, at, author, entry, fact, id, space, step};
use crate::{Broken, Factory, Ran, judge};

/// The least number a store's integer does not hold: 2^63.
const PAST: u64 = 1 << 63;

/// The largest number a store's integer holds.
const LARGEST: u64 = PAST - 1;

/// Holds that a step, a read or a signal that names a generation, a revision, a time, an era or
/// an interval's first or last point not below 2^63 is refused whole as `too_large`, before a
/// stale era or a moved head, and writes nothing, and that one just below it is kept.
///
/// After one step, steps on its head each name one number at 2^63, and each number a step can
/// carry is named by one of them: the era; the head expected, its generation and its revision; an
/// entry's generation, its revision and its time, in a step of one entry and in each of two; a
/// guard's time and a fact's due time, alone and in each of two; and the first and the last point
/// of an interval a fact covers. Each is committed as it is, beside a stale era, and on a moved
/// head. Each is refused as `too_large`, and the head is as before: no entry and no fact of any of
/// them is written. A read by an interval up to 2^63 is refused as
/// `too_large`. A value of a signal, and a last time the plane could admit, whose time or due
/// time is 2^63, and a value decided at a generation or a revision of 2^63, are refused as
/// `too_large`, and the value kept before reads still. A step whose fact covers an interval up to
/// 2^63 - 1, a signal's value decided at 2^63 - 1 and a last time at 2^63 - 1 are each kept and
/// read back, the fact by a read by the interval's last point.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_number_past_a_store_s_integer_is_refused_whole<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::ANumberPastAStoreSIntegerIsRefusedWhole;
    clause.judged(
        async {
            let (_place, store, s, era) = begun(factory).await?;
            let on = at(1, 1);
            let named = |name: &str, place, time| {
                let made = entry(place, time, &author("p"), name, name.as_bytes());
                step(&s, era, on, vec![made], Vec::new())
            };
            let past = too_large(&named, era);
            let entries: Vec<String> = past
                .iter()
                .flat_map(|step| step.entries.iter().map(|entry| entry.id.0.clone()))
                .collect();
            let facts: Vec<String> = past
                .iter()
                .flat_map(|step| step.facts.iter().map(|fact| fact.id.0.clone()))
                .collect();
            for past in past {
                judge::refused(&commit(&store, past).await, Error::TooLarge)?;
            }
            head_is(&store, &s, on).await?;
            unwritten(&store, &s, &entries).await?;
            for covered in &facts {
                found(&store, &s, By::Facts(vec![id(covered)]), &[]).await?;
            }
            let past = read(&store, &s, By::Region(slots(LARGEST, PAST))).await;
            let refused = past.map_err(|found| found.ends_with("answered `too_large`"));
            judge::equal(
                "a read by an interval up to 2^63",
                &refused.err(),
                &Some(true),
            )?;
            let mut largest = named("largest", at(2, LARGEST), LARGEST);
            let mut keys = due(LARGEST);
            keys.regions = vec![slots(0, LARGEST)];
            largest.facts = vec![fact("largest", b"largest", keys)];
            judge::landed(&commit(&store, largest).await, at(2, LARGEST))?;
            let kept = [("largest", b"largest".as_slice())];
            found(&store, &s, By::Facts(vec![id("largest")]), &kept).await?;
            let last = By::Region(slots(LARGEST - 1, LARGEST));
            found(&store, &s, last, &kept).await?;
            let (t, beat) = (id("t"), Signal::Heartbeat);
            let kept = value(5, "kept", Some(6));
            answered("keep", store.keep(&s, beat, &t, kept.clone(), on).await)?;
            let past = [
                (value(PAST, "past", None), on),
                (value(5, "due past", Some(PAST)), on),
                (value(7, "decided past", Some(8)), at(PAST, 1)),
                (value(7, "decided past", Some(8)), at(1, PAST)),
            ];
            for (past, decided) in past {
                let refused = store.keep(&s, beat, &t, past, decided).await;
                judge::equal("a value past 2^63, kept", &refused, &Err(Error::TooLarge))?;
            }
            let last = answered("signal", store.signal(&s, beat, &t).await)?;
            judge::equal("the value kept before one past 2^63", &last, &Some(kept))?;
            let below = value(LARGEST, "largest", Some(LARGEST));
            let decided = at(LARGEST, LARGEST);
            answered(
                "keep",
                store.keep(&s, beat, &t, below.clone(), decided).await,
            )?;
            let last = answered("signal", store.signal(&s, beat, &t).await)?;
            judge::equal("the value kept at 2^63 - 1", &last, &Some(below))?;
            last_able(&store, &s).await
        }
        .await,
    )
}

/// Returns the steps on the head at (1, 1) that each name one number at 2^63, every number a step
/// can carry named by one of them, each as it is, beside a stale era, and on a moved head, so that
/// a number left unchecked is answered by the check that comes after the bound.
fn too_large(named: &impl Fn(&str, Bookmark, u64) -> Step, era: Era) -> Vec<Step> {
    let mut each = alone(named);
    each.extend(in_two(named));
    each.into_iter()
        .flat_map(|past| {
            let mut stale = past.clone();
            stale.era = Era(stale.era.0.max(era.0).wrapping_add(1));
            let mut moved = past.clone();
            if moved.expected == at(1, 1) {
                moved.expected = EMPTY;
            }
            [past, stale, moved]
        })
        .collect()
}

/// Returns the steps of one entry, one guard or one fact that each name one number at 2^63: the
/// era, the head expected by its generation and by its revision, the entry's generation, revision
/// and time, the guard's time, the fact's due time, and an interval's first and last point.
fn alone(named: &impl Fn(&str, Bookmark, u64) -> Step) -> Vec<Step> {
    let mut past_era = named("era", at(1, 2), 1);
    past_era.era = Era(PAST);
    let mut expected = named("expected", at(1, 2), 1);
    expected.expected = at(PAST, 1);
    let mut expected_revision = named("expected revision", at(1, 2), 1);
    expected_revision.expected = at(1, PAST);
    let mut guard = named("guard", at(1, 2), 1);
    guard.signals = vec![Guard {
        signal: Signal::Heartbeat,
        about: id("t"),
        at: Time(PAST),
    }];
    let mut due_past = named("due", at(1, 2), 1);
    due_past.facts = vec![fact("due", b"due", due(PAST))];
    let covering = |region| Keys {
        regions: vec![region],
        ..Keys::default()
    };
    let mut from_past = named("from", at(1, 2), 1);
    from_past.facts = vec![fact("from", b"from", covering(slots(PAST, PAST + 1)))];
    let mut to_past = named("to", at(1, 2), 1);
    to_past.facts = vec![fact("to", b"to", covering(slots(0, PAST)))];
    vec![
        past_era,
        expected,
        expected_revision,
        named("generation", at(PAST, 2), 1),
        named("revision", at(2, PAST), 1),
        named("time", at(1, 2), PAST),
        guard,
        due_past,
        from_past,
        to_past,
    ]
}

/// Returns the steps of two entries, two guards or two facts in which one names one number at
/// 2^63, the first of the two and then the second: an entry's generation, revision and time, a
/// guard's time and a fact's due time, so that a bound that reads one of a list alone is seen.
fn in_two(named: &impl Fn(&str, Bookmark, u64) -> Step) -> Vec<Step> {
    let ordinary = (at(1, 2), 1);
    let mut steps = Vec::new();
    let pasts = [
        ("generation", (at(PAST, 3), 1)),
        ("revision", (at(2, PAST), 1)),
        ("time", (at(1, 3), PAST)),
    ];
    for (place, first) in [("first", true), ("second", false)] {
        for (number, past) in pasts {
            let ((one, one_time), (other, other_time)) = if first {
                (past, ordinary)
            } else {
                (ordinary, past)
            };
            let (name, then) = (
                format!("{place} {number}"),
                format!("{place} {number} then"),
            );
            let mut both = named(&name, one, one_time);
            both.entries.push(entry(
                other,
                other_time,
                &author("p"),
                &then,
                then.as_bytes(),
            ));
            steps.push(both);
        }
        let guarded = |at| Guard {
            signal: Signal::Heartbeat,
            about: id("t"),
            at: Time(at),
        };
        let mut guards = named(&format!("{place} guard"), ordinary.0, ordinary.1);
        guards.signals = if first {
            vec![guarded(PAST), guarded(5)]
        } else {
            vec![guarded(5), guarded(PAST)]
        };
        let mut dues = named(&format!("{place} due"), ordinary.0, ordinary.1);
        let (at_past, at_five) = (format!("{place} due past"), format!("{place} due at 5"));
        let past_fact = fact(&at_past, b"past", due(PAST));
        let five_fact = fact(&at_five, b"five", due(5));
        dues.facts = if first {
            vec![past_fact, five_fact]
        } else {
            vec![five_fact, past_fact]
        };
        steps.extend([guards, dues]);
    }
    steps
}

/// Returns the numbered points of the type `slot` of the role `lock` in space `a` from `from` up
/// to and not including `to`.
fn slots(from: u64, to: u64) -> Region {
    Region::Interval {
        space: space("a"),
        role: Name("lock".to_owned()),
        within: Name("slot".to_owned()),
        from,
        to,
    }
}

/// Returns the keys of a fact due at the time given.
fn due(at: u64) -> Keys {
    Keys {
        due: Some(Time(at)),
        ..Keys::default()
    }
}

/// Holds that a last time the plane could admit at 2^63 is refused as `too_large`, the one kept
/// before reading still, and that one at 2^63 - 1 is kept.
async fn last_able<B: Beside>(store: &B, s: &Space) -> Result<Ran, String> {
    answered("keep_last_able", store.keep_last_able(s, Time(7)).await)?;
    let refused = store.keep_last_able(s, Time(PAST)).await;
    judge::equal(
        "a last time past 2^63, kept",
        &refused,
        &Err(Error::TooLarge),
    )?;
    let last = answered("last_able", store.last_able(s).await)?;
    judge::equal(
        "the last time kept before one past 2^63",
        &last,
        &Some(Time(7)),
    )?;
    answered(
        "keep_last_able",
        store.keep_last_able(s, Time(LARGEST)).await,
    )?;
    let last = answered("last_able", store.last_able(s).await)?;
    judge::equal(
        "the last time kept at 2^63 - 1",
        &last,
        &Some(Time(LARGEST)),
    )?;
    Ok(Ran::Held)
}
