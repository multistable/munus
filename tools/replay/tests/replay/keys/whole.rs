// SPDX-License-Identifier: Apache-2.0
//! The comparison held to every question the driver answered: a question of a compared kind that
//! the comparison never sees, or sees twice, fails what it replays, by the count of the questions
//! asked that the driver keeps apart from its transcript. Each fault is made here, between the
//! transcript and the comparison, on the three vectors of `HEARD`.

use kernel::shape::ask::Question;
use replay::kernel::answer::Questioned;

use super::{AGREED, HEARD, Took, as_taken, replayed};

/// Loses each `Holders` question that a read was asked.
fn holders_lost_at_reads(questioned: &mut Questioned, took: Took) {
    if took == Took::Read {
        questioned.retain(|(question, _)| !matches!(question, Question::Holders(_)));
    }
}

/// Loses each `Holders` question that a step was asked.
fn holders_lost_at_steps(questioned: &mut Questioned, took: Took) {
    if took == Took::Step {
        questioned.retain(|(question, _)| !matches!(question, Question::Holders(_)));
    }
}

/// Gives each question twice.
fn twice(questioned: &mut Questioned, _: Took) {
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
    let (agreed, whole) = replayed(&HEARD, as_taken);
    let (at_reads_lost, lost) = replayed(&HEARD, holders_lost_at_reads);
    let (_, at_steps_lost) = replayed(&HEARD, holders_lost_at_steps);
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
    let (_, whole) = replayed(&HEARD, as_taken);
    let (doubled, twice) = replayed(&HEARD, twice);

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
