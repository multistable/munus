// SPDX-License-Identifier: Apache-2.0
//! Every command of `cargo xtask`, in [`COMMANDS`]: the one table that the
//! command line is read by and that `cargo xtask` lists.
//!
//! Each entry holds the command's word, the usage the list shows, the
//! options its reader takes and its one line. A reader refuses a word that
//! opens with `--` and is none of its entry's options before it reads any,
//! and a test holds the options to the usage, so that an option is read only
//! where the list shows it. `ci` holds none: its words are read by
//! [`crate::ci::parse`], whose own commands take their options.

// Taken from the parent, which imports them for `Command`, so that the two
// modules hold one list of them.
use super::{Base, Command, Format, Mode, Scope, ToolFailure, Tools, ci, hook, land, remainder};
use crate::changed::full_id;

/// Holds one command as `cargo xtask` reads it and lists it: its word, what
/// it takes, what it does, and its reader.
#[derive(Clone, Copy, Debug)]
pub struct Listed {
    /// The word that names the command.
    pub word: &'static str,
    /// What the command takes after its word, as the list shows it.
    pub takes: &'static str,
    /// The options that its reader takes, the words alone, in the order
    /// that `takes` shows them.
    pub options: &'static [&'static str],
    /// What the command does, as one full sentence.
    pub does: &'static str,
    /// Reads the words that follow the command's own.
    pub read: fn(&Self, &[String]) -> Result<Command, ToolFailure>,
}

/// Every command of `cargo xtask`, in the order the list prints them: the
/// one table that the command line is read by and listed from.
pub const COMMANDS: &[Listed] = &[
    Listed {
        word: "verify",
        takes: "[--fast | --tests] [--all] [--base REF] [--format text|json|github]",
        options: &["--fast", "--tests", "--all", "--base", "--format"],
        does: "Judges the change, and exits 0 when it is clean, 1 with findings and 2 when a tool failed.",
        read: verify_options,
    },
    Listed {
        word: "gen",
        takes: "[--check] [--format text|json|github]",
        options: &["--check", "--format"],
        does: "Writes every generated file, or with `--check` writes none and names each stale one.",
        read: gen_options,
    },
    Listed {
        word: "doctor",
        takes: "[--release | --land] [--format text|json|github]",
        options: &["--release", "--land", "--format"],
        does: "Checks each pinned tool against the version in use, or with `--release` the tools that the release alone runs, or with `--land` that the programs `land` runs start.",
        read: doctor_options,
    },
    Listed {
        word: "explain",
        takes: "[ID] [--format text|json|github]",
        options: &["--format"],
        does: "Says what a lint holds, why, its fix, what holds it and its case that must fail, or with no id lists every id.",
        read: explain_options,
    },
    Listed {
        word: "ci",
        takes: "COMMAND …",
        options: &[],
        does: "Makes each decision of the workflow `.github/workflows/ci.yml`; `cargo xtask ci` alone names its commands.",
        read: ci_command,
    },
    Listed {
        word: "semantic",
        takes: "[RULE …] [--base REF] [--format text|json|github]",
        options: &["--base", "--format"],
        does: "Judges each rule of the semantic tier over its labelled cases, or with `--base` asks perch every rule of the change's code, with perch's key, which only CI holds.",
        read: semantic_options,
    },
    Listed {
        word: "land",
        takes: "N --message FILE [--check] [--format text|json|github]",
        options: &["--message", "--check", "--format"],
        does: "Merges the pull request N by squash once each check that the text of `tools/xtask/src/args/land.rs` tables has passed, or refuses with the move that clears the refusal; `--check` merges nothing.",
        read: land_options,
    },
    Listed {
        word: "remainder",
        takes: "READ HEAD",
        options: &[],
        does: "Shows all of the commit HEAD that a reader of the commit READ has not read: how HEAD differs from git's own merge, with no setting of the user's or of the system's (the checkout's own `.git/config` and `.git/info/attributes` count), of READ with the `main` that HEAD holds, or one line that says nothing does; then the message of each commit that HEAD holds and neither READ nor `main` holds.",
        read: remainder_ids,
    },
    Listed {
        word: "hook",
        takes: "start|shell|stop --host claude",
        options: &["--host"],
        does: "Answers an agent's session at its start, before a shell command and at a stop, from the event's payload on standard input, and always exits 0.",
        read: hook_words,
    },
    Listed {
        word: "a2a-kit",
        takes: "[--write | --munus <path>]",
        options: &["--write", "--munus"],
        does: "Runs A2A's conformance kit, at its pinned commit and held to its digest, against the workspace's munus, in containers alone, prints each requirement's word on each binding, and fails where a word is `fail` or one `docs/a2a-kit.toml` does not hold, which `--write` writes instead; with `--munus` it runs against that Linux program of munus, a release's, in place of one built from the workspace; with no container runtime it refuses.",
        read: a2a_kit_options,
    },
];

