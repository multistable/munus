// SPDX-License-Identifier: Apache-2.0
//! The kit's vectors of a restore on the kernel's driver, every vector under `spec/vectors` that
//! holds a restore step: each reaches it and agrees with the model there, though none is on the
//! floor yet, since the driver has not built a read of a seat that no party attends, which they
//! make there or after; but three, which stop before it at an act the kernel has not built.

use std::path::Path;

use replay::form;
use replay::kernel::KernelDriver;
use replay::replay::{Replayed, vector};

/// The vectors of the kit that hold a restore step but stop before it, each at the act it names,
/// which the kernel has not built, with why that act comes first.
const EARLY: [(&str, &str, &str); 3] = [
    (
        "test_grants__test_a_restore_ends_every_grant_made_in_a_hold_and_keeps_the_owners",
        "act grant",
        "its two grants, made in a hold before the backup, are what the restore ends",
    ),
    (
        "test_restores__test_a_restore_keeps_nothing_made_after_its_backup_and_never_remakes_a_grant_id",
        "act grant",
        "its grant, made after the backup, is what the restore must lose",
    ),
    (
        "test_restores__test_an_act_a_restore_lost_made_again_under_its_id_is_a_new_act",
        "act post",
        "the act the restore loses, made after the backup and made again after it, is a post",
    ),
];

/// How many vectors of the kit hold a restore step, as the search finds them: a walk recorded
/// again changes it.
const RESTORING: usize = 23;

/// Returns the name of every vector of the kit that holds a restore step, in the order of their
/// names. A vector is read as one only where its text could hold a restore step: where it holds
/// the string `"restore"`, or an escape `\u`, the only way JSON writes that string otherwise; so
/// that the search reads each of the kit's files, but parses only these, and does not grow by a
/// parse with each vector of the kit.
fn restoring() -> Vec<String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/vectors");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap_or_else(|failed| panic!("{}: {failed}", folder.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "jsonl")
        })
        .filter(|path| {
            let text = std::fs::read_to_string(path).unwrap();
            (text.contains(r#""restore""#) || text.contains(r"\u"))
                && form::read(&text).is_ok_and(|read| restore_of(&read).is_some())
        })
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Returns the line and the number of the restore step of `read`, where it holds one.
fn restore_of(read: &form::Vector) -> Option<(usize, u64)> {
    (read.steps.iter())
        .find(|step| step.input.get("do").and_then(|done| done.as_str()) == Some("restore"))
        .map(|step| (step.line, step.number))
}

/// Returns what `name` came to on the kernel's driver, and the line and the number of its
/// restore step.
fn replayed(name: &str) -> (Replayed, usize, u64) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/vectors")
        .join(format!("{name}.jsonl"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|failed| panic!("{}: {failed}", path.display()));
    let read = form::read(&text).unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
    let restore = restore_of(&read).unwrap_or_else(|| panic!("{name} holds no restore"));
    (vector(&mut KernelDriver, &read), restore.0, restore.1)
}

/// Each vector of the kit that holds a restore step reaches it on the kernel's driver and passes,
/// or stops as not built no earlier than a read asked again after its restore step, whose entries
/// it then compared; but the three of [`EARLY`], each of which stops before it at the act it names.
/// None fails.
///
/// Scenario: every vector under `spec/vectors` that holds a restore step, each replayed whole on
/// the kernel's driver.
///
/// Expected behavior:
/// - there are [`RESTORING`] such vectors, and each of [`EARLY`] is among them;
/// - none fails;
/// - each of [`EARLY`] stops as not built before its restore step, at the act it names;
/// - every other passes, or stops as not built at a step after its restore, or at a read of its
///   restore step, never at the restore's own input or before it.
#[test]
fn each_vector_of_a_restore_reaches_its_restore_and_agrees_with_the_model_there() {
    let names = restoring();
    let mut wrong = Vec::new();
    for name in &names {
        let (came, restore, number) = replayed(name);
        let early = EARLY.iter().find(|(named, _, _)| named == name);
        let as_it_should = match (&came, early) {
            (
                Replayed::OutOfScope {
                    line, not_built, ..
                },
                Some((_, act, _)),
            ) => *line < restore && not_built.starts_with(act),
            (Replayed::Passed { .. }, None) => true,
            (Replayed::OutOfScope { line, at, .. }, None) => {
                *line > restore
                    || (*line == restore && at.starts_with(&format!("step {number} read ")))
            }
            (Replayed::Passed { .. } | Replayed::Failed { .. }, Some(_))
            | (Replayed::Failed { .. }, None) => false,
        };
        if !as_it_should {
            wrong.push(format!("{name}: {came:?}"));
        }
    }

    assert!(
        !names.is_empty(),
        "no vector of the kit holds a restore step"
    );
    assert_eq!(names.len(), RESTORING);
    for (name, _, _) in EARLY {
        assert!(
            names.iter().any(|found| found == name),
            "{name} holds no restore step"
        );
    }
    assert_eq!(wrong, Vec::<String>::new());
}
