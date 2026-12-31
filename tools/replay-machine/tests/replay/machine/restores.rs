// SPDX-License-Identifier: Apache-2.0
//! The kit's vectors of a restore through the machine, every vector under `spec/vectors` that
//! holds a restore step: those [`REACHED`] names reach it and agree with the model there, its own
//! entry's revision compared as a bound past every revision issued (`replay::names`); each other
//! stops before it at what the machine has not built, in the words [`BEFORE`] lists. None is on the
//! machine's floor, `spec/machine-passed.txt`, since none is on the kernel's: each stops at or
//! after its restore at a read of a thing that no party attends, which neither driver has built.

use std::path::Path;

use replay::form;
use replay::replay::{Replayed, vector};

use super::MachineDriver;

/// The vectors that reach their restore step through the machine, in the order of their names.
const REACHED: [&str; 8] = [
    "test_restores__test_a_restore_keeps_no_receipt_and_no_wake_owed_for_a_send_made_after_its_backup",
    "test_restores__test_a_restore_keeps_the_count_of_refusals_made_after_the_backup",
    "test_restores__test_a_seat_whose_role_a_restore_lost_reads_as_nothing",
    "test_restores__test_a_task_whose_served_ending_a_restore_lost_ends_again_in_the_new_generation",
    "test_what_the_text_says_plainly__test_a_restore_returns_what_was_in_hand",
    "test_what_the_text_states__test_a_restore_is_one_entry_then_the_end_of_each_hold_with_no_revision_skipped_between",
    "test_what_the_text_states__test_the_texts_table_of_the_places_that_read_two_ways_is_the_generators.37",
    "test_what_the_text_states__test_the_texts_table_of_the_places_that_read_two_ways_is_the_generators.38",
];

/// What the machine or its driver has not built that stops a vector before its restore step: a read
/// of a seat through a chain in a capacity, a grant, a post, a send with a gate, and a cursor for
/// what came back, as every signal is.
const BEFORE: [&str; 5] = [
    "read seat: the machine reads no chain in a capacity named",
    "act grant",
    "act post",
    "act send: a gate, which the machine does not rule",
    "signal news",
];

/// How many vectors of the kit hold a restore step, as the search finds them: a walk recorded
/// again changes it.
const RESTORING: usize = 24;

/// Returns the vector of the kit at `path`, with the line of its restore step, where it holds one.
/// It is read as a vector only where its text could hold a restore step: where it holds the
/// string `"restore"`, or an escape `\u`, the only way JSON writes that string otherwise; so that
/// the search parses only these, and does not grow by a parse with each vector of the kit.
fn restoring(path: &Path) -> Option<(form::Vector, usize, u64)> {
    let text = std::fs::read_to_string(path).ok()?;
    if !text.contains(r#""restore""#) && !text.contains(r"\u") {
        return None;
    }
    let read = form::read(&text).ok()?;
    let (line, number) = (read.steps.iter())
        .find(|step| step.input.get("do").and_then(|done| done.as_str()) == Some("restore"))
        .map(|step| (step.line, step.number))?;
    Some((read, line, number))
}

/// Each vector of the kit that holds a restore step comes through the machine to what it should:
/// those [`REACHED`] names reach it and agree with the model there, and stop as not built no
/// earlier than a read asked again after it; each other stops as not built before it, at one of
/// [`BEFORE`]. None fails.
///
/// Scenario: every vector under `spec/vectors` that holds a restore step, each replayed whole
/// through the machine's driver.
///
/// Expected behavior:
/// - there are [`RESTORING`] such vectors;
/// - none fails;
/// - the vectors that reach their restore step are those [`REACHED`] names, each stopped at a read
///   asked again after it or later, or passing;
/// - each other stops before its restore step, at one of [`BEFORE`].
#[test]
fn each_vector_of_a_restore_comes_through_the_machine_to_what_it_should() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/vectors");
    let mut paths: Vec<_> = std::fs::read_dir(&folder)
        .unwrap_or_else(|failed| panic!("{}: {failed}", folder.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "jsonl")
        })
        .collect();
    paths.sort();
    let mut reached = Vec::new();
    let mut wrong = Vec::new();
    let mut found = 0;
    for path in paths {
        let Some((read, restore, number)) = restoring(&path) else {
            continue;
        };
        found += 1;
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let came = vector(&mut MachineDriver::named(&name), &read);
        match &came {
            Replayed::Passed { .. } => reached.push(name),
            Replayed::OutOfScope {
                line,
                at,
                not_built,
            } => {
                if *line > restore
                    || (*line == restore && at.starts_with(&format!("step {number} read ")))
                {
                    reached.push(name);
                } else if *line >= restore || !BEFORE.contains(&not_built.as_str()) {
                    wrong.push(format!("{name}: {came:?}"));
                }
            }
            Replayed::Failed { .. } => wrong.push(format!("{name}: {came:?}")),
        }
    }

    assert_ne!(found, 0, "no vector of the kit holds a restore step");
    assert_eq!(found, RESTORING);
    assert_eq!(wrong, Vec::<String>::new());
    assert_eq!(reached, REACHED);
}
