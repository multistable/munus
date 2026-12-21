// SPDX-License-Identifier: Apache-2.0
//! The census's check of next actions run as printed in the shell of the line that offered them,
//! where that shell's key keeps no session: a next action that leans on the census's own
//! `MUNUS_KEY`, as a bare `munus session` after a start at another key does, loses its session
//! there.

use munus_cli::{Answered, Settings, SystemClock, Tree};
use wire::{Code, Open, Outcome, Output, Reason};

use super::checks::{found, reason_of};
use super::{Finding, Given, Run, words_of};
use crate::sessions::Place;

/// The check's name.
const CHECK: &str = "next actions under another key";

/// The key that a fresh shell's `MUNUS_KEY` names, at which its place keeps no session.
const ELSEWHERE: &str = "walk";

/// Next actions under another key: each line that a leaf states, its examples and the lines it
/// states will refuse but for usage, which are refused as they are read, is run in a place of its own whose `MUNUS_KEY` names a key that keeps no
/// session; where the line is not itself refused for having no session there, no next action it
/// offers, run back as printed in that place, is refused for having no session or no usable key.
/// What a next action answers in the census's own world, a refusal for usage among it, is
/// `next actions`'.
pub(super) fn under_another_key(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let stated = |run: &&Run| {
        matches!(run.given, Given::Example | Given::Refusing(_))
            && !(run.output.as_ref()).is_some_and(misread)
    };
    let mut findings = Vec::new();
    for run in runs.iter().filter(stated) {
        let line = run.words.join(" ");
        let Ok((_place, shell)) = shell(tree) else {
            findings.push(found(
                CHECK,
                &run.leaf,
                format!("`munus {line}` has no place to run in"),
            ));
            continue;
        };
        let Some(said) = answered(&shell, &run.words) else {
            continue;
        };
        if sessionless(said.output()).is_some() {
            continue;
        }
        for next in said.output().next_actions() {
            let Some(words) = words_of(next.command.as_str()) else {
                continue;
            };
            let Some(again) = answered(&shell, &words) else {
                continue;
            };
            if let Some(reason) = sessionless(again.output()) {
                findings.push(found(
                    CHECK,
                    &run.leaf,
                    format!(
                        "`munus {line}` offers `{}`, which, run as printed in a shell whose key keeps no session, is refused `{reason}`",
                        next.command
                    ),
                ));
            }
        }
    }
    findings
}

/// Returns a fresh place, kept until it is dropped, and the tree of `tree`'s leaves in it, its
/// `MUNUS_KEY` naming [`ELSEWHERE`] and `MUNUS_TOKEN` set, as the census's world sets one.
fn shell(tree: &Tree) -> Result<(Place, Tree), crate::sessions::Failed> {
    let place = Place::new("shell")?;
    let world = place.world(&[
        ("MUNUS_KEY", Some(ELSEWHERE)),
        ("MUNUS_TOKEN", Some("census-shell")),
    ]);
    let shell = Tree::in_world(tree.commands().to_vec(), world);
    Ok((place, shell))
}

/// Returns what `words` answer in `tree`; none where the program faulted, which other checks find.
fn answered(tree: &Tree, words: &[String]) -> Option<Answered> {
    munus_cli::answer(tree, words, &Settings::default(), &SystemClock).ok()
}

/// Returns whether `output` was refused for usage: its line was refused as it was read, before
/// any session was looked for, so it answers alike in every shell.
fn misread(output: &Output) -> bool {
    matches!(output.outcome(), Outcome::Refusal { refusal, .. } if refusal.code() == Code::Usage)
}

/// Returns the reason `output` was refused for where it found no session, or no key one can be
/// kept at.
fn sessionless(output: &Output) -> Option<&'static str> {
    let reason = reason_of(output)?;
    [Reason::NoSession, Reason::KeyUnusable]
        .into_iter()
        .find(|lost| reason == &Open::Known(*lost))
        .map(Reason::name)
}
