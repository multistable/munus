// SPDX-License-Identifier: Apache-2.0
//! The census's check of next actions run as printed in the shell of the line that offered them,
//! where that shell's key keeps no session: a next action that leans on the census's own
//! `MUNUS_KEY`, as a bare `munus session` after a start at another key does, loses its session
//! there. The lines it was made for, `register`'s and those that name `--owner`, cannot leave it
//! quietly: one of them it does not reach is a finding of its own.

use munus_cli::Tree;
use wire::{Open, Outcome, Output, Reason};

use super::checks::{found, reason_of};
use super::{Finding, Given, Run, run, words_of};
use crate::sessions::Place;

/// The check's name.
const CHECK: &str = "next actions under another key";

/// The key that a fresh shell's `MUNUS_KEY` names, at which its place keeps no session.
const ELSEWHERE: &str = "walk";

/// The reasons the line's reader refuses a line for, before it reads anything else, so that a
/// line refused for one answers alike in every shell.
pub(super) const MISREAD: [Reason; 5] = [
    Reason::UnknownCommand,
    Reason::UnknownOption,
    Reason::MissingOption,
    Reason::InvalidValue,
    Reason::InvalidUsage,
];

/// Next actions under another key: each line that a leaf states, its examples and the lines it
/// states will refuse but for those its reader refuses ([`MISREAD`]), is run through the outermost
/// writer in a place of its own whose `MUNUS_KEY` names a key that keeps no session; where the
/// line is not itself refused for having no session there, no next action it offers, run back as
/// printed in that place, is refused for having no session or no usable key. A line of `register`,
/// or one that names `--owner`, that is read but not reached so is a finding too. What a next
/// action answers in the census's own world is `next actions`'.
pub(super) fn under_another_key(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let stated = |run: &&Run| {
        matches!(run.given, Given::Example | Given::Refusing(_))
            && !(run.output.as_ref()).is_some_and(misread)
    };
    let mut findings = Vec::new();
    for stated in runs.iter().filter(stated) {
        let line = stated.words.join(" ");
        let Ok((_place, shell)) = shell(tree) else {
            findings.push(found(
                CHECK,
                &stated.leaf,
                format!("`munus {line}` has no place to run in"),
            ));
            continue;
        };
        let said = run(&shell, &stated.leaf, stated.words.clone(), Given::Example).output;
        let unreached = match said.as_ref().map(sessionless) {
            None => Some("printed no output".to_owned()),
            Some(Some(reason)) => Some(format!("is refused `{reason}`")),
            Some(None) => None,
        };
        if let Some(why) = unreached {
            if owed(stated) {
                findings.push(found(
                    CHECK,
                    &stated.leaf,
                    format!("`munus {line}`, run in a shell whose key keeps no session, {why}, so its next actions are never run there"),
                ));
            }
            continue;
        }
        let offered = said.as_ref().map_or(&[][..], Output::next_actions);
        for next in offered {
            let Some(words) = words_of(next.command.as_str()) else {
                continue;
            };
            let again = run(&shell, &stated.leaf, words, Given::Example).output;
            if let Some(reason) = again.as_ref().and_then(sessionless) {
                findings.push(found(
                    CHECK,
                    &stated.leaf,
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
    let place = Place::unflushed("shell")?;
    let world = place.world(&[
        ("MUNUS_KEY", Some(ELSEWHERE)),
        ("MUNUS_TOKEN", Some("census-shell")),
    ]);
    let shell =
        Tree::in_world(tree.commands().to_vec(), world).describing(tree.settings().to_vec());
    Ok((place, shell))
}

/// Returns whether the check owes `run` its next actions: a line of `register`, or one that
/// names `--owner`, the lines whose next actions found a session by the shell's key.
fn owed(run: &Run) -> bool {
    run.leaf == "register"
        || (run.words.iter()).any(|word| word == "--owner" || word.starts_with("--owner="))
}

/// Returns whether `output` was refused by the line's reader ([`MISREAD`]), before it read any
/// setting, session or server: such a line answers alike in every shell.
fn misread(output: &Output) -> bool {
    matches!(output.outcome(), Outcome::Refusal { refusal, .. }
        if MISREAD.iter().any(|reason| refusal.reason() == &Open::Known(*reason)))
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
