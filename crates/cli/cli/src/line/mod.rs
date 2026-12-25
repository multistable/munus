// SPDX-License-Identifier: Apache-2.0
//! Reads a line: the path that names a leaf, the flags that every leaf takes,
//! the options that the leaf declares, and the words that it resolves.
//!
//! A word that starts with `-` and is longer than it is a flag, wherever it
//! stands, so a flag written before its command is read as the command's;
//! `--` ends the flags, and every word after it is a positional one. An
//! option takes its value as `--name value` or `--name=value`, once; an option
//! whose argument is a list, once for each of its values. The path is the
//! longest run of the line's first positional words that is a leaf's path. A
//! line with no such words asks for the tree, as `describe` does, or, with
//! `--version`, for the program's version, as `describe version` does; and
//! `<path> --help` is read as `describe <path>`. A line of more than
//! [`WORDS`](crate::bound::WORDS) words, or with a word longer than
//! [`ARGUMENT`](crate::bound::ARGUMENT), or than its leaf's wider bound, a
//! directory's at most, is refused before any search, and a path is sought no
//! longer than the tree's longest. A line
//! that cannot be read is refused with a reason of usage, before its
//! arguments are resolved, with next actions made from the tree alone
//! (`refused`); what the leaf declares is checked by the reader (`options`).

mod options;
mod refused;

use options::{Broken, Takes, check, declared, listed, spelt, typed, widest};
pub(crate) use refused::help;
use refused::{misread, unknown_command, unknown_option};
use serde_json::{Map, Value};
use wire::{Natural, NextAction, Refusal, Text};

use crate::bound::{Passed, cut, passed};
use crate::{Command, Error, Form, Tree, describe, shell};

/// The flag that asks for a leaf's description in place of running it.
pub const HELP: &str = "--help";

/// The flag that asks for the readable form.
pub const HUMAN: &str = "--human";

/// The flag that asks for the program's own version, on a line that names no command.
pub const VERSION: &str = "--version";

/// The word after which every word is a positional one.
const END: &str = "--";

/// What a line was read as: the form it asks for, and the leaf it calls with
/// its arguments, or the refusal of the line.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let read = munus_cli::read(&tree, &["--human".to_owned(), "describe".to_owned(), "grant".to_owned()])?;
/// assert_eq!(read.form(), Some(munus_cli::Form::Human));
/// let (command, args) = read.call().ok_or("the line calls a leaf")?;
/// assert_eq!((command.leaf().path.as_str(), &args["name"]), ("describe", &serde_json::json!("grant")));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct Read<'t> {
    form: Option<Form>,
    reading: Reading<'t>,
}

/// The line as a call, or as a refusal of usage.
#[derive(Debug)]
pub(crate) enum Reading<'t> {
    /// The line calls `command` with `args`.
    Call {
        /// The leaf the line names.
        command: &'t Command,
        /// The arguments its words resolved to.
        args: Map<String, Value>,
    },
    /// The line was refused before its arguments were resolved.
    Refused {
        /// The path as the line called it.
        command: Text,
        /// The refusal, of a reason of usage.
        refusal: Refusal,
        /// What may follow, made from the tree alone.
        next_actions: Vec<NextAction>,
    },
}

impl<'t> Read<'t> {
    /// Returns the form that the line itself asks for: the readable form with `--human`, and none without.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// assert_eq!(munus_cli::read(&tree, &["describe".to_owned()])?.form(), None);
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub const fn form(&self) -> Option<Form> {
        self.form
    }

    /// Returns the leaf that the line calls and the arguments its words resolved to, unless the line was refused.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// assert!(munus_cli::read(&tree, &["clam".to_owned()])?.call().is_none());
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub const fn call(&self) -> Option<(&'t Command, &Map<String, Value>)> {
        match &self.reading {
            Reading::Call { command, args } => Some((command, args)),
            Reading::Refused { .. } => None,
        }
    }

    /// Returns the line, as a call or as its refusal.
    pub(crate) fn into_reading(self) -> Reading<'t> {
        self.reading
    }
}

