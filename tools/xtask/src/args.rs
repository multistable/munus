// SPDX-License-Identifier: Apache-2.0
//! Reads the command line by the one table of commands, [`COMMANDS`], and
//! lists every command from it.
//!
//! `cargo xtask` alone, or `cargo xtask --help`, is [`Command::List`], whose
//! lines [`list`] returns. Any other first word is looked up in the table,
//! and the words after it are read by that command's reader ([`commands`]).
//!
//! A word that names no command is answered with the commands that begin
//! with its first letter, or with every command when none does.
//!
//! What `cargo xtask explain` answers from the registry of lints is
//! [`explain`]'s, the semantic tier, `cargo xtask semantic`, is
//! [`semantic`], the merge of a pull request, `cargo xtask land`, is
//! [`land`], the read of a head against git's own merge,
//! `cargo xtask remainder`, is [`remainder`], and what answers an agent's
//! session, `cargo xtask hook`, is [`hook`].

pub mod a2a_kit;
pub mod commands;
pub mod explain;
pub mod hook;
pub mod land;
pub mod remainder;
pub mod semantic;

pub use commands::{COMMANDS, Listed};

use crate::changed::Base;
use crate::ci;
use crate::doctor::Tools;
use crate::finding::ToolFailure;
use crate::r#gen::command::Mode;
use crate::render::Format;
use crate::stage::Scope;

/// The word that asks for the list of commands.
pub const HELP: &str = "--help";

/// Names what the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Print every command with its line.
    List,
    /// Judge the change.
    Verify {
        /// Which stages to run.
        scope: Scope,
        /// How to render the findings.
        format: Format,
        /// What the change is measured against.
        base: Base,
        /// Whether every stage runs over the whole workspace, the change
        /// still measured against `base` for the stages that judge it so.
        all: bool,
    },
    /// Write every generated file, or, with `--check`, find each stale one.
    Gen {
        /// Whether to write or to check.
        mode: Mode,
        /// How to render the findings.
        format: Format,
    },
    /// Check the pinned tools: those that `verify` runs, or, with
    /// `--release`, those that the release alone runs, or, with `--land`,
    /// that the programs `land` runs start.
    Doctor {
        /// How to render the findings.
        format: Format,
        /// Which tools to check.
        tools: Tools,
    },
    /// Say what the registry holds of one lint, or list every id.
    Explain {
        /// The id asked for; none lists every id.
        id: Option<String>,
        /// How to render the answer.
        format: Format,
    },
    /// Answer what the workflow asks.
    Ci(ci::Ask),
    /// Judge the semantic tier's rules over their labelled cases, or, with a
    /// base, the change's code by every rule.
    Semantic {
        /// The rules to judge over their cases; none judges every rule.
        rules: Vec<String>,
        /// The change to judge, or none.
        base: Base,
        /// How to render the findings and the notes at a place.
        format: Format,
    },
    /// Merge a pull request, or refuse and name the move.
    Land(land::Asked),
    /// Show how a head differs from git's own merge of the commit that was
    /// read with `main`.
    Remainder(remainder::Asked),
    /// Answer an agent's session at one of its moments.
    Hook(hook::Asked),
    /// Run A2A's conformance kit against the workspace's munus, and hold its result to
    /// `docs/a2a-kit.toml`, or with `--write` write it there.
    A2aKit {
        /// Whether to write the result's file rather than hold the run to it.
        file: a2a_kit::File,
        /// A Linux program of munus built already, such as a release's, to run the kit against
        /// in place of one built from the workspace: `--munus <path>`.
        munus: Option<String>,
    },
}

