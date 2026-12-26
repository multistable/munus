// SPDX-License-Identifier: Apache-2.0
//! Answers a line: reads it, runs its leaf within the leaf's time limit, and
//! makes the one output.
//!
//! A leaf runs on a thread of its own while the caller's [`Clock`] waits for
//! it, at most the leaf's `timeout_seconds`, or one second where it states
//! none. At the limit the output refuses `timed_out` with the line as it was
//! called as a literal next action, and the leaf is left unfinished, each draft
//! it made and has not let go removed first: the program then prints and exits,
//! which ends it, so a caller of [`answer`] must exit after a `timed_out` too.
//! The clock is a parameter, so that a test reaches the limit without waiting
//! for it.
//!
//! The literal retry, of `timed_out` here and of `internal_error` in the
//! writer, is the one next action that carries the caller's own words, since
//! what it asks is the same command again; each word is quoted where a shell
//! would read it otherwise, and a line with a word past
//! [`ARGUMENT`](crate::bound::ARGUMENT) is given none, nor is a refusal whose
//! line it would carry past [`REFUSAL`](crate::bound::REFUSAL).

use std::num::NonZeroU32;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use serde_json::{Map, Value};
use wire::{NextAction, Outcome, Output, Refusal, Text};

use crate::bound::{REFUSAL, echoed, too_long};
use crate::command::Ran;
use crate::line::{Reading, read};
use crate::shell::{self, help};
use crate::{Command, Error, Form, Settings, Tree};

/// What waits for a leaf's run: as long as its limit, or, in a test, not at all.
///
/// # Examples
///
/// ```
/// use std::sync::mpsc::{Receiver, RecvTimeoutError};
/// use std::time::Duration;
///
/// /// A clock at which every limit has already passed.
/// struct Passed;
///
/// impl munus_cli::Clock for Passed {
///     fn wait(&self, _: &Receiver<munus_cli::Ran>, _: Duration) -> Result<munus_cli::Ran, RecvTimeoutError> {
///         Err(RecvTimeoutError::Timeout)
///     }
/// }
///
/// let tree = munus_cli::tree()?;
/// let answered = munus_cli::answer(&tree, &["describe".to_owned()], &munus_cli::Settings::default(), &Passed)?;
/// assert_eq!(answered.output().exit_class().number(), 7);
/// # Ok::<(), munus_cli::Error>(())
/// ```
pub trait Clock: Sync {
    /// Waits for what `receiver` gives, for at most `limit`.
    ///
    /// # Errors
    ///
    /// [`RecvTimeoutError::Timeout`] when the limit passed first, and
    /// [`RecvTimeoutError::Disconnected`] when the run ended without giving anything.
    fn wait(&self, receiver: &Receiver<Ran>, limit: Duration) -> Result<Ran, RecvTimeoutError>;
}

/// The clock of the system the program runs on: it waits as long as the limit.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let answered = munus_cli::answer(&tree, &["describe".to_owned()], &munus_cli::Settings::default(), &munus_cli::SystemClock)?;
/// assert_eq!(answered.output().exit_class().number(), 0);
/// # Ok::<(), munus_cli::Error>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn wait(&self, receiver: &Receiver<Ran>, limit: Duration) -> Result<Ran, RecvTimeoutError> {
        receiver.recv_timeout(limit)
    }
}

/// A line's answer: the one output, and the form it is given in.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let answered = munus_cli::answer(&tree, &["describe".to_owned(), "--human".to_owned()], &munus_cli::Settings::default(), &munus_cli::SystemClock)?;
/// assert_eq!(answered.form(), munus_cli::Form::Human);
/// # Ok::<(), munus_cli::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    output: Output,
    form: Form,
}

impl Answered {
    /// Returns the answer of `output`, given in `form`.
    pub(crate) const fn new(output: Output, form: Form) -> Self {
        Self { output, form }
    }

    /// Returns the one output.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let answered = munus_cli::answer(&tree, &["clam".to_owned()], &munus_cli::Settings::default(), &munus_cli::SystemClock)?;
    /// assert_eq!(answered.output().exit_class().number(), 2);
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub const fn output(&self) -> &Output {
        &self.output
    }

    /// Returns the form the output is given in.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let answered = munus_cli::answer(&tree, &[], &munus_cli::Settings::default(), &munus_cli::SystemClock)?;
    /// assert_eq!(answered.form(), munus_cli::Form::Json);
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub const fn form(&self) -> Form {
        self.form
    }
}