/// Returns what `words`, the line after the program's name, are read as on `tree`.
///
/// # Errors
///
/// [`Error`] when a text that the refusal needs is one that the wire refuses, which is a fault of the program.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let read = munus_cli::read(&tree, &["--help".to_owned()])?;
/// let (command, args) = read.call().ok_or("the root's help is the tree")?;
/// assert_eq!((command.leaf().path.as_str(), args.len()), ("describe", 0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn read<'t>(tree: &'t Tree, words: &[String]) -> Result<Read<'t>, Error> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let human = words
        .iter()
        .take_while(|word| **word != END)
        .any(|word| *word == HUMAN);
    let reading = reading(tree, &words)?;
    Ok(Read {
        form: human.then_some(Form::Human),
        reading,
    })
}

/// Returns whether `word` is a flag, wherever it stands before `--`.
fn is_flag(word: &str) -> bool {
    word.len() > 1 && word.starts_with('-')
}

/// Returns the flags that `word` names, and the value it carries after `=`.
fn named(word: &str) -> (&str, Option<&str>) {
    word.split_once('=')
        .map_or((word, None), |(name, value)| (name, Some(value)))
}

/// Returns a text of the caller's as a refusal shows it: cut, and an empty one as the shell writes it.
fn shown(text: &str) -> String {
    if text.is_empty() {
        shell::quoted(text)
    } else {
        cut(text)
    }
}

/// Returns the positional words of `words`, each option of a leaf of `tree`
/// that takes a value read with it, so that a path is found wherever the
/// flags stand.
fn positionals<'w>(tree: &Tree, words: &[&'w str]) -> Vec<&'w str> {
    let valued: Vec<String> = tree
        .commands()
        .iter()
        .flat_map(|command| declared(command.leaf()))
        .filter(|option| option.takes == Takes::Value)
        .map(|option| option.flag)
        .collect();
    let mut found = Vec::new();
    let mut ended = false;
    let mut iter = words.iter().copied();
    while let Some(word) = iter.next() {
        if ended || !is_flag(word) {
            found.push(word);
        } else if word == END {
            ended = true;
        } else if valued.iter().any(|flag| flag == word) {
            iter.next();
        }
    }
    found
}

/// Returns the refusal of a line in the form `usage` that passed the bound `passed`, naming it and
/// its value.
fn past(usage: &Text, passed: Passed) -> Refusal {
    let most = |bound: usize| Natural::from(u64::try_from(bound).unwrap_or(u64::MAX));
    match passed {
        Passed::Words(bound) => Refusal::invalid_usage_past_words(usage, &most(bound)),
        Passed::Characters(bound) => Refusal::invalid_usage_past_characters(usage, &most(bound)),
    }
}

/// Reads `words` on `tree`.
fn reading<'t>(tree: &'t Tree, words: &[&str]) -> Result<Reading<'t>, Error> {
    let positionals = positionals(tree, words);
    let mut flags = words
        .iter()
        .copied()
        .take_while(|word| *word != END)
        .filter(|word| is_flag(word));
    if positionals.is_empty() {
        if let Some(flag) = flags.find(|word| ![HELP, HUMAN, VERSION].contains(word)) {
            return unknown_option(None, flag);
        }
        let mut root = vec![describe::PATH];
        if words.contains(&VERSION) {
            root.push(wire::Description::VERSION);
        }
        root.extend((words.iter().copied()).filter(|word| ![HELP, VERSION].contains(word)));
        return reading(tree, &root);
    }
    let Some((command, taken)) = leaf_at(tree, &positionals) else {
        return unknown_command(tree, &positionals, words);
    };
    let leaf = command.leaf();
    if let Some(passed) = passed(words, widest(leaf)) {
        return misread(command, past(&leaf.template, passed));
    }
    let (rest, options, help) = match split(command, words, taken)? {
        Ok(split) => split,
        Err(refused) => return Ok(refused),
    };
    if help {
        let mut asked = vec![describe::PATH];
        asked.extend(leaf.path.as_str().split(' '));
        return reading(tree, &asked);
    }
    let mut args = match (command.resolver())(leaf, &rest) {
        Ok(args) => args,
        Err(refusal) => return misread(command, *refusal),
    };
    args.extend(options);
    match check(leaf, &args) {
        None => Ok(Reading::Call { command, args }),
        Some(Broken::Value(property, expected)) => {
            let given = args.get(&property).map_or_else(String::new, |value| {
                value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned)
            });
            let refusal = Refusal::invalid_value(
                &Text::new(&spelt(leaf, &property))?,
                &Text::new(&shown(&given))?,
                &Text::new(&expected)?,
            );
            misread(command, refusal)
        }
        Some(Broken::Missing(property)) => misread(
            command,
            Refusal::missing_option(&Text::new(&spelt(leaf, &property))?),
        ),
    }
}

