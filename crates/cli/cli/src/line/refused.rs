// SPDX-License-Identifier: Apache-2.0
//! The refusals of a line that the reader cannot read, each with next
//! actions made from the tree alone: never a word of the line itself.
//!
//! A path or an option near the wrong one is offered by its help, or, for
//! `--human`, by the leaf's first example in the readable form; where none is
//! near (`crate::nearest`), the next action lists what exists: `munus
//! describe` for a path, `munus <path> --help` for an option. A word past
//! [`ARGUMENT`](crate::bound::ARGUMENT) is not searched for at all.

use wire::{NextAction, Refusal, Text};

use super::options::declared;
use super::{HELP, HUMAN, Reading, VERSION};
use crate::bound::{cut, past, too_long};
use crate::{Command, Error, Tree, describe, nearest, shell};

/// Returns the refusal of the line that called `command`.
pub(super) fn refused<'t>(
    command: &str,
    refusal: Refusal,
    next_actions: Vec<NextAction>,
) -> Result<Reading<'t>, Error> {
    Ok(Reading::Refused {
        command: Text::new(command)?,
        refusal,
        next_actions,
    })
}

/// Returns the next action that shows the form and the options of the leaf at `path`.
pub(crate) fn help(path: &str) -> Result<NextAction, Error> {
    Ok(NextAction::new(
        Text::new(&shell::line(path.split(' ').chain([HELP])))?,
        Text::new(&format!(
            "Show the form and the options that `{path}` takes"
        ))?,
    ))
}

/// Returns the next action that lists every command of the tree.
fn listing() -> Result<NextAction, Error> {
    Ok(NextAction::new(
        Text::new(&shell::line([describe::PATH]))?,
        Text::new("List every command of the tree")?,
    ))
}

/// Returns the refusal of a line whose words name no leaf: the words that
/// begin some path, and the next, are the command it called, cut to
/// [`ECHO`](crate::bound::ECHO) characters. When `words`, the whole line,
/// pass the bounds, no near path is searched for; no search reads further than the tree's longest
/// path.
pub(super) fn unknown_command<'t>(
    tree: &'t Tree,
    positionals: &[&str],
    words: &[&str],
) -> Result<Reading<'t>, Error> {
    let paths: Vec<&str> = tree
        .commands()
        .iter()
        .map(|command| command.leaf().path.as_str())
        .collect();
    let begins = (0..positionals.len().min(tree.longest()))
        .rev()
        .find(|count| {
            let prefix: Vec<&str> = positionals.iter().take(*count).copied().collect();
            let prefix = format!("{} ", prefix.join(" "));
            *count == 0 || paths.iter().any(|path| path.starts_with(&prefix))
        })
        .unwrap_or(0);
    let called: Vec<&str> = positionals.iter().take(begins + 1).copied().collect();
    let searched = !past(words);
    let called = called.join(" ");
    let mut next_actions = Vec::new();
    if searched {
        for path in nearest::nearest(&called, paths) {
            next_actions.push(help(path)?);
        }
    }
    if next_actions.is_empty() {
        next_actions.push(listing()?);
    }
    let shown = if called.is_empty() {
        shell::quoted(&called)
    } else {
        cut(&called)
    };
    let shown = Text::new(&shown)?;
    refused(
        shown.as_str(),
        Refusal::unknown_command(&shown),
        next_actions,
    )
}

/// Returns the refusal of `flag`, which the leaf `command` does not take, or
/// which the root does not take when `command` is none.
pub(super) fn unknown_option<'t>(
    command: Option<&Command>,
    flag: &str,
) -> Result<Reading<'t>, Error> {
    let options = command.map_or_else(Vec::new, |command| declared(command.leaf()));
    let mut candidates = vec![HELP, HUMAN];
    if command.is_none() {
        candidates.push(VERSION);
    }
    candidates.extend(options.iter().map(|option| option.flag.as_str()));
    let near = if too_long(flag) {
        Vec::new()
    } else {
        nearest::nearest(flag, candidates)
    };
    let mut next_actions: Vec<NextAction> = Vec::new();
    for found in near {
        let action = match (command, found == HUMAN) {
            (None, _) => NextAction::new(
                Text::new(&shell::line([found]))?,
                Text::new(&format!(
                    "Run the root with `{found}`, an option near the one given"
                ))?,
            ),
            (Some(command), true) => {
                let leaf = command.leaf();
                let example = leaf.examples.first().map_or_else(
                    || shell::line(leaf.path.as_str().split(' ')),
                    ToString::to_string,
                );
                NextAction::new(
                    Text::new(&format!("{example} {HUMAN}"))?,
                    Text::new(&format!(
                        "Run an example of `{}` in the readable form, which `{HUMAN}` asks for",
                        leaf.path
                    ))?,
                )
            }
            (Some(command), false) => help(command.leaf().path.as_str())?,
        };
        if !next_actions.contains(&action) {
            next_actions.push(action);
        }
    }
    let path = command.map_or(describe::PATH, |command| command.leaf().path.as_str());
    if next_actions.is_empty() {
        next_actions.push(help(path)?);
    }
    refused(
        path,
        Refusal::unknown_option(&Text::new(&cut(flag))?),
        next_actions,
    )
}

/// Returns the refusal of a line that names the leaf `command` and breaks
/// what it declares, answered with the leaf's help.
pub(super) fn misread<'t>(command: &Command, refusal: Refusal) -> Result<Reading<'t>, Error> {
    let path = command.leaf().path.as_str();
    refused(path, refusal, vec![help(path)?])
}
