// SPDX-License-Identifier: Apache-2.0
//! The census of the command tree: it reads the whole tree, runs each leaf on
//! the lines its declaration gives, through the program's outermost writer,
//! and finds each leaf that breaks the contract for agents. Each check is a
//! function of `checks`, `refusals` or `shell`, and each is seen to fail, on a
//! leaf or a run made wrong for it, in `planted`. Beside it, `skills` reads each command the
//! program's skills quote with the same reader, and holds each skill to its form.
//!
//! What it runs, for each leaf: each example, within the limit and past it;
//! `<path> --help`; each line the leaf states will refuse; the reader's own
//! refusals, made from the leaf's declaration (`reader_lines`); its first
//! example under a value of `MUNUS_OUTPUT` that is not understood; and, in
//! the check of next actions, each next action that any of these offers; and, in the check of
//! next actions under another key, each line a leaf states and its next actions again, in a
//! place of the line's own whose key keeps no session. It holds what
//! `munus_cli::run` writes and returns in the form of JSON. The process itself, its
//! exit status as the system sees it, its streams and the readable form, are
//! the host's to hold, in the tests of `munus`.

mod checks;
mod refusals;
mod shell;
mod skills;

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use munus_cli::{Clock, Colour, Command, Ran, Settings, Streams, SystemClock, Tree};
use serde_json::Value;
use wire::{Output, Reason};

pub use checks::{CHECKS, Check, valued};

/// A clock at which every limit has passed already.
pub struct Passed;

impl Clock for Passed {
    fn wait(&self, _: &Receiver<Ran>, _: Duration) -> Result<Ran, RecvTimeoutError> {
        Err(RecvTimeoutError::Timeout)
    }
}

/// What gave a line to the census.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Given {
    /// An example of the leaf, run within its limit.
    Example,
    /// An example of the leaf, run at a clock where its limit has passed.
    Past,
    /// The leaf's help, `<path> --help`.
    Help,
    /// A line the leaf states will refuse with this reason.
    Refusing(Reason),
    /// The leaf's first example, under a value of `MUNUS_OUTPUT` that is not understood.
    Setting,
    /// A line that the reader refuses, made from the leaf's declaration: an
    /// option it does not declare, a flag given a value, a word too long,
    /// words too many, a declared option without its value or with a value
    /// of the wrong type, a required option left out.
    Reader,
}

/// One line that the census ran, and what came of it.
pub struct Run {
    /// The leaf whose declaration gave the line.
    pub leaf: String,
    /// The line, after the program's name.
    pub words: Vec<String>,
    /// What gave the line.
    pub given: Given,
    /// The exit status that the outermost writer returned.
    pub status: u8,
    /// What it wrote to standard output.
    pub stdout: String,
    /// What it wrote to standard error.
    pub stderr: String,
    /// The output, as the wire reads it back from standard output.
    pub output: Option<Output>,
}

/// A leaf that breaks the contract: the check that found it, the leaf, and what is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The check's name, one of [`CHECKS`].
    pub check: &'static str,
    /// The leaf's path.
    pub leaf: String,
    /// What is wrong, in a sentence.
    pub what: String,
}

/// The value of `MUNUS_OUTPUT` that the census sets, which no form is.
pub const NOT_A_FORM: &str = "loud";

/// Returns the words of `line` after the program's name, as a POSIX shell
/// splits them: at spaces, outside single quotes, a backslash outside them
/// taking the next character as it is. None when the line does not start with
/// `munus`, or leaves a quote open.
pub fn words_of(line: &str) -> Option<Vec<String>> {
    let mut words: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut quoted = false;
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match (letter, quoted) {
            ('\'', _) => {
                quoted = !quoted;
                word.get_or_insert_with(String::new);
            }
            (' ', false) => words.extend(word.take()),
            ('\\', false) => word.get_or_insert_with(String::new).extend(letters.next()),
            (letter, _) => word.get_or_insert_with(String::new).push(letter),
        }
    }
    words.extend(word);
    let program = words.first().map(String::as_str) == Some("munus");
    (program && !quoted).then(|| words.into_iter().skip(1).collect())
}

/// Returns the line that `words` make, run by the outermost writer as the
/// program runs it, past the limit, or under a setting that is not understood.
pub fn run(tree: &Tree, leaf: &str, words: Vec<String>, given: Given) -> Run {
    let settings = match given {
        Given::Setting => {
            Settings::read(|name| (name == munus_cli::OUTPUT).then(|| NOT_A_FORM.into()))
        }
        Given::Example | Given::Past | Given::Help | Given::Refusing(_) | Given::Reader => {
            Settings::default()
        }
    };
    let clock: &dyn Clock = if given == Given::Past {
        &Passed
    } else {
        &SystemClock
    };
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let mut streams = Streams::new((&mut stdout, Colour::Off), (&mut stderr, Colour::Off));
    let status = munus_cli::run(Ok(tree), &words, &settings, clock, &mut streams);
    let stdout = String::from_utf8_lossy(&stdout).into_owned();
    let output = stdout
        .strip_suffix('\n')
        .and_then(|line| serde_json::from_str(line).ok());
    Run {
        leaf: leaf.to_owned(),
        words,
        given,
        status,
        stdout,
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        output,
    }
}