/// Returns the answer to `words`, the line after the program's name, on
/// `tree`, under `settings`, with each leaf's limit kept by `clock`.
///
/// The flag `--human` wins over `MUNUS_OUTPUT`, and that over the profile's `output`. A line that the parser
/// refuses carries no `args`; any other output carries the arguments the line
/// resolved to, and a refusal echoes them, each text cut. A value of `MUNUS_OUTPUT` that is not understood, or a
/// profile that cannot be read, refuses a
/// line that the parser reads, `--human` or not, as `invalid_setting`, whose
/// fix says the mend and which offers no next action.
///
/// At a leaf's limit the leaf is left running on its thread: the caller must
/// exit after an output refused `timed_out`, as the program does.
///
/// # Errors
///
/// [`Error`] when the program met a fault of its own and has no output to give.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let words = ["describe".to_owned(), "refused".to_owned()];
/// let answered = munus_cli::answer(&tree, &words, &munus_cli::Settings::default(), &munus_cli::SystemClock)?;
/// let line = serde_json::to_value(answered.output())?;
/// assert_eq!(line["result"]["code"]["exit_class"], 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn answer(
    tree: &Tree,
    words: &[String],
    settings: &Settings,
    clock: &dyn Clock,
) -> Result<Answered, Error> {
    let read = read(tree, words)?;
    let asked = read.form();
    let variable = settings.form();
    match read.into_reading() {
        Reading::Refused {
            command,
            refusal,
            next_actions,
        } => {
            let form = asked
                .or_else(|| variable.ok().flatten())
                .unwrap_or(Form::Json);
            let outcome = Outcome::Refusal {
                args: None,
                refusal,
            };
            Ok(Answered {
                output: Output::new(command, outcome, next_actions)?,
                form,
            })
        }
        Reading::Call { command, args } => {
            let path = Text::new(command.leaf().path.as_str())?;
            let (outcome, next_actions, form) = match variable {
                Err(unread) => {
                    let refusal = unread.refusal()?;
                    let outcome = Outcome::Refusal {
                        args: Some(echoed(args)),
                        refusal,
                    };
                    (outcome, Vec::new(), asked.unwrap_or(Form::Json))
                }
                Ok(set) => {
                    let (outcome, next_actions) = within_limit(tree, command, args, words, clock)?;
                    (outcome, next_actions, asked.or(set).unwrap_or(Form::Json))
                }
            };
            Ok(Answered {
                output: Output::new(path, outcome, next_actions)?,
                form,
            })
        }
    }
}

/// Returns the literal retry of `words`, the same command again, or none when a word is past the bound.
fn retry(words: &[String]) -> Result<Vec<NextAction>, Error> {
    if words.iter().any(|word| too_long(word)) {
        return Ok(Vec::new());
    }
    Ok(vec![NextAction::new(
        Text::new(&shell::line(words.iter().map(String::as_str)))?,
        Text::new("Run the same command again")?,
    )])
}

/// Returns `outcome`; a refusal's with its arguments echoed, each text cut.
fn echoing(outcome: Outcome) -> Outcome {
    match outcome {
        Outcome::Result { .. } => outcome,
        Outcome::Refusal { args, refusal } => Outcome::Refusal {
            args: args.map(echoed),
            refusal,
        },
    }
}

/// Returns the refusal `refusal` of the line `words`, under `command`, with its `args` echoed
/// and the line as its literal retry: none where the retry, which carries the words whole,
/// would carry the refusal's line past [`REFUSAL`].
pub(crate) fn retried(
    command: &str,
    args: Option<Map<String, Value>>,
    refusal: Refusal,
    words: &[String],
) -> Ran {
    let outcome = echoing(Outcome::Refusal { args, refusal });
    let next_actions = retry(words)?;
    let line = Output::new(Text::new(command)?, outcome.clone(), next_actions.clone())?.line()?;
    if line.len() > REFUSAL {
        return Ok((outcome, Vec::new()));
    }
    Ok((outcome, next_actions))
}

/// Returns the refusal `refusal` under `command`, the path of a leaf, with its `args` echoed and
/// the leaf's help as its next action, which shows the options its fix names.
pub(crate) fn helped(command: &str, args: Option<Map<String, Value>>, refusal: Refusal) -> Ran {
    Ok(followed(args, refusal, vec![help(command)?]))
}

/// Returns the refusal `refusal`, with its `args` echoed and `next` as what may follow it.
pub(crate) fn followed(
    args: Option<Map<String, Value>>,
    refusal: Refusal,
    next: Vec<NextAction>,
) -> (Outcome, Vec<NextAction>) {
    (echoing(Outcome::Refusal { args, refusal }), next)
}