impl Listed {
    /// Returns the command's line in the list: its usage, then what it does.
    #[must_use]
    pub fn line(&self) -> String {
        format!("cargo xtask {} {}  # {}", self.word, self.takes, self.does)
    }

    /// Returns a refusal of the command's words, whose fix is its usage.
    fn refused(&self, message: &str) -> ToolFailure {
        let fix = format!("Run `cargo xtask {} {}`", self.word, self.takes);
        ToolFailure::new("xtask", message, &fix)
    }

    /// Returns the refusal of a word that the command does not take.
    fn takes_no(&self, word: &str) -> ToolFailure {
        self.refused(&format!("`{}` takes no argument `{word}`.", self.word))
    }

    /// Reads the options in `rest`, once any that the command does not hold
    /// is refused, so that a command reads only the options of its entry.
    fn given(&self, rest: &[String]) -> Result<Given, ToolFailure> {
        if let Some(word) = rest
            .iter()
            .find(|word| word.starts_with("--") && !self.options.contains(&word.as_str()))
        {
            return Err(self.takes_no(word));
        }
        let mut given = Given {
            scope: None,
            format: Format::Text,
            base: Base::Default,
            all: false,
            mode: Mode::Write,
            tools: Tools::Verify,
            message: None,
        };
        let mut words = rest.iter();
        while let Some(word) = words.next() {
            match word.as_str() {
                "--fast" | "--tests" => {
                    let asked = if word == "--fast" {
                        Scope::Lints
                    } else {
                        Scope::Tests
                    };
                    if given.scope.is_some_and(|already| already != asked) {
                        return Err(self.refused("`--fast` and `--tests` exclude each other."));
                    }
                    given.scope = Some(asked);
                }
                "--all" => given.all = true,
                "--base" => {
                    given.base = match words.next() {
                        Some(name) if !name.is_empty() && !name.starts_with('-') => {
                            Base::Given(name.clone())
                        }
                        Some(_) | None => return Err(self.refused("`--base` is given no commit.")),
                    };
                }
                "--check" => given.mode = Mode::Check,
                "--release" | "--land" => {
                    let asked = if word == "--release" {
                        Tools::Release
                    } else {
                        Tools::Land
                    };
                    if given.tools != Tools::Verify && given.tools != asked {
                        return Err(self.refused("`--release` and `--land` exclude each other."));
                    }
                    given.tools = asked;
                }
                "--message" => {
                    given.message = match words.next() {
                        Some(file) if !file.is_empty() && !file.starts_with("--") => {
                            Some(file.clone())
                        }
                        Some(_) | None => return Err(self.refused("`--message` is given no file.")),
                    };
                }
                "--format" => {
                    given.format = match words.next().map(String::as_str) {
                        Some("text") => Format::Text,
                        Some("json") => Format::Json,
                        Some("github") => Format::Github,
                        Some(other) => {
                            return Err(
                                self.refused(&format!("`--format {other}` names no format."))
                            );
                        }
                        None => return Err(self.refused("`--format` is given no format.")),
                    };
                }
                other => return Err(self.takes_no(other)),
            }
        }
        Ok(given)
    }
}

/// Holds what a command's options gave, each at its default where none did.
struct Given {
    /// Which stages to run, when `--fast` or `--tests` names them.
    scope: Option<Scope>,
    /// How to render the findings.
    format: Format,
    /// What the change is measured against.
    base: Base,
    /// Whether `--all` was given.
    all: bool,
    /// Whether to write or to check.
    mode: Mode,
    /// Which tools to check.
    tools: Tools,
    /// The file that holds a merge's message, when `--message` names one.
    message: Option<String>,
}

/// Reads the options of `verify`.
fn verify_options(listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    let given = listed.given(rest)?;
    Ok(Command::Verify {
        scope: given.scope.unwrap_or(Scope::All),
        format: given.format,
        base: given.base,
        all: given.all,
    })
}

