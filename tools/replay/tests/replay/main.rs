// SPDX-License-Identifier: Apache-2.0
//! The replayer against its own vectors, under `vectors/`, written from the kit's page: on a
//! stand-in driver that holds just enough state to pass them, with a fault planted in its state
//! that no answer shows for three steps; on the kernel's driver, against the tool's own vectors,
//! the kit's first and what the ledger keeps; the kit's vectors of a restore, each reaching its
//! restore step; the kernel's keys of each fact, which answer as the
//! driver answers over the floor; the committed schemas; what a run says; the floor
//! under a run, the file of the vectors that pass; the served profile; and what a seeded walk
//! of the model and the kernel found beyond the kit, recorded from the model; and the walk itself.

// The kernel's own tests name its crate `munus_kernel`; the ledger's laws, which `walk/laws.rs`
// takes from them unchanged, are read here under that name.
extern crate kernel as munus_kernel;

#[cfg(test)]
mod budget;
#[cfg(test)]
mod built;
#[cfg(test)]
mod floor;
#[cfg(test)]
mod form;
#[cfg(test)]
mod kernel;
#[cfg(test)]
mod keys;
#[cfg(test)]
mod profile;
#[cfg(test)]
mod restores;
#[cfg(test)]
mod said;
#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod vectors;
#[cfg(test)]
mod walk;
#[cfg(test)]
mod walked;

/// Each of the tool's own vectors, by its file's name, with its text.
#[cfg(test)]
pub const VECTORS: [(&str, &str); 12] = [
    (
        "a-send-and-its-reads",
        include_str!("vectors/a-send-and-its-reads.jsonl"),
    ),
    (
        "a-refusal-with-its-code-and-rule",
        include_str!("vectors/a-refusal-with-its-code-and-rule.jsonl"),
    ),
    (
        "a-name-bound-in-one-step-and-used-in-a-later-one",
        include_str!("vectors/a-name-bound-in-one-step-and-used-in-a-later-one.jsonl"),
    ),
    (
        "a-read-that-changes-two-steps-after-it-was-stated",
        include_str!("vectors/a-read-that-changes-two-steps-after-it-was-stated.jsonl"),
    ),
    (
        "fails-at-a-step-s-answer",
        include_str!("vectors/fails-at-a-step-s-answer.jsonl"),
    ),
    (
        "fails-at-a-read-after-a-step",
        include_str!("vectors/fails-at-a-read-after-a-step.jsonl"),
    ),
    (
        "breaks-the-form",
        include_str!("vectors/breaks-the-form.jsonl"),
    ),
    (
        "a-name-used-before-it-is-bound",
        include_str!("vectors/a-name-used-before-it-is-bound.jsonl"),
    ),
    (
        "out-of-scope-at-an-input-not-built",
        include_str!("vectors/out-of-scope-at-an-input-not-built.jsonl"),
    ),
    (
        "out-of-scope-at-a-read-not-built",
        include_str!("vectors/out-of-scope-at-a-read-not-built.jsonl"),
    ),
    (
        "a-difference-before-a-read-not-built",
        include_str!("vectors/a-difference-before-a-read-not-built.jsonl"),
    ),
    (
        "a-change-that-no-answer-shows-for-three-steps",
        include_str!("vectors/a-change-that-no-answer-shows-for-three-steps.jsonl"),
    ),
];

/// The text of the tool's own vector named `name`.
#[cfg(test)]
#[must_use]
pub fn vector(name: &str) -> &'static str {
    VECTORS
        .iter()
        .find(|(named, _)| *named == name)
        .map_or("", |(_, text)| *text)
}
