// SPDX-License-Identifier: Apache-2.0
//! Writes the schema of each of the edge's A2A extensions, `docs/a2a/<name>/v1.json` (send's three,
//! `v1.request.json`, `v1.answer.json` and `v1.params.json`), beside its page, from
//! `munus_api_a2a::schemas`: the edge's generator, which `cargo xtask gen` runs.
//!
//! An extension's address is for ever, and a change its readers can't read takes a new one
//! (A2A 1.0, §4.6.3). So each schema is judged by the wire's own rules for its released schemas
//! (`crates/wire/tests/wire/compat.rs`): with no argument it writes a stale schema only where a
//! reader of the committed one can read it, and refuses otherwise; with `--check` it writes
//! nothing; with `--base <folder>` it judges each file as it stands against its copy there. A
//! break is `break <path>: <how>`. It prints one line for each file it
//! wrote or found, `wrote <path>`, `stale <path>` or `break <path>: <how>`, each path from the
//! folder it runs in, and exits 1 when it printed `stale` or `break`. A command line it does not
//! take, or a file it cannot read, is one line on standard error and exit 2.

// The wire's rules name the wire by its published name, which this crate imports as `wire`.
extern crate wire as munus_wire;

#[path = "../../../../../wire/tests/wire/compat.rs"]
mod compat;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::Value;

// jscpd:ignore-start: each generator is a program of its own, and `cargo xtask gen` gives every one the same command line, which each reads alike
/// What the command line asks for.
enum Mode {
    Write,
    Check,
    Base(PathBuf),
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

/// Does what the command line asks, puts each line to print in `lines`, and returns the exit.
fn run(lines: &mut Vec<String>) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mode = mode(&std::env::args().skip(1).collect::<Vec<_>>())?;
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../docs/a2a");
    std::fs::create_dir_all(&docs)?;
    let docs = docs.canonicalize()?;
    let here = std::env::current_dir()?.canonicalize()?;
    let shown = |path: &Path| {
        path.strip_prefix(&here)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    };
    // jscpd:ignore-end
    let mut failed = false;
    for (relative, schema) in munus_api_a2a::schemas() {
        let path = docs.join(relative);
        let text = format!("{}\n", serde_json::to_string_pretty(&schema)?);
        let (was, now) = match &mode {
            Mode::Base(base) => {
                let Some(was) = committed(&base.join("docs/a2a").join(relative))? else {
                    continue;
                };
                (Some(was), committed(&path)?.unwrap_or_default())
            }
            Mode::Check | Mode::Write => (committed(&path)?, text.clone()),
        };
        if let Some(was) = &was {
            let now: Value = serde_json::from_str(&now).unwrap_or(Value::Null);
            let breaks = compat::breaks(&serde_json::from_str(was)?, &now);
            if !breaks.is_empty() {
                lines.push(format!("break {}: {}", shown(&path), breaks.join("; ")));
                failed = true;
                continue;
            }
        }
        if matches!(mode, Mode::Base(_)) || was.as_ref() == Some(&text) {
            continue;
        }
        if matches!(mode, Mode::Check) {
            lines.push(format!("stale {}", shown(&path)));
            failed = true;
        } else {
            std::fs::create_dir_all(path.parent().unwrap_or(&docs))?;
            std::fs::write(&path, text)?;
            lines.push(format!("wrote {}", shown(&path)));
        }
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

// jscpd:ignore-start: each generator is a program of its own, and `cargo xtask gen` gives every one the same command line, which each reads alike
/// Reads the command line: nothing, `--check`, or `--base <folder>`.
fn mode(args: &[String]) -> Result<Mode, String> {
    match args {
        [] => Ok(Mode::Write),
        [flag] if flag == "--check" => Ok(Mode::Check),
        [flag, base] if flag == "--base" => Ok(Mode::Base(PathBuf::from(base))),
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