/// Reads the arguments that follow `cargo xtask`.
///
/// # Errors
///
/// Returns a [`ToolFailure`] of `xtask` that names the word it cannot read.
pub fn parse(args: &[String]) -> Result<Command, ToolFailure> {
    let Some((word, rest)) = args.split_first() else {
        return Ok(Command::List);
    };
    if word == HELP {
        return rest.first().map_or(Ok(Command::List), |other| {
            Err(ToolFailure::new(
                "xtask",
                &format!("`{HELP}` takes no argument `{other}`."),
                &format!(
                    "Run `cargo xtask {HELP}` alone, which lists every command with what it does"
                ),
            ))
        });
    }
    match COMMANDS.iter().find(|listed| listed.word == word) {
        Some(listed) => (listed.read)(listed, rest),
        None => Err(missed(word, COMMANDS)),
    }
}

/// Returns the lines that `cargo xtask` prints: one for each command, in the
/// order of [`COMMANDS`].
#[must_use]
pub fn list() -> Vec<String> {
    COMMANDS.iter().map(Listed::line).collect()
}

/// Returns the refusal of a word that names none of `commands`, which names
/// those that begin with its first letter, or every one when none does.
fn missed(word: &str, commands: &[Listed]) -> ToolFailure {
    let first = word.chars().next();
    let near: Vec<&str> = commands
        .iter()
        .map(|listed| listed.word)
        .filter(|command| first.is_some_and(|letter| command.starts_with(letter)))
        .collect();
    let missed = format!("`{word}` names no command of `cargo xtask`");
    let message = match near.as_slice() {
        [] => format!("{missed}, and none begins with the same letter."),
        [one] => format!("{missed}; `{one}` begins with the same letter."),
        several => {
            let quoted: Vec<String> = several
                .iter()
                .map(|command| format!("`{command}`"))
                .collect();
            format!(
                "{missed}; {} begin with the same letter.",
                joined(&quoted, "and")
            )
        }
    };
    let named = if near.is_empty() {
        commands.iter().map(|listed| listed.word).collect()
    } else {
        near
    };
    let runs: Vec<String> = named
        .iter()
        .map(|command| format!("`cargo xtask {command}`"))
        .collect();
    ToolFailure::new(
        "xtask",
        &message,
        &format!(
            "Run {}; `cargo xtask` lists every command with what it does",
            joined(&runs, "or")
        ),
    )
}

