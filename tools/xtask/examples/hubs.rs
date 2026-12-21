// SPDX-License-Identifier: Apache-2.0
//! Writes each hub's generated first line and map from the things under it:
//! the hubs' generator, for `cargo xtask gen`.
//!
//! With no argument it writes each hub whose generated lines are not what the
//! tree gives. With `--check` it writes nothing, and names each such hub. It
//! prints on standard output one line for each hub it wrote or found,
//! `wrote <path>` or `stale <path>`, each path from the root, where it runs,
//! and exits 1 when it printed `stale`, else 0. A hub's generated lines have
//! no rule for a change, so it holds no file against a base and takes no
//! `--base`. A command line it does not take, a tree it cannot read or a hub
//! it cannot write is one line on standard error and exit 2.
//!
//! It finds the hubs, reads what is under them and writes their lines with
//! `xtask::stages::guides`, the code that the lints on hubs read them with.

use std::io::Write as _;
use std::process::ExitCode;

use xtask::context::Context;
use xtask::stages::guides::generated;
use xtask::stages::guides::tree::{Tree, hub_path};
use xtask::system::{OsSystem, System};

// jscpd:ignore-start: each generator is a program of its own, and `cargo xtask gen` gives every one the same command line, which each reads alike
/// What the command line asks for.
enum Mode {
    /// Write each stale hub.
    Write,
    /// Write nothing, and name each stale hub.
    Check,
}

#[expect(
    clippy::disallowed_methods,
    reason = "this command's report is read by `cargo xtask gen` and by a person, and its failure is one line on standard error"
)]
fn main() -> ExitCode {
    match run() {
        Ok((lines, code)) => {
            let mut out = std::io::stdout().lock();
            if lines.iter().all(|line| writeln!(out, "{line}").is_ok()) {
                code
            } else {
                ExitCode::from(2)
            }
        }
        Err(failed) => match writeln!(std::io::stderr().lock(), "error: {failed}") {
            Ok(()) | Err(_) => ExitCode::from(2),
        },
    }
}

/// Does what the command line asks, and returns the lines to print and the exit.
fn run() -> Result<(Vec<String>, ExitCode), String> {
    // An argument that is not Unicode is read with replacement characters,
    // so that it is refused as a word the command does not take.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let mode = match args.as_slice() {
        [] => Mode::Write,
        [flag] if flag == "--check" => Mode::Check,
        _ => {
            return Err(format!(
                "the command line `{}` is not one this command takes: give nothing or `--check`; it holds no file against a base",
                args.join(" ")
            ));
        }
    };
    let system = OsSystem::default();
    let context = Context::load(&system).map_err(|failed| failed.to_string())?;
    let tree = Tree::read(&context, &system).map_err(|failed| failed.to_string())?;
    let mut lines = Vec::new();
    for (folder, text) in generated::stale(&tree) {
        let path = hub_path(&folder);
        match mode {
            Mode::Write => {
                system
                    .write(&context.root.join(&path), &text)
                    .map_err(|why| format!("the hub `{path}` cannot be written: {why}"))?;
                lines.push(format!("wrote {path}"));
            }
            Mode::Check => lines.push(format!("stale {path}")),
        }
    }
    let code = match mode {
        Mode::Check if !lines.is_empty() => 1,
        Mode::Check | Mode::Write => 0,
    };
    Ok((lines, ExitCode::from(code)))
}
// jscpd:ignore-end
