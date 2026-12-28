// SPDX-License-Identifier: Apache-2.0
//! Perch, as the semantic tier starts it and reads it.
//!
//! The one perch the tier starts is the one installed under
//! `.perch/node_modules/` from the lockfile, at the version
//! `.perch/package.json` pins, run by `node` from its own file, so that no
//! other perch on `PATH` answers. It starts with a home of its own, so that
//! no saved login or `~/.perch/config.toml` of the machine is read, and
//! without [`REMOVED`], each of which would choose its model, its account or
//! another key, or change what it asks. The API key and the API's endpoint,
//! `PERCH_API_KEY` and `PERCH_BASE_URL`, it inherits from the environment
//! the tool was started in, where the workflow `semantic` names both and the
//! shape holds the endpoint's value; no command line the tool forms or shows
//! names the key, and every text of perch's that the tool passes on has the
//! key's value taken out.
//!
//! Perch's exit is read as its documents state it: 0 found nothing that
//! gates, 3 found something, 1 could not run or got no answer, 2 was given a
//! wrong command line. Its exit 1, and an answer without the fields the tool
//! reads, are never read as clean: the first is the far side that did not
//! answer, the second a failed tool. A scan's issues are read in the two
//! shapes perch writes them, by the module `issues`.

mod issues;

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::finding::{Asker, ToolFailure};
use crate::system::{Invocation, Output, RunError, System};

use self::issues::issue;
use super::rules::Rule;

/// The package of perch, as its pin names it.
pub const PACKAGE: &str = "@lakeday/perch";

/// The pin's file, from the root.
pub const MANIFEST: &str = ".perch/package.json";

/// Where the lockfile's install puts perch, from the root.
pub const INSTALLED: &str = ".perch/node_modules/@lakeday/perch";

/// The variables perch is started without: those that choose its model, its
/// account or another key, or change what it asks.
pub const REMOVED: [&str; 8] = [
    "PERCH_MODEL_ID",
    "PERCH_MAX_QUESTIONS",
    "PERCH_MAX_OPTIONS",
    "PERCH_CONTEXT_LENGTH",
    "PERCH_ORGANIZATION",
    "PERCH_REPOSITORY",
    "OPENAI_API_KEY",
    "TYPESAFE_API_KEY",
];

/// The fix of a perch that is not installed at its pin.
const INSTALL: &str = "Install perch from its lockfile with `pnpm --dir .perch install --frozen-lockfile --ignore-scripts`, as the workflow `semantic` does.";

/// Holds the perch the tier starts: its program, the home it is given, and
/// the key's value, which every text of perch's is cleared of.
#[derive(Clone, Debug)]
pub struct Perch {
    program: PathBuf,
    home: PathBuf,
    key: String,
}

/// Names what perch gave back.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer<T> {
    /// It answered, in the form the tool reads.
    Answered(T),
    /// Its far side did not answer.
    Unanswered(ToolFailure),
    /// It, or what starts it, failed.
    Failed(ToolFailure),
}

/// Holds perch's answer for one case: how many rules it asked, and its
/// certainty of a break of the rule, when it listed one.
#[derive(Clone, Debug, PartialEq)]
pub struct Checked {
    /// How many rules perch asked of the unit.
    pub asked: u64,
    /// Perch's certainty of a break of the rule, past the rule's floor.
    pub broken: Option<f64>,
}

/// Holds one break that perch found in a change.
#[derive(Clone, Debug, PartialEq)]
pub struct Break {
    /// The rule broken.
    pub rule: String,
    /// The file, from the root.
    pub path: String,
    /// The unit's first line.
    pub line: u32,
    /// The unit: a function, a test, or the file.
    pub name: String,
    /// Perch's certainty of the break.
    pub sure: f64,
}

