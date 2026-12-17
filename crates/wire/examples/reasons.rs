// SPDX-License-Identifier: Apache-2.0
//! Writes the reference page of each reason of the registry, `docs/reasons/<reason>.md`, and
//! their index, `docs/reasons.md`: the wire's second generator, which `cargo xtask gen` runs.
//!
//! The folder holds exactly one page for each reason of [`Reason::ALL`], so a page that
//! differs from what the registry writes, a reason with no page and a file of no reason are
//! each `stale`. With no argument it writes every stale page and removes every file of no
//! reason. With `--check` it writes nothing. With `--base <folder>` it writes nothing and
//! finds nothing, since a page has no rule for a change beside being the registry's.
//!
//! It prints on standard output one line for each file it wrote, removed or found,
//! `wrote <path>` or `stale <path>`, each path from the folder it runs in, and exits 1 when it
//! printed `stale`. A command line it does not take, or a file it cannot read, is one line on
//! standard error and exit 2.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use munus_wire::Reason;

#[path = "../tests/wire/schemas/pages.rs"]
mod pages;

// jscpd:ignore-start: each generator is a program of its own, and `cargo xtask gen` gives every one the same command line, which each reads alike
/// What the command line asks for.
enum Mode {
    Write,
    Check,
    Base,
}

#[expect(
    clippy::disallowed_methods,
    reason = "this command's report is read by `cargo xtask gen` and by a person, and its failure is one line on standard error"
)]
fn main() -> ExitCode {
    let mut lines = Vec::new();
    let code = match run(&mut lines) {
        Ok(code) => code,
        Err(failed) => {
            let mut stderr = std::io::stderr().lock();
            return match writeln!(stderr, "error: {failed}") {
                Ok(()) | Err(_) => ExitCode::from(2),
            };
        }
    };
    let mut stdout = std::io::stdout().lock();
    for line in lines {
        if writeln!(stdout, "{line}").is_err() {
            return ExitCode::from(2);
        }
    }
    code
}
// jscpd:ignore-end

/// Does what the command line asks, puts each line to print in `lines`, and returns the exit.
fn run(lines: &mut Vec<String>) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mode = mode(&std::env::args().skip(1).collect::<Vec<_>>())?;
    if matches!(mode, Mode::Base) {
        return Ok(ExitCode::SUCCESS);
    }
    let docs = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs")
        .canonicalize()?;
    let here = std::env::current_dir()?.canonicalize()?;
    let shown = |path: &Path| {
        path.strip_prefix(&here)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    };
    let folder = docs.join("reasons");
    let anchors = pages::anchors(&std::fs::read_to_string(docs.join("spec/kernel.md"))?);
    let mut wanted: BTreeMap<PathBuf, String> = BTreeMap::new();
    for reason in Reason::ALL {
        wanted.insert(
            folder.join(format!("{}.md", reason.name())),
            pages::page(*reason, &anchors, "../spec/kernel.md")?,
        );
    }
    wanted.insert(
        docs.join("reasons.md"),
        pages::index(&anchors, "spec/kernel.md")?,
    );
    let mut stray = Vec::new();
    match std::fs::read_dir(&folder) {
        Ok(entries) => {
            for entry in entries {
                let path = entry?.path();
                if !wanted.contains_key(&path) {
                    stray.push(path);
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    stray.sort();
    let mut stale: Vec<(&PathBuf, &String)> = Vec::new();
    for (path, text) in &wanted {
        if committed(path)?.as_ref() != Some(text) {
            stale.push((path, text));
        }
    }
    if matches!(mode, Mode::Check) {
        lines.extend(
            stale
                .iter()
                .map(|(path, _)| format!("stale {}", shown(path))),
        );
        lines.extend(stray.iter().map(|path| format!("stale {}", shown(path))));
        return Ok(if lines.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    std::fs::create_dir_all(&folder)?;
    for (path, text) in stale {
        std::fs::write(path, text)?;
        lines.push(format!("wrote {}", shown(path)));
    }
    for path in stray {
        if path.is_dir() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path)?;
        }
        lines.push(format!("wrote {}", shown(&path)));
    }
    Ok(ExitCode::SUCCESS)
}

// jscpd:ignore-start: each generator is a program of its own, and `cargo xtask gen` gives every one the same command line, which each reads alike
/// Reads the command line: nothing, `--check`, or `--base <folder>`.
fn mode(args: &[String]) -> Result<Mode, String> {
    match args {
        [] => Ok(Mode::Write),
        [flag] if flag == "--check" => Ok(Mode::Check),
        [flag, _] if flag == "--base" => Ok(Mode::Base),
        _ => Err(format!(
            "the command line `{}` is not one this command takes: give nothing, `--check`, or `--base <folder>`",
            args.join(" ")
        )),
    }
}

/// The text of a file, or `None` when there is no file.
fn committed(path: &Path) -> Result<Option<String>, std::io::Error> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
// jscpd:ignore-end
