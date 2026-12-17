// SPDX-License-Identifier: Apache-2.0
//! Writes the schema of each of the edge's A2A extensions, `docs/a2a/<name>/v1.json`, beside its
//! page, from `munus_api_a2a::schemas`: the edge's generator, which `cargo xtask gen` runs.
//!
//! An extension's address is for ever, and a change its readers can't read takes a new one
//! (A2A 1.0, §4.6.3). So with `--base <folder>` it judges each schema against its copy there: a
//! property the base has must still be there, of the same type, and a key the base requires must
//! still be required; anything else may grow. A break is `break <path>: <how>`. With no argument it
//! writes each stale schema; with `--check` it writes nothing. It prints one line for each file it
//! wrote or found, `wrote <path>`, `stale <path>` or `break <path>: <how>`, each path from the
//! folder it runs in, and exits 1 when it printed `stale` or `break`. A command line it does not
//! take, or a file it cannot read, is one line on standard error and exit 2.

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
    for (name, schema) in munus_api_a2a::schemas() {
        let relative = format!("{name}/v1.json");
        let path = docs.join(&relative);
        let text = format!("{}\n", serde_json::to_string_pretty(&schema)?);
        match &mode {
            Mode::Base(base) => {
                let Some(was) = committed(&base.join("docs/a2a").join(&relative))? else {
                    continue;
                };
                let was: Value = serde_json::from_str(&was)?;
                let tree: Value = match committed(&path)? {
                    Some(tree) => serde_json::from_str(&tree)?,
                    None => Value::Null,
                };
                if let Some(how) = broken(&was, &tree, "") {
                    lines.push(format!("break {}: {how}", shown(&path)));
                    failed = true;
                }
            }
            Mode::Check | Mode::Write => {
                if committed(&path)?.as_ref() == Some(&text) {
                    continue;
                }
                if matches!(mode, Mode::Check) {
                    lines.push(format!("stale {}", shown(&path)));
                    failed = true;
                } else {
                    if let Some(folder) = path.parent() {
                        std::fs::create_dir_all(folder)?;
                    }
                    std::fs::write(&path, text)?;
                    lines.push(format!("wrote {}", shown(&path)));
                }
            }
        }
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Returns how `now` breaks a reader of `was`, at `at`, where it does: a property gone or of
/// another type, or a key no longer required, at any depth.
fn broken(was: &Value, now: &Value, at: &str) -> Option<String> {
    if was.get("type") != now.get("type") {
        return Some(format!(
            "`{at}` is no longer of the type {}",
            was.get("type")?
        ));
    }
    let required = |schema: &Value| -> Vec<Value> {
        (schema.get("required").and_then(Value::as_array))
            .cloned()
            .unwrap_or_default()
    };
    if let Some(gone) = required(was)
        .into_iter()
        .find(|key| !required(now).contains(key))
    {
        return Some(format!("`{at}` no longer requires {gone}"));
    }
    for group in ["properties", "$defs"] {
        let Some(was) = was.get(group).and_then(Value::as_object) else {
            continue;
        };
        for (key, was) in was {
            let deeper = format!("{at}/{key}");
            match now.get(group).and_then(|now| now.get(key)) {
                Some(now) => {
                    if let Some(how) = broken(was, now, &deeper) {
                        return Some(how);
                    }
                }
                None => return Some(format!("`{deeper}` is gone")),
            }
        }
    }
    None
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
