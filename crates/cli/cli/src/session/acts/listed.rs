// SPDX-License-Identifier: Apache-2.0
//! The addresses a `send` is to. One word is the seat the message is to, stated as it was before a
//! list could be. Two or more words, or the lines of the file `--to-file` names, are a list, which
//! the act states first in its `declared` and the plane reads as one selection (§4.7). Before any
//! call the command line refuses what the plane refuses of a list, or does not build: a list of no
//! address, an address that is not `<role>/<key>`, an address given twice, and an option that names
//! what one address is owed, its task, its thread or its wake.

use std::collections::BTreeSet;
use std::path::Path as FilePath;

use serde_json::{Map, Value};
use wire::{Refusal, Text};

use super::super::Stopped;
use super::super::made::SEND;
use crate::World;
use crate::bound::{ARGUMENT, cut};

/// The argument that names a file of addresses, one a line, or `-`, standard input.
pub(super) const TO_FILE: &str = "to_file";

/// The form a send to a list takes: [`SEND`] without the options that name what one address is owed.
const LISTED: &str = "munus send [<to>…] [--to-file <to_file>] --text <text> [--context <context>] [--within <within>] [--deadline <deadline>] [--plan [--expires-in <expires_in>]] [--turn <turn>] [--parent <parent>] [--as <as>]";

/// The options of a send that name what one address is owed, which no send to a list says: the task
/// it is about, and what rests on it; the thread it is in; and a wake at its seat (§4.7; §8.4, rule 7).
const ONE_ADDRESS: [&str; 5] = ["about", "reply_by", "joins", "thread", "wake"];

/// What a send states it is to, which its next action follows: one address, or a list (§4.7).
#[derive(Clone, Copy)]
pub(in crate::session) enum Stated {
    /// One address, its word.
    One,
    /// A list of addresses, as words or a file's lines: answered with the root of their copies, and
    /// a list of one with its one task.
    List,
}

impl Stated {
    /// Returns what `sent`, a send's arguments as [`addressed`] returns them, states it is to.
    pub(super) fn of(sent: &Map<String, Value>) -> Self {
        if sent.get("to").is_some_and(Value::is_array) {
            Self::List
        } else {
            Self::One
        }
    }
}

/// Returns `args`, a `send`'s arguments, with the addresses it is to as its act states them, under
/// `to`: one word as its text; two or more, or the lines of the file `--to-file` names, each but a
/// blank one, as a list in their order, `--to-file` left out.
///
/// # Errors
///
/// [`Stopped::Refused`] with `invalid_usage` where the line gives no address, gives words and a file
/// both, or names what one address is owed beside a list; with `invalid_value` where the file is
/// not one this user can read, or an address, the one or one of a list, is not `<role>/<key>`;
/// with `empty_selection` where the file holds no address; and with `selection_repeats` where a
/// list names an address twice.
pub(super) fn addressed(
    world: &World,
    args: &Map<String, Value>,
) -> Result<Map<String, Value>, Stopped> {
    let file = args.get(TO_FILE).and_then(Value::as_str);
    let words = args.get("to");
    if words.is_some() == file.is_some() {
        return Err(usage(SEND));
    }
    let listed = file.is_some() || words.is_some_and(Value::is_array);
    let owed = |name: &&str| {
        (args.get(*name)).is_some_and(|value| !matches!(value, Value::Null | Value::Bool(false)))
    };
    if let Some(option) = ONE_ADDRESS
        .iter()
        .find(|name| owed(name))
        .filter(|_| listed)
    {
        return Err(beside(option));
    }
    let Some(file) = file else {
        if let Some(words) = words.and_then(Value::as_array) {
            let words: Vec<&str> = words.iter().filter_map(Value::as_str).collect();
            checked(&words, "<to>")?;
        } else if let Some(word) = words.and_then(Value::as_str) {
            checked(&[word], "<to>")?;
        }
        return Ok(args.clone());
    };
    let text = read(world, file)?;
    let lines: Vec<&str> = (text.lines().map(str::trim))
        .filter(|line| !line.is_empty())
        .collect();
    checked(&lines, "--to-file")?;
    let mut sent = args.clone();
    sent.remove(TO_FILE);
    sent.insert("to".to_owned(), Value::from(lines));
    Ok(sent)
}