/// Reads the options of `gen`.
fn gen_options(listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    let given = listed.given(rest)?;
    Ok(Command::Gen {
        mode: given.mode,
        format: given.format,
    })
}

/// Reads the options of `doctor`.
fn doctor_options(listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    let given = listed.given(rest)?;
    Ok(Command::Doctor {
        format: given.format,
        tools: given.tools,
    })
}

/// Reads the id and the options of `explain`: one id at most, before or
/// after its options, the word after `--format` being the format's.
fn explain_options(listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    let (options, ids) = apart(rest);
    let given = listed.given(&options)?;
    if let Some(second) = ids.get(1) {
        return Err(listed.takes_no(second));
    }
    Ok(Command::Explain {
        id: ids.first().map(|id| (*id).clone()),
        format: given.format,
    })
}

/// Reads the rules and the options of `semantic`: the rules' names before or
/// after its options; `--base` takes none, since it judges the change by
/// every rule and its cases by those it touches.
fn semantic_options(listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    let (options, rules) = apart(rest);
    let given = listed.given(&options)?;
    if !rules.is_empty() && given.base != Base::Default {
        return Err(
            listed.refused("`--base` judges the change by every rule, and takes no rule's name.")
        );
    }
    Ok(Command::Semantic {
        rules: rules.into_iter().cloned().collect(),
        base: given.base,
        format: given.format,
    })
}

/// Reads the pull request's number and the options of `land`: one number,
/// digits alone, before or after its options, and the message's file.
fn land_options(listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    let (options, numbers) = apart(rest);
    let given = listed.given(&options)?;
    let number = match numbers.as_slice() {
        [] => return Err(listed.refused("`land` is given no pull request's number.")),
        [one] => one
            .parse::<u64>()
            .ok()
            .filter(|_| one.chars().all(|c| c.is_ascii_digit()))
            .ok_or_else(|| listed.refused(&format!("`{one}` is no pull request's number.")))?,
        [_, second, ..] => return Err(listed.takes_no(second)),
    };
    let Some(message) = given.message else {
        return Err(
            listed.refused("`land` is given no `--message`, the file of the merge's message.")
        );
    };
    Ok(Command::Land(land::Asked {
        number,
        message: message.into(),
        act: match given.mode {
            Mode::Write => land::Act::Merge,
            Mode::Check => land::Act::Check,
        },
        format: given.format,
    }))
}

/// Reads the two full ids of `remainder`: the commit that was read, then
/// the head.
fn remainder_ids(listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    let (options, ids) = apart(rest);
    listed.given(&options)?;
    let [read, head] = ids.as_slice() else {
        return Err(listed.refused(&format!(
            "`remainder` is given {} id(s), and takes two: the commit that was read, then the head.",
            ids.len()
        )));
    };
    if let Some(short) = [read, head].into_iter().find(|id| !full_id(id)) {
        return Err(ToolFailure::new(
            "xtask",
            &format!(
                "`{short}` is no commit's full id: `remainder` takes the forty characters git prints."
            ),
            "Give each commit's own full id, which `git rev-parse <name>^{commit}` prints",
        ));
    }
    Ok(Command::Remainder(remainder::Asked {
        read: (*read).clone(),
        head: (*head).clone(),
    }))
}

/// Splits a command's words into its options, each with the word after
/// `--format`, `--base` or `--message`, and the other words.
fn apart(rest: &[String]) -> (Vec<String>, Vec<&String>) {
    let mut options = Vec::new();
    let mut others = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        if !word.starts_with("--") {
            others.push(word);
            continue;
        }
        options.push(word.clone());
        if word == "--format" || word == "--base" || word == "--message" {
            options.extend(words.next().cloned());
        }
    }
    (options, others)
}

/// Reads the event and the host of `hook`. It refuses nothing: words it
/// cannot read are answered as a hook answers any failure of its own, with
/// a line for the person and exit 0 ([`hook::Asked::read`]).
#[expect(
    clippy::unnecessary_wraps,
    reason = "a reader of the table returns a `Result`, and this one never refuses"
)]
fn hook_words(_listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    Ok(Command::Hook(hook::Asked::read(rest)))
}

