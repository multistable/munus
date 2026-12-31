// SPDX-License-Identifier: Apache-2.0
//! Writes the served profile into §13 of `docs/spec/kernel.md`, under its header row, from the
//! wire's lists of what the server reads, hears and answers and from the kit: the tool's second
//! generator, for `cargo xtask gen`. Its rows are each act whose form the wire publishes
//! (`ACT_FORMS`), each signal it carries (`Signal::KEYS`), and each thing a read names that a
//! read's answer can carry (`Thing::KEYS` that `Seen::KEYS` holds), in those orders, each in the
//! text's words; [`replay::profile`] counts them over `spec/vectors/`, `spec/passed.txt` and
//! `spec/machine-passed.txt`.
//!
//! With no argument it writes the text where it is not what the lists and the kit give. With
//! `--check` it writes nothing, and names the text where it would. It prints on standard output
//! one line where it wrote or found the text so, `wrote <path>` or `stale <path>`, the path from
//! the folder it runs in, and exits 1 when it printed `stale`, else 0. It has no rule for a
//! change, since the counts move as the kit does, so it holds no file against a base and takes no
//! `--base`. A command line it does not take, a vector not in the kit's form, a signal of the wire
//! that has no word of the text here, a text that does not hold the table's header row once, or a
//! file it cannot read or write, is one line on standard error and exit 2.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

use replay::profile::{self, Passes, Row};
use wire::{ACT_FORMS, Seen, Signal, Thing};

// jscpd:ignore-start: the contract of `cargo xtask gen` is written in each generator, since no crate imports another's example
#[expect(
    clippy::disallowed_methods,
    reason = "this command's report is read by `cargo xtask gen` and by a person, and its failure is one line on standard error"
)]
fn main() -> ExitCode {
    let (line, code) = match run() {
        Ok(done) => done,
        Err(failed) => {
            return match writeln!(std::io::stderr().lock(), "error: {failed}") {
                Ok(()) | Err(_) => ExitCode::from(2),
            };
        }
    };
    let Some(line) = line else {
        return code;
    };
    match writeln!(std::io::stdout().lock(), "{line}") {
        Ok(()) => code,
        Err(_) => ExitCode::from(2),
    }
}

/// Does what the command line asks, and returns the line to print, if any, and the exit.
fn run() -> Result<(Option<String>, ExitCode), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let check = match args.as_slice() {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => {
            return Err(format!(
                "the command line `{}` is not one this command takes: give nothing or `--check`; it holds no file against a base",
                args.join(" ")
            )
            .into());
        }
    };
    // jscpd:ignore-end
    // each path is joined to the crate's folder in one call, so that `verify` reads it as this
    // crate's (`tools/xtask/src/change/reads.rs`)
    let passes = Passes {
        kernel: names(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/passed.txt"))?,
        machine: names(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/machine-passed.txt"),
        )?,
    };
    let kit = vectors(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/vectors"))?;
    let table = profile::table(&rows()?, &kit, &passes);
    let page = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec/kernel.md")
        .canonicalize()?;
    let text = std::fs::read_to_string(&page)
        .map_err(|error| format!("the text `{}` cannot be read: {error}", page.display()))?;
    let written = profile::place(&text, &table)?;
    if written == text {
        return Ok((None, ExitCode::SUCCESS));
    }
    // jscpd:ignore-start: the contract of `cargo xtask gen` is written in each generator, since no crate imports another's example
    let here = std::env::current_dir()?.canonicalize()?;
    let shown = (page.strip_prefix(&here).unwrap_or(&page))
        .to_string_lossy()
        .replace('\\', "/");
    if check {
        return Ok((Some(format!("stale {shown}")), ExitCode::FAILURE));
    }
    std::fs::write(&page, written)?;
    Ok((Some(format!("wrote {shown}")), ExitCode::SUCCESS))
    // jscpd:ignore-end
}

/// Returns the rows: each act, then each signal, then each read, as the wire lists them.
///
/// # Errors
///
/// Where the wire's forms of an act are not a list of objects that each name their act, or where
/// a signal of the wire has no word of the text.
fn rows() -> Result<Vec<Row>, String> {
    let forms: Vec<serde_json::Value> = serde_json::from_str(ACT_FORMS)
        .map_err(|error| format!("the wire's forms of an act are no JSON list: {error}"))?;
    let mut rows = Vec::new();
    for form in &forms {
        let act = (form.get("act").and_then(serde_json::Value::as_str))
            .ok_or_else(|| format!("the wire's form `{form}` names no act"))?;
        rows.push(row(act, "act", format!("act {act}")));
    }
    for &key in Signal::KEYS {
        let (kind, held) = signal(key)?;
        rows.push(row(key, kind, held));
    }
    for &key in Thing::KEYS.iter().filter(|key| Seen::KEYS.contains(key)) {
        rows.push(row(key, "read", format!("read {key}")));
    }
    Ok(rows)
}

/// Returns the word the text gives the wire's signal `key`, and what the kit writes for it: a
/// pull and a cursor are signals (§1.3), and a cursor for what came back another (§4.6), which the
/// kit writes as `signal` steps; a door and a card are a registration's (§8.4, §12, and §13's
/// inputs), which the kit writes as steps of their own.
///
/// # Errors
///
/// What to do, for a signal the wire carries that has no word here: the wire's signal type cannot
/// be matched in full from another crate, so a key it gains stops the generator until it is given
/// its word.
fn signal(key: &str) -> Result<(&'static str, String), String> {
    match key {
        Signal::PULL | Signal::CURSOR => Ok(("signal", format!("signal {key}"))),
        Signal::NEWS => Ok((
            "a cursor for what came back (§4.6)",
            format!("signal {key}"),
        )),
        Signal::DOOR => Ok(("a registration's door", "door".to_owned())),
        Signal::CARD => Ok(("a registration's card", "card".to_owned())),
        other => Err(format!(
            "the wire carries the signal `{other}`, which has no word of the text in `tools/replay/examples/profile.rs`: give it the word §13 gives it, and the step the kit writes it as"
        )),
    }
}

/// Returns a row of the table.
fn row(served: &str, kind: &str, held: String) -> Row {
    Row {
        served: served.to_owned(),
        kind: kind.to_owned(),
        held,
    }
}

/// Returns the names the list at `path` holds.
///
/// # Errors
///
/// Where the file cannot be read.
fn names(path: &Path) -> Result<BTreeSet<String>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("the list `{}` cannot be read: {error}", path.display()))?;
    Ok(replay::floor::names(&text)
        .into_iter()
        .map(|(_, name)| name)
        .collect())
}

/// Returns each vector of `folder`, by its name, with what it holds.
///
/// # Errors
///
/// Where the folder or a vector cannot be read, or a vector is not in the kit's form.
fn vectors(folder: &Path) -> Result<Vec<(String, BTreeSet<String>)>, String> {
    let unread = |error: std::io::Error| format!("`{}` cannot be read: {error}", folder.display());
    let mut vectors = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(unread)? {
        let path = entry.map_err(unread)?.path();
        let Some(name) = (path.file_name().and_then(|name| name.to_str()))
            .and_then(|name| name.strip_suffix(".jsonl"))
        else {
            continue;
        };
        let text = std::fs::read_to_string(&path).map_err(unread)?;
        let vector = replay::form::read(&text).map_err(|refused| {
            format!("`{}:{}`: {}", path.display(), refused.line, refused.what)
        })?;
        vectors.push((name.to_owned(), profile::held(&vector)));
    }
    vectors.sort();
    Ok(vectors)
}