/// Returns the refusal of a line not in the form `usage`.
fn usage(usage: &str) -> Stopped {
    Text::new(usage).map_or_else(Stopped::from, |usage| {
        Stopped::Refused(Box::new(Refusal::invalid_usage(&usage)))
    })
}

/// Returns the refusal of a list given with `option`, an argument's name, which names what one
/// address is owed: the form a list takes, and the option as the line spells it.
fn beside(option: &str) -> Stopped {
    let made = || -> Result<Refusal, wire::Error> {
        let spelled = format!("--{}", option.replace('_', "-"));
        Ok(Refusal::invalid_usage_with(
            &Text::new(LISTED)?,
            &Text::new(&spelled)?,
        ))
    };
    made().map_or_else(Stopped::from, |refusal| Stopped::Refused(Box::new(refusal)))
}

/// Returns the refusal of `value`, given to `option`, which is not what `expected` says.
fn invalid(option: &str, value: &str, expected: &str) -> Stopped {
    let made = || -> Result<Refusal, wire::Error> {
        Ok(Refusal::invalid_value(
            &Text::new(option)?,
            &Text::new(&cut(value))?,
            &Text::new(expected)?,
        ))
    };
    made().map_or_else(Stopped::from, |refusal| Stopped::Refused(Box::new(refusal)))
}

/// Checks the addresses of a list, given to `option`: at least one; each `<role>/<key>`, neither
/// empty, of at most [`ARGUMENT`] characters, the key holding a `/` where it is one under a prefix;
/// none twice.
///
/// # Errors
///
/// [`Stopped::Refused`] with `empty_selection` where there is none, with `invalid_value` for the
/// first address that is not one, and else with `selection_repeats` where one is given twice,
/// naming the first given twice: the one whose second mention comes first.
fn checked(addresses: &[&str], option: &str) -> Result<(), Stopped> {
    if addresses.is_empty() {
        return Err(Stopped::Refused(Box::new(Refusal::empty_selection())));
    }
    for text in addresses {
        address(option, text)?;
    }
    let mut seen = BTreeSet::new();
    match addresses.iter().find(|address| !seen.insert(**address)) {
        None => Ok(()),
        Some(twice) => {
            let twice = Text::new(twice)?;
            Err(Stopped::Refused(Box::new(Refusal::selection_repeats(
                &twice,
            ))))
        }
    }
}

/// Checks `text`, an address given to `option`: `<role>/<key>`, split at its first `/`, neither
/// empty, of at most [`ARGUMENT`] characters, the key holding a `/` where it is one under a prefix,
/// the machine's own rule for a seat; the one home of that rule on the command line.
///
/// # Errors
///
/// [`Stopped::Refused`] with `invalid_value`, naming `option`, where it is not one.
pub(crate) fn address(option: &str, text: &str) -> Result<(), Stopped> {
    let written =
        (text.split_once('/')).is_some_and(|(role, key)| !role.is_empty() && !key.is_empty());
    if written && text.chars().count() <= ARGUMENT {
        return Ok(());
    }
    let expected = format!("an address `<role>/<key>` of at most {ARGUMENT} characters");
    Err(invalid(option, text, &expected))
}

/// Returns the text of the file `named`, resolved from the working directory, or of standard input
/// where it is `-`.
///
/// # Errors
///
/// [`Stopped::Refused`] with `invalid_value` where it is not one this user can read, of no more than
/// a call's body, that holds text.
fn read(world: &World, named: &str) -> Result<String, Stopped> {
    let text = if named == "-" {
        world.input(wire::BODY_BOUND)
    } else {
        let path = world.resolved(FilePath::new(named));
        let short = std::fs::metadata(&path).is_ok_and(|about| {
            about.is_file()
                && usize::try_from(about.len()).is_ok_and(|long| long <= wire::BODY_BOUND)
        });
        (short.then(|| std::fs::read_to_string(&path).ok())).flatten()
    };
    text.ok_or_else(|| {
        let expected = format!(
            "a file that this user can read, of at most {} bytes, that holds one address a line; `-` reads standard input",
            wire::BODY_BOUND
        );
        invalid("--to-file", named, &expected)
    })
}
