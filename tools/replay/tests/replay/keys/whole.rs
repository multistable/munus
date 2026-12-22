// SPDX-License-Identifier: Apache-2.0
//! The comparison held to every question the driver answered: a question of a compared kind that
//! the comparison never sees, or sees twice, or sees at another take, fails what it replays, by
//! the count of the questions asked that the driver keeps apart from its transcript; and so does a
//! space that stops carrying the driver's listener, which loses a question from both. Each fault is
//! made here, between the driver and the comparison, on the three vectors of `HEARD`.

use kernel::shape::ask::Question;
use replay::kernel::Kernel;
use replay::kernel::answer::{Questioned, Transcript};

use super::made::{AS_MADE, Made, Took};
use super::{AGREED, HEARD, by_keys, replayed};

/// Loses each `Holders` question that a read was asked.
fn holders_lost_at_reads(questioned: &mut Questioned, took: Took, _: &mut Questioned) {
    if took == Took::Read {
        questioned.retain(|(question, _)| !matches!(question, Question::Holders(_)));
    }
}

/// Loses each `Holders` question that a step was asked.
fn holders_lost_at_steps(questioned: &mut Questioned, took: Took, _: &mut Questioned) {
    if took == Took::Step {
        questioned.retain(|(question, _)| !matches!(question, Question::Holders(_)));
    }
}

/// The agreeing driver as each part makes it, but that what its transcript gave is changed by
/// `alter` before it is compared.
const fn altered(alter: fn(&mut Questioned, Took, &mut Questioned)) -> Made {
    Made { alter, ..AS_MADE }
}

/// Gives each question twice.
fn twice(questioned: &mut Questioned, _: Took, _: &mut Questioned) {
    let doubled = questioned
        .iter()
        .flat_map(|pair| [pair.clone(), pair.clone()]);
    *questioned = doubled.collect();
}

/// A question that the comparison never sees fails what it replays, and the count names its kind,
/// how many were asked and how many compared.
///
/// Scenario: the three vectors of `HEARD` replayed on the agreeing driver as each part replays
/// them; then again with each `Holders` question lost between the transcript and the comparison
/// at reads; then again with each lost at steps.
///
/// Expected behavior:
/// - as each part replays them, they agree, each question asked compared once;
/// - some `Holders` question is asked at a read, and some at a step;
/// - with those at reads lost, they no longer agree: the count names `Holders` alone, with each
///   question of it asked, and those compared alone the ones asked at steps.
#[test]
fn a_question_the_comparison_never_sees_fails_the_part() {
    let (agreed, whole) = replayed(&HEARD, AS_MADE);
    let (at_reads_lost, lost) = replayed(&HEARD, altered(holders_lost_at_reads));
    let (_, at_steps_lost) = replayed(&HEARD, altered(holders_lost_at_steps));
    let asked = whole["Holders"].asked;
    let at_steps = lost["Holders"].compared;
    let at_reads = at_steps_lost["Holders"].compared;

    assert_eq!(agreed, AGREED);
    assert_eq!(whole["Holders"].compared, asked);
    assert!(
        at_reads > 0 && at_steps > 0,
        "{at_reads} at reads, {at_steps} at steps"
    );
    assert_eq!(at_steps + at_reads, asked);
    assert_eq!(lost["Holders"].asked, asked);
    assert_ne!(at_reads_lost, AGREED);
    assert_eq!(
        at_reads_lost.miscounted.len(),
        1,
        "{:?}",
        at_reads_lost.miscounted
    );
    assert!(
        at_reads_lost.miscounted[0].starts_with(&format!(
            "Holders: {asked} asked, {at_steps} compared, differing in "
        )),
        "{:?}",
        at_reads_lost.miscounted
    );
}

/// A question that the comparison sees twice fails what it replays, and the count names each kind,
/// how many were asked and how many compared.
///
/// Scenario: the three vectors of `HEARD` replayed on the agreeing driver as each part replays
/// them, then again with each question given twice between the transcript and the comparison.
///
/// Expected behavior:
/// - the questions asked of each kind are the same both times, and each kind is asked;
/// - given twice, they no longer agree: the count names each of `Held`, `Holders` and
///   `Overlapping`, with each question of it asked, and twice as many compared.
#[test]
fn a_question_compared_twice_fails_the_part() {
    let (_, whole) = replayed(&HEARD, AS_MADE);
    let (doubled, twice) = replayed(&HEARD, altered(twice));

    assert_ne!(doubled, AGREED);
    assert_eq!(doubled.miscounted.len(), 3, "{:?}", doubled.miscounted);
    for (line, kind) in doubled
        .miscounted
        .iter()
        .zip(["Held", "Holders", "Overlapping"])
    {
        let asked = whole[kind].asked;
        assert!(asked > 0, "{kind}");
        assert_eq!(twice[kind].asked, asked, "{kind}");
        assert_eq!(twice[kind].compared, asked * 2, "{kind}");
        assert!(
            line.starts_with(&format!(
                "{kind}: {asked} asked, {} compared, differing in ",
                asked * 2
            )),
            "{line}"
        );
    }
}