/// Returns every line the census runs for each leaf of `tree` whose path `chosen` takes, in the
/// tree's order: the lines of those leaves alone, as the whole census runs them.
pub fn runs_of(tree: &Tree, chosen: impl Fn(&str) -> bool) -> Vec<Run> {
    let mut runs = Vec::new();
    for command in tree.commands() {
        let leaf = command.leaf();
        let path = leaf.path.as_str();
        if !chosen(path) {
            continue;
        }
        let examples: Vec<Vec<String>> = leaf
            .examples
            .iter()
            .filter_map(|example| words_of(example.as_str()))
            .collect();
        for words in &examples {
            runs.push(run(tree, path, words.clone(), Given::Example));
            runs.push(run(tree, path, words.clone(), Given::Past));
        }
        if let Some(first) = examples.first() {
            runs.push(run(tree, path, first.clone(), Given::Setting));
        }
        let mut help: Vec<String> = path.split(' ').map(str::to_owned).collect();
        help.push(munus_cli::HELP.to_owned());
        runs.push(run(tree, path, help, Given::Help));
        for (reason, line) in command.refusing_lines() {
            if let Some(words) = words_of(line.as_str()) {
                runs.push(run(tree, path, words, Given::Refusing(*reason)));
            }
        }
        for words in reader_lines(command) {
            runs.push(run(tree, path, words, Given::Reader));
        }
    }
    runs
}

/// Returns the lines that the reader refuses for `command`, each made from
/// its declaration and none from what the leaf states.
pub fn reader_lines(command: &Command) -> Vec<Vec<String>> {
    let leaf = command.leaf();
    let path: Vec<String> = leaf.path.as_str().split(' ').map(str::to_owned).collect();
    let with = |more: &[String]| path.iter().chain(more).cloned().collect::<Vec<String>>();
    let mut lines = vec![
        with(&["--undeclared".to_owned()]),
        with(&[format!("{}=1", munus_cli::HELP)]),
        with(&["x".repeat(munus_cli::bound::ARGUMENT + 1)]),
        with(&vec!["x".to_owned(); munus_cli::bound::WORDS]),
    ];
    let properties = leaf.parameters.get("properties").and_then(Value::as_object);
    for flag in valued(leaf.template.as_str()) {
        lines.push(with(std::slice::from_ref(&flag)));
        let property = flag.trim_start_matches('-').replace('-', "_");
        let typed = properties
            .and_then(|properties| properties.get(&property))
            .and_then(|schema| schema.get("type"));
        if typed == Some(&Value::from("integer")) {
            lines.push(with(&[format!("{flag}=x")]));
        }
    }
    let required = leaf
        .parameters
        .get("required")
        .and_then(Value::as_array)
        .is_some_and(|required| !required.is_empty());
    if required {
        lines.push(path.clone());
    }
    lines
}

/// Returns every finding of every check on `tree`.
pub fn census(tree: &Tree) -> Vec<Finding> {
    census_of(tree, |_| true)
}

/// Returns every finding of every check on the leaves of `tree` whose path `chosen` takes, from
/// their lines alone: what the whole census finds of those leaves, since every check finds a leaf
/// by its own lines and by the tree, so that a census in parts that take each leaf once finds
/// what the whole one does.
pub fn census_of(tree: &Tree, chosen: impl Fn(&str) -> bool) -> Vec<Finding> {
    census_read(tree, chosen).0
}

/// Returns what [`census_of`] finds, and how many refusals of its runs the check `answers` read.
pub fn census_read(tree: &Tree, chosen: impl Fn(&str) -> bool) -> (Vec<Finding>, usize) {
    let runs = runs_of(tree, &chosen);
    let findings = CHECKS
        .iter()
        .flat_map(|(_, check)| check(tree, &runs))
        .filter(|finding| chosen(&finding.leaf))
        .collect();
    (findings, refusals::refusals_read(&runs))
}

/// Finds nothing: what [`checks_of`] gives for a name no check has.
fn none(_: &Tree, _: &[Run]) -> Vec<Finding> {
    Vec::new()
}

/// Returns the check named `name`, or one that finds nothing when no check has that name.
pub fn checks_of(name: &str) -> Check {
    CHECKS
        .iter()
        .find(|(given, _)| *given == name)
        .map_or(none as Check, |(_, check)| *check)
}