/// Reads the words of `a2a-kit`: `--write` alone, or none.
fn a2a_kit_options(listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    let (mut file, mut munus) = (super::a2a_kit::File::Hold, None);
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--write" => file = super::a2a_kit::File::Write,
            "--munus" => {
                let path = words
                    .next()
                    .ok_or_else(|| listed.refused("`--munus` names no program."))?;
                munus = Some(path.clone());
            }
            _ => return Err(listed.takes_no(word)),
        }
    }
    Ok(Command::A2aKit { file, munus })
}

/// Reads the command of `ci` and its words, which [`crate::ci::parse`]
/// reads: their options are those of `ci`'s own commands.
fn ci_command(_listed: &Listed, rest: &[String]) -> Result<Command, ToolFailure> {
    ci::parse(rest).map(Command::Ci)
}

#[cfg(test)]
mod tests {
    use super::COMMANDS;
    use crate::args::parse;
    use crate::finding::sentence;

    /// Returns the words of `takes` that open with `--`, in their order.
    fn shown(takes: &str) -> Vec<&str> {
        takes
            .split(|c: char| c.is_whitespace() || "[]|".contains(c))
            .filter(|word| word.starts_with("--"))
            .collect()
    }

    /// Every command of the table has one line that is one full sentence.
    ///
    /// Scenario: the table `COMMANDS` as the tool holds it, each command with
    /// the line that the list prints beside its usage. What varies is the
    /// command.
    ///
    /// Expected behavior:
    /// - each line is not empty;
    /// - each line is a full sentence: it opens with a capital, ends with a
    ///   full stop, and is the line that `sentence` makes of it;
    /// - no line holds a second sentence.
    #[test]
    fn every_command_of_the_table_has_one_line_that_is_one_full_sentence() {
        for listed in COMMANDS {
            assert!(!listed.does.is_empty(), "`{}` has a line", listed.word);
            assert_eq!(sentence(listed.does), listed.does, "{}", listed.word);
            assert!(!listed.does.contains(". "), "{}", listed.word);
        }
    }

    /// The options a command holds are exactly those its usage shows, and its reader takes each.
    ///
    /// Scenario: each command of `COMMANDS`, with the options it holds and
    /// the usage that the list shows; each option is given alone to the
    /// command's reader. What varies is the command and the option.
    ///
    /// Expected behavior:
    /// - the options each command holds are the words of its usage that open
    ///   with `--`, in their order;
    /// - no option a command holds is refused as an argument it does not
    ///   take.
    #[test]
    fn the_options_a_command_holds_are_those_its_usage_shows_and_its_reader_takes() {
        for listed in COMMANDS {
            assert_eq!(listed.options, shown(listed.takes), "{}", listed.word);
            for option in listed.options {
                let read = (listed.read)(listed, &[(*option).to_owned()]);
                assert_ne!(
                    read.map_err(|refused| refused.message),
                    Err(format!("`{}` takes no argument `{option}`.", listed.word)),
                );
            }
        }
    }

    /// A reader refuses an option that its command does not hold, before it reads any.
    ///
    /// Scenario: `verify --tests --fast --slow`, which pairs two options that
    /// exclude each other and then gives one that `verify` does not hold;
    /// `verify --slow` alone; and `gen --release`, an option that another
    /// command holds.
    ///
    /// Expected behavior:
    /// - the first two are refused with `` `verify` takes no argument `--slow`. ``,
    ///   with the usage of `verify` as their fix:
    ///   ``Run `cargo xtask verify [--fast | --tests] [--all] [--base REF] [--format text|json|github]`.``;
    /// - `gen --release` is refused with `` `gen` takes no argument `--release`. ``,
    ///   with the fix ``Run `cargo xtask gen [--check] [--format text|json|github]`.``.
    #[test]
    fn a_reader_refuses_an_option_its_command_does_not_hold_before_it_reads_any() {
        let usage = "Run `cargo xtask verify [--fast | --tests] [--all] [--base REF] [--format text|json|github]`.";
        let refused = |line: &str| {
            let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
            let refused = parse(&words).expect_err("the option is not the command's");
            (refused.message, refused.fix)
        };

        for line in ["verify --tests --fast --slow", "verify --slow"] {
            assert_eq!(
                refused(line),
                (
                    "`verify` takes no argument `--slow`.".to_owned(),
                    usage.to_owned()
                ),
                "{line}"
            );
        }
        assert_eq!(
            refused("gen --release"),
            (
                "`gen` takes no argument `--release`.".to_owned(),
                "Run `cargo xtask gen [--check] [--format text|json|github]`.".to_owned()
            )
        );
    }
}