/// Runs `command` with `args` on a thread of its own, and gives what it ran
/// to, or the refusal `timed_out` once its limit passed.
fn within_limit(
    tree: &Tree,
    command: &Command,
    args: Map<String, Value>,
    words: &[String],
    clock: &dyn Clock,
) -> Ran {
    let (sender, receiver) = mpsc::channel();
    let (on, run, given) = (tree.clone(), command.runner(), args.clone());
    let leaf = thread::Builder::new()
        .spawn(move || {
            // The receiver is gone only once the limit passed, and the
            // program is then printing the refusal: what the leaf ran to is
            // no one's.
            let _ = sender.send(run(&on, given));
        })
        .map_err(|_| Error::Thread)?;
    let limit = (command.leaf().timeout_seconds).unwrap_or(NonZeroU32::MIN);
    let limit = Duration::from_secs(u64::from(limit.get()));
    match clock.wait(&receiver, limit) {
        Ok(ran) => {
            leaf.join().map_err(|_| Error::Ended)?;
            let (outcome, next_actions) = ran?;
            Ok((echoing(outcome), next_actions))
        }
        Err(RecvTimeoutError::Timeout) => {
            tree.world().unfinished();
            retried(
                command.leaf().path.as_str(),
                Some(args),
                Refusal::timed_out(),
                words,
            )
        }
        Err(RecvTimeoutError::Disconnected) => Err(Error::Ended),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::time::Duration;

    use serde_json::{Map, Value, json};
    use wire::{Leaf, Path, Refusal};

    use super::{Clock, answer};
    use crate::command::Ran;
    use crate::{Command, Form, Settings, Tree, tree};

    /// A clock at which every limit has passed already: it gives the limit, and waits for nothing.
    struct Passed;

    impl Clock for Passed {
        fn wait(&self, _: &Receiver<Ran>, _: Duration) -> Result<Ran, RecvTimeoutError> {
            Err(RecvTimeoutError::Timeout)
        }
    }

    /// A clock that waits for the leaf however long it takes.
    struct Patient;

    impl Clock for Patient {
        fn wait(&self, receiver: &Receiver<Ran>, _: Duration) -> Result<Ran, RecvTimeoutError> {
            receiver.recv().map_err(|_| RecvTimeoutError::Disconnected)
        }
    }

    /// Takes no word.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "its signature is `cli::Resolve`'s, which a leaf that refuses words needs"
    )]
    fn nothing(_: &Leaf, _: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
        Ok(Map::new())
    }

    /// Never finishes: the leaf made slow.
    fn slow(_: &Tree, _: Map<String, Value>) -> Ran {
        loop {
            std::thread::park();
        }
    }

    /// Returns the program's tree with the slow leaf at `slow`.
    fn with_slow_leaf() -> Tree {
        let mut commands = tree().unwrap().commands().to_vec();
        let mut leaf = commands[0].leaf().clone();
        leaf.path = Path::new("slow").unwrap();
        commands.push(Command::new(leaf, nothing, slow));
        Tree::new(commands)
    }

    /// Returns the output of `line` on `tree` under `clock` and `settings`, as JSON.
    fn output(tree: &Tree, line: &[&str], settings: &Settings, clock: &dyn Clock) -> (Value, Form) {
        let words: Vec<String> = line.iter().map(|word| (*word).to_owned()).collect();
        let answered = answer(tree, &words, settings, clock).unwrap();
        (
            serde_json::to_value(answered.output()).unwrap(),
            answered.form(),
        )
    }

    /// A slow leaf at its time limit refuses `timed_out`, with the literal retry as its next
    /// action.
    ///
    /// Scenario: the program's tree with one more leaf, `slow`, which never finishes; the
    /// line `slow --human`, with no variable set, under a clock at which every limit has
    /// passed already.
    ///
    /// Expected behavior:
    /// - the output is asserted whole: it is not ok; its command is `slow`, with empty
    ///   `args`; its error is the code `transient`, the reason `timed_out`, who can clear it,
    ///   `caller`, the message
    ///   `The command did not finish within the time that its leaf allows.` and no details;
    ///   its fix is `Run the same command again: the next actions give it, as it was called.`;
    ///   and its one next action is `munus slow --human`, described as
    ///   `Run the same command again`;
    /// - the form is the readable one.
    #[test]
    fn a_slow_leaf_at_its_limit_refuses_timed_out_with_the_literal_retry() {
        let (line, form) = output(
            &with_slow_leaf(),
            &["slow", "--human"],
            &Settings::default(),
            &Passed,
        );
        assert_eq!(
            line,
            json!({
                "ok": false,
                "command": "slow",
                "args": {},
                "error": {
                    "code": "transient",
                    "reason": "timed_out",
                    "answers": "caller",
                    "message": "The command did not finish within the time that its leaf allows.",
                    "details": {}
                },
                "fix": "Run the same command again: the next actions give it, as it was called.",
                "next_actions": [{ "command": "munus slow --human", "description": "Run the same command again" }]
            })
        );
        assert_eq!(form, Form::Human);
    }

    /// A leaf that finishes within its time limit gives what it ran to.
    ///
    /// Scenario: the program's tree and the line `describe grant`, with no variable set,
    /// under a clock that waits for the leaf however long it takes.
    ///
    /// Expected behavior:
    /// - the output's result describes the word `grant`.
    #[test]
    fn a_leaf_within_its_limit_gives_what_it_ran_to() {
        let (line, _) = output(
            &tree().unwrap(),
            &["describe", "grant"],
            &Settings::default(),
            &Patient,
        );
        assert_eq!(line["result"]["word"]["word"], "grant");
    }

    /// Help is the same output as `describe`, for a leaf and for the root.
    ///
    /// Scenario: the program's tree, with no variable set, under a clock that waits for each
    /// leaf however long it takes; three pairs of lines, a leaf's `--help` beside `describe`
    /// of that leaf, the root's `--help` and the empty line each beside `describe`.
    ///
    /// Expected behavior:
    /// - `describe --help` gives the same output, in the same form, as `describe describe`;
    /// - `--help` gives the same output, in the same form, as `describe`;
    /// - the empty line gives the same output, in the same form, as `describe`.
    #[test]
    fn help_is_the_same_value_as_describe_for_a_leaf_and_for_the_root() {
        let tree = tree().unwrap();
        let settings = Settings::default();
        assert_eq!(
            output(&tree, &["describe", "--help"], &settings, &Patient),
            output(&tree, &["describe", "describe"], &settings, &Patient)
        );
        assert_eq!(
            output(&tree, &["--help"], &settings, &Patient),
            output(&tree, &["describe"], &settings, &Patient)
        );
        assert_eq!(
            output(&tree, &[], &settings, &Patient),
            output(&tree, &["describe"], &settings, &Patient)
        );
    }

    /// A value of `MUNUS_OUTPUT` not understood is refused with the line's arguments, and the
    /// flag `--human` wins the form.
    ///
    /// Scenario: the program's tree, under a clock that waits for each leaf; `MUNUS_OUTPUT`
    /// set in turn to `loud` with the line `describe grant --human`, to a value of 300
    /// characters with `describe`, to `human` with `describe`, and to `json` with
    /// `describe --human`.
    ///
    /// Expected behavior:
    /// - under `loud`, the output refuses `invalid_setting`, its details are asserted whole,
    ///   the setting `MUNUS_OUTPUT`, the value in words and the expected `` `json` or `human` ``,
    ///   its `args` are the name `grant`, it offers no next action, and the form is the
    ///   readable one;
    /// - under the long value, the details give its length in words, and none of it;
    /// - under `human`, the form is the readable one;
    /// - under `json`, with `--human` given, the form is the readable one.
    #[test]
    fn a_variable_not_understood_is_refused_with_the_arguments_and_the_flag_wins_the_form() {
        let loud = Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "loud".into()));
        let (line, form) = output(
            &tree().unwrap(),
            &["describe", "grant", "--human"],
            &loud,
            &Patient,
        );
        assert_eq!(line["error"]["reason"], "invalid_setting");
        assert_eq!(
            line["error"]["details"],
            json!({ "setting": "MUNUS_OUTPUT", "value": "a text of 4 characters", "expected": "`json` or `human`" })
        );
        assert_eq!(line["args"], json!({ "name": "grant" }));
        assert_eq!(line["next_actions"], json!([]));
        assert_eq!(form, Form::Human);
        let long = "x".repeat(300);
        let longer = Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| long.clone().into()));
        let (line, _) = output(&tree().unwrap(), &["describe"], &longer, &Patient);
        assert_eq!(
            line["error"]["details"]["value"],
            "a text of 300 characters"
        );
        let human = Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "human".into()));
        assert_eq!(
            output(&tree().unwrap(), &["describe"], &human, &Patient).1,
            Form::Human
        );
        let json = Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "json".into()));
        assert_eq!(
            output(&tree().unwrap(), &["describe", "--human"], &json, &Patient).1,
            Form::Human
        );
    }

    /// A line the parser refuses carries no `args`.
    ///
    /// Scenario: the program's tree and the line `clam`, which names no leaf, with no
    /// variable set, under a clock that waits for each leaf.
    ///
    /// Expected behavior:
    /// - the output holds no `args` key;
    /// - it refuses `unknown_command`;
    /// - the form is JSON.
    #[test]
    fn a_line_the_parser_refuses_carries_no_args() {
        let (line, form) = output(&tree().unwrap(), &["clam"], &Settings::default(), &Patient);
        assert_eq!(line.get("args"), None);
        assert_eq!(line["error"]["reason"], "unknown_command");
        assert_eq!(form, Form::Json);
    }
}
