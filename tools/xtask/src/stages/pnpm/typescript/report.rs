// SPDX-License-Identifier: Apache-2.0
//! What a TypeScript member's compiler, linter, formatter and package's check print, read into
//! findings at each file of the member and its line, under each tool's own code, and the check's
//! under `package`. A path that a tool prints is from the member's folder, where the stage runs
//! it; a finding's is from the root. oxlint, Prettier and the check read the member's folder
//! alone, `.`; the compiler reads what the configuration takes in, which may lie outside it, and
//! its path is made one from the root ([`super::super::from_project`]).

use serde_json::Value;

use crate::finding::lints::Staged;
use crate::finding::{Code, Finding};
use crate::stages::pnpm::from_project;
use crate::system::Output;

/// Reads `tsc --pretty false`'s lines on standard output, `<file>(<line>,<column>): error
/// TS<n>: <message>`, each with the lines below it that it indents, into a finding under `TS<n>`
/// at the file and line. An error that names no file is the configuration's, `tsconfig.json`'s,
/// and an error of the configuration is mended there, not in the code it types.
#[must_use]
pub fn tsc(output: &Output, project: &str) -> Vec<Finding> {
    let mut found: Vec<(String, u32, String, String)> = Vec::new();
    for line in output.stdout.lines() {
        if line.starts_with(' ') {
            if let Some((_, _, _, message)) = found.last_mut() {
                message.push(' ');
                message.push_str(line.trim());
            }
            continue;
        }
        let (place, error) = line
            .split_once(": error ")
            .map_or((None, line.strip_prefix("error ")), |(place, error)| {
                (Some(place), Some(error))
            });
        let Some((code, message)) = error.and_then(|error| error.split_once(": ")) else {
            continue;
        };
        let (file, at) = place
            .and_then(|place| place.strip_suffix(')')?.rsplit_once('('))
            .map_or((super::TSCONFIG, 1), |(file, at)| {
                let line = at.split(',').next().and_then(|line| line.parse().ok());
                (file, line.unwrap_or(1))
            });
        found.push((
            from_project(project, file),
            at,
            code.to_owned(),
            message.to_owned(),
        ));
    }
    let whole = format!(
        "`{}` in `{project}` prints the compiler's whole message",
        super::ran("tsc")
    );
    let configuration = from_project(project, super::TSCONFIG);
    (found.into_iter())
        .map(|(path, line, code, message)| {
            let fix = if path == configuration {
                format!(
                    "Correct the member's configuration, `{}`, or the path it is given by; {whole}",
                    super::TSCONFIG
                )
            } else {
                format!("Correct the type, or the code it types; {whole}")
            };
            Finding::new(Code::foreign(&code), &path, line, &message, &fix)
        })
        .collect()
}

/// Reads oxlint's `--format json` report on standard output into a finding for each diagnostic,
/// an error or a warning alike, under its rule as oxlint names it, such as `eslint(no-debugger)`,
/// at the line its first label marks; with what that label says, and the rule's help as the fix.
/// A diagnostic that names no rule, absent or empty, is oxlint's own, such as a directive that
/// silences nothing: it is a finding under `oxlint`, whatever its words, so that no finding is
/// printed under an empty id; its fix is its help, or else the run that prints the whole report.
#[must_use]
pub fn oxlint(output: &Output, project: &str) -> Vec<Finding> {
    let Ok(report) = serde_json::from_str::<Value>(&output.stdout) else {
        return Vec::new();
    };
    let diagnostics =
        (report.get("diagnostics").and_then(Value::as_array)).map_or(&[][..], Vec::as_slice);
    (diagnostics.iter())
        .map(|diagnostic| {
            let text =
                |key: &str| (diagnostic.get(key).and_then(Value::as_str)).unwrap_or_default();
            let line = (diagnostic
                .pointer("/labels/0/span/line")
                .and_then(Value::as_u64))
            .and_then(|line| u32::try_from(line).ok());
            let mut message = text("message").to_owned();
            if let Some(said) = diagnostic
                .pointer("/labels/0/label")
                .and_then(Value::as_str)
            {
                message = format!("{}. {said}", message.trim_end_matches('.'));
            }
            let (code, fix) = match (text("code"), text("help")) {
                ("", "") => (
                    Code::from(Staged::Oxlint),
                    format!(
                        "Run `{}` in `{project}` to read oxlint's whole report",
                        super::ran("oxlint")
                    ),
                ),
                ("", help) => (Code::from(Staged::Oxlint), help.to_owned()),
                (code, "") => (
                    Code::foreign(code),
                    format!("Correct the code as the rule's page says: {}", text("url")),
                ),
                (code, help) => (Code::foreign(code), help.to_owned()),
            };
            Finding::new(
                code,
                &format!("{project}/{}", text("filename")),
                line.unwrap_or(1),
                &message,
                &fix,
            )
        })
        .collect()
}

