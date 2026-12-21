// SPDX-License-Identifier: Apache-2.0
//! What a TypeScript member's compiler, linter and formatter print, read into findings at each
//! file of the member and its line, under each tool's own code. A path that a tool prints is
//! from the member's folder, where the stage runs it; a finding's is from the root.

use serde_json::Value;

use crate::finding::lints::Staged;
use crate::finding::{Code, Finding};

/// Reads `tsc --pretty false`'s lines, `<file>(<line>,<column>): error TS<n>: <message>`, each
/// with the lines below it that it indents, into a finding under `TS<n>` at the file and line.
/// An error that names no file is the configuration's, `tsconfig.json`'s.
#[must_use]
pub fn tsc(printed: &str, project: &str) -> Vec<Finding> {
    let mut found: Vec<(String, u32, String, String)> = Vec::new();
    for line in printed.lines() {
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
            format!("{project}/{file}"),
            at,
            code.to_owned(),
            message.to_owned(),
        ));
    }
    let fix = format!(
        "Correct the type, or the code it types; `pnpm exec tsc --project {} --noEmit` in `{project}` prints the compiler's whole message",
        super::TSCONFIG
    );
    (found.into_iter())
        .map(|(path, line, code, message)| {
            Finding::new(Code::foreign(&code), &path, line, &message, &fix)
        })
        .collect()
}

/// Reads oxlint's `--format json` report into a finding for each diagnostic, under its rule as
/// oxlint names it, such as `eslint(no-debugger)`, at the line its first label marks; with what
/// that label says, and the rule's help as the fix.
#[must_use]
pub fn oxlint(printed: &str, project: &str) -> Vec<Finding> {
    let Ok(report) = serde_json::from_str::<Value>(printed) else {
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
            let fix = match text("help") {
                "" => format!("Correct the code as the rule's page says: {}", text("url")),
                help => help.to_owned(),
            };
            let file = text("filename").trim_start_matches("./");
            Finding::new(
                Code::foreign(text("code")),
                &format!("{project}/{file}"),
                line.unwrap_or(1),
                &message,
                &fix,
            )
        })
        .collect()
}

/// Reads Prettier's `--list-different` lines, a file each that it would format, into a finding
/// at each file under `prettier`.
#[must_use]
pub fn prettier(printed: &str, project: &str) -> Vec<Finding> {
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
                    "Run `pnpm exec prettier --config {} --write {file}` in `{project}`, and keep what it writes",
                    super::PRETTIER
                ),
            )
        })
        .collect()
}