/// The words of a line after its path: its positional words, its options' arguments, and whether it asks for help.
type Split<'w> = (Vec<&'w str>, Map<String, Value>, bool);

/// Returns the words of `words` after the `taken` words of `command`'s path,
/// with the options that the leaf declares read into their arguments, a list's
/// values in the line's order, or the refusal of a flag it does not take, of an
/// option but a list's given twice, of one given without its value, of a flag
/// given a value, or of a value not of its type.
fn split<'t, 'w>(
    command: &'t Command,
    words: &[&'w str],
    taken: usize,
) -> Result<Result<Split<'w>, Reading<'t>>, Error> {
    let leaf = command.leaf();
    let options = declared(leaf);
    let (mut rest, mut args, mut help) = (Vec::new(), Map::new(), false);
    let (mut skipped, mut ended) = (0, false);
    let mut iter = words.iter().copied();
    while let Some(word) = iter.next() {
        if ended || !is_flag(word) {
            if skipped < taken {
                skipped += 1;
            } else {
                rest.push(word);
            }
            continue;
        }
        if word == END {
            ended = true;
            continue;
        }
        let (name, inline) = named(word);
        let usage = || misread(command, Refusal::invalid_usage(&leaf.template));
        if name == HELP || name == HUMAN {
            if inline.is_some() {
                return usage().map(Err);
            }
            help |= name == HELP;
            continue;
        }
        let Some(option) = options.iter().find(|option| option.flag == name) else {
            return unknown_option(Some(command), word).map(Err);
        };
        let listed = listed(leaf, &option.property);
        if args.contains_key(&option.property) && !listed {
            return usage().map(Err);
        }
        let value = match (option.takes, inline) {
            (Takes::Nothing, None) => Value::Bool(true),
            (Takes::Nothing, Some(_)) => return usage().map(Err),
            (Takes::Value, given) => {
                let Some(given) = given.or_else(|| iter.next().filter(|next| !is_flag(next)))
                else {
                    return usage().map(Err);
                };
                match typed(leaf, &option.property, given) {
                    Ok(value) => value,
                    Err(expected) => {
                        let refusal = Refusal::invalid_value(
                            &Text::new(&option.flag)?,
                            &Text::new(&shown(given))?,
                            &Text::new(&expected)?,
                        );
                        return misread(command, refusal).map(Err);
                    }
                }
            }
        };
        match args.get_mut(&option.property) {
            Some(Value::Array(values)) => values.push(value),
            Some(_) | None if listed => {
                args.insert(option.property.clone(), Value::Array(vec![value]));
            }
            Some(_) | None => {
                args.insert(option.property.clone(), value);
            }
        }
    }
    Ok(Ok((rest, args, help)))
}

/// Returns the leaf whose path is the longest run of `positionals` from the
/// first, with how many words it took; no run is longer than the tree's
/// longest path, so the search is bounded by the tree and not by the line.
fn leaf_at<'t>(tree: &'t Tree, positionals: &[&str]) -> Option<(&'t Command, usize)> {
    (1..=positionals.len().min(tree.longest()))
        .rev()
        .find_map(|count| {
            let path: Vec<&str> = positionals.iter().take(count).copied().collect();
            tree.command(&path.join(" "))
                .map(|command| (command, count))
        })
}

#[cfg(test)]
mod tests;
