// SPDX-License-Identifier: Apache-2.0
//! The kit's vectors of a restore on the kernel's driver: each reaches its restore step and
//! agrees with the model there, though none is on the floor yet, since the driver has not built
//! a read of a seat that no party attends, which they make there or after.

use std::path::Path;

use replay::form;
use replay::kernel::KernelDriver;
use replay::replay::{Replayed, vector};

/// The vectors of the kit that hold a backup and a restore and reach the restore, by their names:
/// each of the twenty but the three that stop earlier, at a `grant` or a `post`, which the kernel
/// has not built.
const REACHING: [&str; 17] = [
    "test_entries_and_marks_in_text__test_every_form_of_entry_names_a_word_of_the_text_and_the_text_holds_the_table.88",
    "test_holds__test_a_place_that_a_restore_ended_keeps_its_delay",
    "test_holds__test_a_resource_refuses_a_mark_of_a_generation_older_than_one_it_has_seen",
    "test_restores__test_a_restore_keeps_no_receipt_and_no_wake_owed_for_a_send_made_after_its_backup",
    "test_restores__test_a_restore_keeps_the_count_of_refusals_made_after_the_backup",
    "test_restores__test_a_restore_never_makes_a_task_set_or_gated_acts_id_again",
    "test_restores__test_a_task_whose_served_ending_a_restore_lost_ends_again_in_the_new_generation",
    "test_small_rules__test_a_restore_never_makes_a_messages_id_again",
    "test_surface_reaches_every_entry_form__test_every_entry_recorded_through_the_surface_has_its_author_and_due_as_the_text_says.88",
    "test_surface_reaches_every_entry_form__test_every_entry_recorded_through_the_surface_is_a_form_of_the_table.88",
    "test_surface_reaches_every_entry_form__test_every_form_of_the_table_is_recorded_through_the_surface_or_listed_with_why.88",
    "test_switches__test_c4_a_restore_True_",
    "test_what_the_text_says_plainly__test_a_restore_returns_what_was_in_hand",
    "test_what_the_text_states__test_a_restore_is_one_entry_then_the_end_of_each_hold_with_no_revision_skipped_between",
    "test_what_the_text_states__test_a_restore_makes_a_holds_id_again_and_never_a_tasks",
    "test_what_the_text_states__test_the_entry_forms_table_lists_a_seat_that_parties_hold_wherever_the_code_allows_one.88",
    "test_what_the_text_states__test_the_texts_table_of_what_each_act_records_is_the_generators.25",
];

/// Returns what `name` came to on the kernel's driver, and the line and the number of its
/// restore step.
fn replayed(name: &str) -> (Replayed, usize, u64) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/vectors")
        .join(format!("{name}.jsonl"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|failed| panic!("{}: {failed}", path.display()));
    let read = form::read(&text).unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
    let restore = (read.steps.iter())
        .find(|step| step.input.get("do").and_then(|done| done.as_str()) == Some("restore"))
        .map_or_else(
            || panic!("{name} holds no restore"),
            |step| (step.line, step.number),
        );
    (vector(&mut KernelDriver, &read), restore.0, restore.1)
}

/// Each vector of a restore that reaches its restore step on the kernel's driver passes, or stops
/// as not built no earlier than a read asked again after its restore step, whose entries it then
/// compared; none fails.
///
/// Scenario: the seventeen vectors of [`REACHING`], each replayed whole on the kernel's driver.
///
/// Expected behavior:
/// - none fails;
/// - each passes, or stops as not built at a step after its restore, or at a read of its
///   restore step, never at the restore's own input or before it.
#[test]
fn each_vector_of_a_restore_reaches_its_restore_and_agrees_with_the_model_there() {
    let mut early = Vec::new();
    for name in REACHING {
        let (came, restore, number) = replayed(name);
        let reached = match &came {
            Replayed::Passed { .. } => true,
            Replayed::OutOfScope { line, at, .. } => {
                *line > restore
                    || (*line == restore && at.starts_with(&format!("step {number} read ")))
            }
            Replayed::Failed { .. } => false,
        };
        if !reached {
            early.push(format!("{name}: {came:?}"));
        }
    }
    assert_eq!(early, Vec::<String>::new());
}