/// Prettier's code for "something is wrong with Prettier": a file it could not parse, or a
/// configuration it could not read. The stage takes it for a failed tool, whatever else Prettier
/// printed, and the tool's failure quotes its first error.
pub const BROKEN: i32 = 2;

/// What Prettier says, on standard error, of an option of its configuration that it does not
/// know, which it then formats as if the option were not there.
const UNKNOWN: &str = "Ignored unknown option";

/// Reads Prettier's `--list-different` lines on standard output, a file each that it would
/// format, into a finding at each file under `prettier`; and what it says on standard error: an
/// option of its configuration that it does not know, a finding at the configuration; any other
/// line it marks `[warn]` or `[error]`, a finding at the member with its words, unless it ended
/// with [`BROKEN`], whose failure says them. Prettier repeats a warning for each file it reads;
/// the findings, alike, are one.
#[must_use]
pub fn prettier(output: &Output, project: &str) -> Vec<Finding> {
    let mut found = listed(&output.stdout, project);
    let broken = output.code == Some(BROKEN);
    for line in output.stderr.lines() {
        let Some(words) = (line.strip_prefix("[warn]"))
            .or_else(|| line.strip_prefix("[error]"))
            .map(str::trim)
            .filter(|words| !words.is_empty())
        else {
            continue;
        };
        if broken && !words.starts_with(UNKNOWN) {
            continue;
        }
        found.push(if words.starts_with(UNKNOWN) {
            Finding::new(
                Staged::Prettier,
                &format!("{project}/{}", super::PRETTIER),
                1,
                &format!(
                    "Prettier does not know an option of the configuration, and formats as if it were not there. It printed: {words}"
                ),
                "Name an option that Prettier reads, as its line says, or remove it",
            )
        } else {
            Finding::new(
                Staged::Prettier,
                project,
                1,
                &format!("Prettier printed: {words}"),
                &format!(
                    "Run `{}` in `{project}` to read the whole of its output, and correct what it names",
                    super::ran("prettier")
                ),
            )
        });
    }
    found
}

/// A finding under `prettier` at each file that `printed`, Prettier's list, names.
fn listed(printed: &str, project: &str) -> Vec<Finding> {
    (printed.lines().map(str::trim))
        .filter(|line| !line.is_empty())
        .map(|file| {
            Finding::new(
                Staged::Prettier,
                &format!("{project}/{file}"),
                1,
                &format!(
                    "The file is not formatted as Prettier formats it under the member's `{}`",
                    super::PRETTIER
                ),
                &format!(
                    "Run `{}/prettier --config {} --no-editorconfig --write {file}` in `{project}`, and keep what it writes",
                    crate::system::LINKED,
                    super::PRETTIER
                ),
            )
        })
        .collect()
}

/// The package's check's code for a step of its own that could not run, such as a program it
/// needs that will not start: the stage takes it for a failed tool, whatever else it printed.
pub const STOPPED: i32 = 2;

/// Reads the package's check's lines on standard output, `<path>:<line>: <checker>: <message>`,
/// the path from the member, into a finding under `package` at the file and line, its message
/// the checker's name, quoted as the check wrote it, and what it said, so that a checker's own
/// code stays in the message. A line of another form is not the check's finding.
#[must_use]
pub fn package(output: &Output, project: &str) -> Vec<Finding> {
    let fix = format!(
        "Correct what the check names; `{}` in `{project}` prints the package's whole check",
        super::ran(super::CHECK)
    );
    (output.stdout.lines())
        .filter_map(|line| {
            let (path, rest) = line.split_once(':')?;
            let (at, said) = rest.split_once(": ")?;
            let at = at.parse::<u32>().ok()?;
            let path = Some(path).filter(|path| !path.is_empty())?;
            let message = said.split_once(": ").map_or_else(
                || said.to_owned(),
                |(checker, words)| format!("`{checker}`: {words}"),
            );
            Some(Finding::new(
                Staged::Package,
                &format!("{project}/{path}"),
                at,
                &message,
                &fix,
            ))
        })
        .collect()
}