/// Holds each step's `Holders` questions back to the next take, a read's or a step's, and gives
/// each take those held from the last: each is compared once, at the take after its step's.
fn holders_a_take_late(questioned: &mut Questioned, took: Took, held: &mut Questioned) {
    let (holders, rest) = std::mem::take(questioned)
        .into_iter()
        .partition(|(question, _)| matches!(question, Question::Holders(_)));
    let (late, now) = if took == Took::Step {
        (holders, rest)
    } else {
        (Vec::new(), [holders, rest].concat())
    };
    *questioned = [std::mem::take(held), now].concat();
    *held = late;
}

/// A question compared at another take than the one that asked it fails what it replays, though
/// as many of its kind are compared as were asked.
///
/// Scenario: the three vectors of `HEARD` replayed on the agreeing driver with each step's
/// `Holders` questions held back between the transcript and the comparison, and compared at the
/// next take, each vector ending in a read.
///
/// Expected behavior:
/// - as many `Holders` questions are compared as were asked, and some take differs;
/// - they no longer agree: the count names `Holders` alone, and the takes it differed in.
#[test]
fn a_question_compared_at_another_take_fails_the_part() {
    let (late, tallies) = replayed(&HEARD, altered(holders_a_take_late));
    let holders = tallies["Holders"];

    assert_eq!(holders.compared, holders.asked);
    assert!(holders.differed > 0, "{holders:?}");
    assert_eq!(late.miscounted.len(), 1, "{:?}", late.miscounted);
    assert!(
        late.miscounted[0].starts_with(&format!(
            "Holders: {0} asked, {0} compared, differing in {1} of ",
            holders.asked, holders.differed
        )),
        "{:?}",
        late.miscounted
    );
}

/// Listens to each kind compared but `Holders`.
fn deaf_to_holders(question: &Question) -> bool {
    by_keys(question) && !matches!(question, Question::Holders(_))
}

/// The count of the questions asked is the driver's own, not what its transcript keeps: a kind
/// compared that the transcript does not keep fails what it replays, every question of it asked.
///
/// Scenario: the three vectors of `HEARD` replayed on the agreeing driver as each part makes it,
/// then on one whose transcript keeps each kind compared but `Holders`.
///
/// Expected behavior:
/// - `Holders` is asked, and as many of it are counted asked both times;
/// - kept by no transcript, none is compared, and the count names `Holders` alone, each asked.
#[test]
fn a_kind_the_transcript_does_not_keep_fails_the_part() {
    let (_, whole) = replayed(&HEARD, AS_MADE);
    let deaf = Made {
        kinds: deaf_to_holders,
        ..AS_MADE
    };
    let (unkept, tallies) = replayed(&HEARD, deaf);
    let asked = whole["Holders"].asked;

    assert!(asked > 0);
    assert_eq!(tallies["Holders"].asked, asked);
    assert_eq!(tallies["Holders"].compared, 0);
    assert_eq!(unkept.miscounted.len(), 1, "{:?}", unkept.miscounted);
    assert!(
        unkept.miscounted[0].starts_with(&format!(
            "Holders: {asked} asked, 0 compared, differing in "
        )),
        "{:?}",
        unkept.miscounted
    );
}

/// Hands back, from each vector's second step on, a space whose transcript listens to the kinds
/// compared, but is not the driver's own.
fn another_listener_from_the_second_step(space: &mut Kernel, step: usize) {
    if step >= 2 {
        space.transcript = Transcript::listening(by_keys);
    }
}

/// A space that stops carrying the driver's own listener fails what it replays, and says after
/// which step, though another listens in its place.
///
/// Scenario: the three vectors of `HEARD` replayed on the agreeing driver, each space a step hands
/// back from the second on given a transcript of its own that listens to the kinds compared.
///
/// Expected behavior:
/// - they no longer agree: for each vector, in order, the space its second step handed back no
///   longer carries the driver's listener.
#[test]
fn a_space_that_stops_carrying_the_listener_fails_the_part() {
    let another = Made {
        handed: another_listener_from_the_second_step,
        ..AS_MADE
    };
    let (unheard, _) = replayed(&HEARD, another);

    assert_ne!(unheard, AGREED);
    assert_eq!(
        unheard.unheard,
        HEARD.map(|name| format!(
            "{name}: the space its step 2 handed back no longer carries the agreeing driver's listener"
        ))
    );
}