/// Returns `items` as a list in prose, the last joined by `last`: `a`,
/// `a and b`, `a, b and c`.
fn joined(items: &[String], last: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [before @ .., end] => format!("{} {last} {end}", before.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::{COMMANDS, Command, HELP, Listed, missed, parse};
    use crate::changed::Base;
    use crate::doctor::Tools;
    use crate::r#gen::command::Mode;
    use crate::render::Format;
    use crate::stage::Scope;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    /// `verify` alone runs every stage the change affects, and prints text.
    ///
    /// Scenario: the command line `verify`, with no option.
    ///
    /// Expected behavior:
    /// - it is `verify` over every kind of stage, in text, against the default
    ///   base, and not `--all`.
    #[test]
    fn verify_alone_runs_every_stage_in_text() {
        assert_eq!(
            parse(&words("verify")),
            Ok(Command::Verify {
                scope: Scope::All,
                format: Format::Text,
                base: Base::Default,
                all: false,
            })
        );
    }

    /// The options choose the scope, the format, the base and the tools.
    ///
    /// Scenario: four command lines: `verify --fast --format json`;
    /// `verify --tests --base origin/main --format github`; `doctor`; and
    /// `doctor --release --format json`.
    ///
    /// Expected behavior:
    /// - the first is `verify` of the lints alone, as JSON, against the default
    ///   base;
    /// - the second is `verify` of the tests alone, for GitHub, against
    ///   `origin/main`;
    /// - `doctor` checks the tools of `verify`, in text;
    /// - `doctor --release` checks the tools of the release, as JSON.
    #[test]
    fn the_flags_choose_the_scope_and_the_format() {
        assert_eq!(
            parse(&words("verify --fast --format json")),
            Ok(Command::Verify {
                scope: Scope::Lints,
                format: Format::Json,
                base: Base::Default,
                all: false,
            })
        );
        assert_eq!(
            parse(&words("verify --tests --base origin/main --format github")),
            Ok(Command::Verify {
                scope: Scope::Tests,
                format: Format::Github,
                base: Base::Given("origin/main".to_owned()),
                all: false,
            })
        );
        assert_eq!(
            parse(&words("doctor")),
            Ok(Command::Doctor {
                format: Format::Text,
                tools: Tools::Verify,
            })
        );
        assert_eq!(
            parse(&words("doctor --release --format json")),
            Ok(Command::Doctor {
                format: Format::Json,
                tools: Tools::Release,
            })
        );
    }

    /// `gen` writes the generated files, and `gen --check` writes none.
    ///
    /// Scenario: two command lines: `gen`, and `gen --check --format json`.
    ///
    /// Expected behavior:
    /// - `gen` writes, in text;
    /// - `gen --check` checks, as JSON.
    #[test]
    fn gen_writes_and_gen_check_writes_nothing() {
        assert_eq!(
            parse(&words("gen")),
            Ok(Command::Gen {
                mode: Mode::Write,
                format: Format::Text
            })
        );
        assert_eq!(
            parse(&words("gen --check --format json")),
            Ok(Command::Gen {
                mode: Mode::Check,
                format: Format::Json
            })
        );
    }

    /// `--all` runs every stage of `verify`, and keeps the base it is given.
    ///
    /// Scenario: `verify --all --base main`, and `--all` given to `gen` and to
    /// `doctor`.
    ///
    /// Expected behavior:
    /// - the first is `verify` over every kind of stage, in text, against
    ///   `main`, with `--all`;
    /// - `gen --all` is refused;
    /// - `doctor --all` is refused.
    #[test]
    fn all_runs_every_stage_and_keeps_the_base() {
        assert_eq!(
            parse(&words("verify --all --base main")),
            Ok(Command::Verify {
                scope: Scope::All,
                format: Format::Text,
                base: Base::Given("main".to_owned()),
                all: true,
            })
        );
        assert!(parse(&words("gen --all")).is_err());
        assert!(parse(&words("doctor --all")).is_err());
    }

    /// A command line that cannot be read is refused, with the usage.
    ///
    /// Scenario: `verify --fast --tests`; an option given to a command that
    /// does not take it: `--fast` and `--check` to `doctor`, `--check` and
    /// `--release` to `verify`, `--fast`, `--release` and `--base` to `gen`,
    /// and `--base` to `doctor`; `--format` and `--base` with no value, and
    /// `--base` followed by another option; `--base` given an empty commit; a
    /// format that does not exist; and a command that does not exist.
    ///
    /// Expected behavior:
    /// - `verify --fast --tests` is refused with
    ///   `` `--fast` and `--tests` exclude each other. ``, and a fix that opens
    ///   with ``Run `cargo xtask verify``;
    /// - each option given to a command that does not take it is refused;
    /// - `--format` with no value, `--base` with no value and `--base` followed
    ///   by an option are refused;
    /// - `--base` given an empty commit is refused with
    ///   `` `--base` is given no commit. ``;
    /// - the format `yaml` and the command `frob` are refused.
    #[test]
    fn a_line_that_cannot_be_read_is_refused_with_the_usage() {
        let refused = parse(&words("verify --fast --tests")).expect_err("they exclude each other");
        assert_eq!(
            refused.message,
            "`--fast` and `--tests` exclude each other."
        );
        assert!(refused.fix.starts_with("Run `cargo xtask verify"));

        assert!(parse(&words("doctor --fast")).is_err());
        assert!(parse(&words("doctor --check")).is_err());
        assert!(parse(&words("verify --check")).is_err());
        assert!(parse(&words("gen --fast")).is_err());
        assert!(parse(&words("verify --release")).is_err());
        assert!(parse(&words("gen --release")).is_err());
        assert!(parse(&words("gen --base main")).is_err());
        assert!(parse(&words("verify --format")).is_err());
        assert!(parse(&words("verify --base")).is_err());
        assert!(parse(&words("verify --base --fast")).is_err());
        let empty = ["verify", "--all", "--base", ""].map(str::to_owned);
        assert_eq!(
            parse(&empty).map_err(|refused| refused.message),
            Err("`--base` is given no commit.".to_owned())
        );
        assert!(parse(&words("doctor --base main")).is_err());
        assert!(parse(&words("verify --format yaml")).is_err());
        assert!(parse(&words("frob")).is_err());
    }

    /// Returns the word of the command that `command` is, and none for the list.
    fn word(command: &Command) -> Option<&'static str> {
        match command {
            Command::List => None,
            Command::Verify { .. } => Some("verify"),
            Command::Gen { .. } => Some("gen"),
            Command::Doctor { .. } => Some("doctor"),
            Command::Explain { .. } => Some("explain"),
            Command::Ci(_) => Some("ci"),
            Command::Semantic { .. } => Some("semantic"),
            Command::Land(_) => Some("land"),
            Command::Remainder(_) => Some("remainder"),
            Command::Hook(_) => Some("hook"),
            Command::A2aKit { .. } => Some("a2a-kit"),
        }
    }

    /// Each command that the tool reads is a row of the table, and each row a command it reads.
    ///
    /// Scenario: one command line for each kind of command the tool reads, as
    /// the hubs quote them: `verify`, `gen`, `doctor`, `explain`,
    /// `ci shape`, `semantic`, `land 7 --message m.txt`, `remainder` with
    /// two full ids, `hook stop --host claude` and `a2a-kit`; each command read is named by its word through a match that names every
    /// kind, so that a kind added later is named here before the tests build.
    ///
    /// Expected behavior:
    /// - the words of the commands read are the words of `COMMANDS`, one by
    ///   one, in the table's order.
    #[test]
    fn each_command_the_tool_reads_is_a_row_of_the_table() {
        let read: Vec<Option<&str>> = [
            "verify",
            "gen",
            "doctor",
            "explain",
            "ci shape",
            "semantic",
            "land 7 --message m.txt",
            "remainder 1111111111111111111111111111111111111111 2222222222222222222222222222222222222222",
            "hook stop --host claude",
            "a2a-kit",
        ]
        .iter()
        .map(|line| word(&parse(&words(line)).expect("the tool reads it")))
        .collect();

        let listed: Vec<Option<&str>> = COMMANDS.iter().map(|listed| Some(listed.word)).collect();
        assert_eq!(read, listed);
    }

    /// No command, and `--help` alone, ask for the list.
    ///
    /// Scenario: the empty command line; `--help`; and `--help verify`.
    ///
    /// Expected behavior:
    /// - the empty line is the list;
    /// - `--help` is the list;
    /// - `--help verify` is refused with `` `--help` takes no argument `verify`. ``,
    ///   and the fix ``Run `cargo xtask --help` alone, which lists every command with what it does.``.
    #[test]
    fn no_command_and_help_alone_ask_for_the_list() {
        assert_eq!(parse(&[]), Ok(Command::List));
        assert_eq!(parse(&[HELP.to_owned()]), Ok(Command::List));
        let refused = parse(&words("--help verify")).expect_err("`--help` takes nothing");
        assert_eq!(
            (refused.message.as_str(), refused.fix.as_str()),
            (
                "`--help` takes no argument `verify`.",
                "Run `cargo xtask --help` alone, which lists every command with what it does."
            )
        );
    }

    /// A word that names no command is answered with the commands that begin with its letter, or every one.
    ///
    /// Scenario: command lines whose first word names no command: `verfy`, `g`
    /// `d --fast` and `help`, whose first letters begin a command; `fmt`,
    /// `Verify`, `-h` and the empty word, whose first letters begin none.
    /// What varies is the word.
    ///
    /// Expected behavior:
    /// - `verfy` is refused with
    ///   `` `verfy` names no command of `cargo xtask`; `verify` begins with the same letter. ``,
    ///   and the fix ``Run `cargo xtask verify`; `cargo xtask` lists every command with what it does.``;
    /// - the fix for `g` names `gen` alone;
    /// - `d --fast` is refused as a word that names no command, `doctor` the
    ///   one that begins with the same letter, never as an option;
    /// - `fmt` is refused with
    ///   `` `fmt` names no command of `cargo xtask`, and none begins with the same letter. ``,
    ///   and the fix that names every command:
    ///   ``Run `cargo xtask verify`, `cargo xtask gen`, `cargo xtask doctor`, `cargo xtask explain`, `cargo xtask ci`, `cargo xtask semantic`, `cargo xtask land`, `cargo xtask remainder`, `cargo xtask hook` or `cargo xtask a2a-kit`; `cargo xtask` lists every command with what it does.``;
    /// - `Verify`, `-h` and the empty word get the fix of `fmt`;
    /// - `help` begins as `hook` does, and its fix names `hook` and still
    ///   says that `cargo xtask` lists every command.
    #[test]
    fn a_word_that_names_no_command_is_answered_with_those_that_begin_with_its_letter() {
        let refused = |args: &[String]| parse(args).expect_err("it names no command");
        let every = "Run `cargo xtask verify`, `cargo xtask gen`, `cargo xtask doctor`, `cargo xtask explain`, `cargo xtask ci`, `cargo xtask semantic`, `cargo xtask land`, `cargo xtask remainder`, `cargo xtask hook` or `cargo xtask a2a-kit`; `cargo xtask` lists every command with what it does.";

        let verfy = refused(&words("verfy"));
        assert_eq!(
            verfy.message,
            "`verfy` names no command of `cargo xtask`; `verify` begins with the same letter."
        );
        assert_eq!(
            verfy.fix,
            "Run `cargo xtask verify`; `cargo xtask` lists every command with what it does."
        );
        assert_eq!(
            refused(&words("g")).fix,
            "Run `cargo xtask gen`; `cargo xtask` lists every command with what it does."
        );
        assert_eq!(
            refused(&words("d --fast")).message,
            "`d` names no command of `cargo xtask`; `doctor` begins with the same letter."
        );
        let fmt = refused(&words("fmt"));
        assert_eq!(
            fmt.message,
            "`fmt` names no command of `cargo xtask`, and none begins with the same letter."
        );
        assert_eq!(fmt.fix, every);
        for word in ["Verify", "-h", ""] {
            assert_eq!(refused(&[word.to_owned()]).fix, every, "{word}");
        }
        assert_eq!(
            refused(&words("help")).fix,
            "Run `cargo xtask hook`; `cargo xtask` lists every command with what it does."
        );
    }

    /// Two commands that begin with the same letter are both named for a word that begins with it.
    ///
    /// Scenario: a table of three commands, `verify`, `vet` and `gen`, and the
    /// word `ve`, which names none of them and begins as the first two do.
    ///
    /// Expected behavior:
    /// - the refusal says
    ///   `` `ve` names no command of `cargo xtask`; `verify` and `vet` begin with the same letter. ``;
    /// - its fix is ``Run `cargo xtask verify` or `cargo xtask vet`; `cargo xtask` lists every command with what it does.``.
    #[test]
    fn two_commands_that_begin_with_the_same_letter_are_both_named() {
        let named = |word| Listed {
            word,
            ..COMMANDS[0]
        };
        let commands = [named("verify"), named("vet"), named("gen")];

        let refused = missed("ve", &commands);

        assert_eq!(
            refused.message,
            "`ve` names no command of `cargo xtask`; `verify` and `vet` begin with the same letter."
        );
        assert_eq!(
            refused.fix,
            "Run `cargo xtask verify` or `cargo xtask vet`; `cargo xtask` lists every command with what it does."
        );
    }
}