/// Returns the perch installed at its pin under `root`, with `home` as its
/// home and `key` as the value to clear from what it prints.
///
/// # Errors
///
/// Returns a failed tool when the pin cannot be read or perch is not
/// installed at it.
pub fn ready(
    root: &Path,
    home: &Path,
    key: &str,
    system: &dyn System,
) -> Result<Perch, ToolFailure> {
    let version = |path: &Path, pointer: &str| {
        system
            .read(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| {
                value
                    .pointer(pointer)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
    };
    let Some(pinned) = version(&root.join(MANIFEST), "/dependencies/@lakeday~1perch") else {
        return Err(ToolFailure::new(
            "perch",
            &format!("`{MANIFEST}` names no version of `{PACKAGE}`."),
            &format!("Pin `{PACKAGE}` in `{MANIFEST}` at one exact version."),
        ));
    };
    let installed = version(&root.join(INSTALLED).join("package.json"), "/version");
    match installed {
        Some(installed) if installed == pinned => Ok(Perch {
            program: root.join(INSTALLED).join("bin/perch.mjs"),
            home: home.to_path_buf(),
            key: key.to_owned(),
        }),
        Some(installed) => Err(ToolFailure::new(
            "perch",
            &format!(
                "The perch installed under `{INSTALLED}` is `{installed}`, and `{MANIFEST}` pins `{pinned}`."
            ),
            INSTALL,
        )),
        None => Err(ToolFailure::new(
            "perch",
            &format!("Perch is not installed under `{INSTALLED}`."),
            INSTALL,
        )),
    }
}

impl Perch {
    /// Returns the invocation of perch with `args`, run in `cwd`.
    #[must_use]
    pub fn invocation(&self, args: &[&str], cwd: &Path) -> Invocation {
        let program = self.program.to_string_lossy();
        let mut words = vec![program.as_ref()];
        words.extend(args);
        let home = self.home.to_string_lossy();
        REMOVED.iter().fold(
            Invocation::new("node", &words, cwd).with_env("HOME", &home),
            |invocation, name| invocation.without_env(name),
        )
    }

    /// Returns `text` with the key's value taken out.
    #[must_use]
    pub fn cleared(&self, text: &str) -> String {
        if self.key.is_empty() {
            text.to_owned()
        } else {
            text.replace(&self.key, "[the key]")
        }
    }

    /// Runs perch and returns what it printed, or how it did not answer.
    fn ran(&self, system: &dyn System, invocation: &Invocation) -> Result<Output, Stopped> {
        let output = system.run(invocation).map_err(|error| {
            let why = match error {
                RunError::NotFound => "the program `node` was not found on `PATH`".to_owned(),
                RunError::Refused(why) => format!("`node` could not start: {why}"),
            };
            Stopped::Failed(ToolFailure::new(
                "perch",
                &format!("Perch could not start: {why}."),
                "Install the Node that `[package.metadata.pins]` of `tools/xtask/Cargo.toml` names, and put `node` on `PATH`; `cargo xtask doctor` shows the version.",
            ))
        })?;
        let said = self.cleared(&output.last_words());
        match output.code {
            Some(0 | 3) => Ok(output),
            Some(1) => Err(Stopped::Unanswered(ToolFailure::unreached(
                Asker::Tool,
                "perch",
                &format!(
                    "Perch's far side did not answer, or perch could not run (exit 1): {said}"
                ),
                "Read the job's log for perch's own words, and run the workflow again; nothing it did not answer was judged.",
            ))),
            code => Err(Stopped::Failed(ToolFailure::new(
                "perch",
                &format!(
                    "Perch ended {}: {said}",
                    code.map_or_else(
                        || "on a signal".to_owned(),
                        |code| format!("with exit {code}")
                    )
                ),
                &format!("Run `{}` alone, and read what it says.", invocation.shown()),
            ))),
        }
    }

    /// Asks the rule `rule` of the unit `unit`, in the folder `cwd`, keeping
    /// perch's results under `out`; `notes` gets perch's line of what it
    /// spent.
    pub fn check(
        &self,
        system: &dyn System,
        (unit, rule): (&str, &str),
        cwd: &Path,
        out: &Path,
        notes: &mut Vec<String>,
    ) -> Answer<Checked> {
        let out = out.to_string_lossy();
        let invocation = self.invocation(
            &["check", unit, "--rules", rule, "--json", "--out", &out],
            cwd,
        );
        let output = match self.ran(system, &invocation) {
            Ok(output) => output,
            Err(stopped) => return stopped.answer(),
        };
        notes.extend(self.spent(&output, &format!("for the case of `{rule}` at `{unit}`")));
        let value = serde_json::from_str::<Value>(&output.stdout).ok();
        let asked = value
            .as_ref()
            .and_then(|value| value.get("checked"))
            .and_then(Value::as_u64);
        let broken = value
            .as_ref()
            .and_then(|value| value.get("broken"))
            .and_then(Value::as_array);
        match (asked, broken) {
            (Some(asked), Some(broken)) => Answer::Answered(Checked {
                asked,
                broken: broken
                    .iter()
                    .find(|item| item.get("rule").and_then(Value::as_str) == Some(rule))
                    .map(|item| item.get("broken").and_then(Value::as_f64).unwrap_or(0.0)),
            }),
            _ => Answer::Failed(unread(&invocation, "`checked` and `broken`")),
        }
    }

    /// Asks every rule of `rules` of the code that changed since `base`, at
    /// `root`, keeping perch's results under `out`; `notes` gets what it read
    /// and spent.
    pub fn scan(
        &self,
        system: &dyn System,
        base: &str,
        (root, out): (&Path, &Path),
        rules: &[Rule],
        notes: &mut Vec<String>,
    ) -> Answer<Vec<Break>> {
        let out = out.to_string_lossy();
        let invocation = self.invocation(
            &[
                "scan",
                "--since",
                base,
                "--filter",
                "type=lint",
                "--json",
                "--out",
                &out,
            ],
            root,
        );
        let output = match self.ran(system, &invocation) {
            Ok(output) => output,
            Err(stopped) => return stopped.answer(),
        };
        if output.stdout.trim() == format!("Nothing changed since {base}.") {
            notes.push(format!(
                "perch read no unit: nothing that a rule asks of changed since `{base}`."
            ));
            return Answer::Answered(Vec::new());
        }
        let value = serde_json::from_str::<Value>(&output.stdout).ok();
        let Some(issues) = value
            .as_ref()
            .and_then(|value| value.get("issues"))
            .and_then(Value::as_array)
        else {
            return Answer::Failed(unread(&invocation, "`issues`"));
        };
        let mut breaks = Vec::new();
        for (at, item) in issues.iter().enumerate() {
            match issue(item, rules) {
                Ok(found) => breaks.extend(found),
                Err(lacking) => {
                    return Answer::Failed(ToolFailure::new(
                        "perch",
                        &format!(
                            "Perch's answer lists issue {} of {} {lacking}, so it is read as no answer and never as clean.",
                            at + 1,
                            issues.len()
                        ),
                        &format!(
                            "Run `{}` alone, and read what it prints.",
                            invocation.shown()
                        ),
                    ));
                }
            }
        }
        let usage = value.as_ref().and_then(|value| value.get("usage"));
        notes.push(format!(
            "perch judged the change since `{base}`: {} break(s); {}.",
            breaks.len(),
            usage.map_or_else(|| "it gave no usage".to_owned(), billed)
        ));
        notes.extend(self.spent(&output, "for the change"));
        Answer::Answered(breaks)
    }

    /// Perch's own lines of what a run spent, from its standard error.
    fn spent(&self, output: &Output, what: &str) -> Vec<String> {
        output
            .stderr
            .lines()
            .map(str::trim)
            .filter(|line| {
                line.split_whitespace()
                    .nth(1)
                    .is_some_and(|word| word.starts_with("request"))
            })
            .map(|line| format!("perch spent, {what}: {}.", self.cleared(line)))
            .collect()
    }
}

/// Names how a run of perch gave nothing to read.
enum Stopped {
    /// Its far side did not answer.
    Unanswered(ToolFailure),
    /// It, or what starts it, failed.
    Failed(ToolFailure),
}

impl Stopped {
    /// Returns the answer that says so.
    fn answer<T>(self) -> Answer<T> {
        match self {
            Self::Unanswered(failure) => Answer::Unanswered(failure),
            Self::Failed(failure) => Answer::Failed(failure),
        }
    }
}

/// The failure of an answer that holds none of `wanted`.
fn unread(invocation: &Invocation, wanted: &str) -> ToolFailure {
    ToolFailure::new(
        "perch",
        &format!(
            "Perch's answer holds no {wanted}, so it is read as no answer and never as clean."
        ),
        &format!(
            "Run `{}` alone, and read what it prints.",
            invocation.shown()
        ),
    )
}

/// What perch's usage says it spent, for each model that answered.
fn billed(usage: &Value) -> String {
    let models = usage.as_object().map_or_else(Vec::new, |models| {
        models
            .iter()
            .map(|(model, spent)| {
                let requests = spent.get("requests").and_then(Value::as_u64).unwrap_or(0);
                let cost = spent
                    .get("billedNanos")
                    .and_then(Value::as_f64)
                    .map(|nanos| nanos / 1e9)
                    .or_else(|| spent.get("cost").and_then(Value::as_f64));
                let cost = cost.map_or_else(|| "no price".to_owned(), |cost| format!("${cost:.4}"));
                format!("{requests} request(s) of `{model}`, {cost}")
            })
            .collect()
    });
    if models.is_empty() {
        "it asked nothing".to_owned()
    } else {
        models.join("; ")
    }
}
