// SPDX-License-Identifier: Apache-2.0
//! Writes the edge's tables into `docs/a2a.md` at the repository's root, each between its markers,
//! from [`munus_api_a2a::tables`]: the generator of this crate that `cargo xtask gen` runs, so that
//! the page's tables of states, operations and errors are the ones the edge decides by.
//!
//! With no argument it writes the page where it is not what the tables give. With `--check` it
//! writes nothing, and names the page where it would. It prints on standard output one line where
//! it wrote or found the page so, `wrote <path>` or `stale <path>`, the path from the folder it runs
//! in, and exits 1 when it printed `stale`, else 0. It has no rule for a change, since a table may
//! change as the edge does, so it holds no file against a base and takes no `--base`. A command
//! line it does not take, a page that does not mark a table once, or a page it cannot read or write,
//! is one line on standard error and exit 2.

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

// jscpd:ignore-start: each generator is a program of its own, and `cargo xtask gen` gives every one the same command line, which each reads alike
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
// jscpd:ignore-end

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
    let page = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../../docs/a2a.md")
        .canonicalize()?;
    let text = std::fs::read_to_string(&page)
        .map_err(|error| format!("the page `{}` cannot be read: {error}", page.display()))?;
    let written = munus_api_a2a::tables(&text)?;
    if written == text {
        return Ok((None, ExitCode::SUCCESS));
    }
    let here = std::env::current_dir()?.canonicalize()?;
    let shown = (page.strip_prefix(&here).unwrap_or(&page))
        .to_string_lossy()
        .replace('\\', "/");
    if check {
        return Ok((Some(format!("stale {shown}")), ExitCode::FAILURE));
    }
    std::fs::write(&page, written)?;
    Ok((Some(format!("wrote {shown}")), ExitCode::SUCCESS))
}
