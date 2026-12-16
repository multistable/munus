// SPDX-License-Identifier: Apache-2.0
//! `a2a-kit`: A2A's conformance kit run against a served munus, its result held to
//! `docs/a2a-kit.toml`.
//!
//! - `a2a-kit fetch <folder>`: fetches the kit at its pinned commit, held to its digest, and its
//!   dependencies by its lock's hashes.
//! - `a2a-kit run <munus> <folder> <file>`: runs it against the program `munus`, prints the result's
//!   table, and fails where a word is `fail` or the result is not the file.
//! - `a2a-kit write <munus> <folder> <file>`: the same, and writes the file from the result.

mod agent;
mod result;
mod run;
mod shim;

use std::path::Path;
use std::process::ExitCode;

/// The file's header: what it is, and how it is written.
const HEADER: &str = "# SPDX-License-Identifier: Apache-2.0\n# A2A's conformance kit against munus: each requirement's word on each binding,\n# written by `a2a-kit write` from the kit's report, never by hand. `cargo xtask\n# a2a-kit` fails where a run comes to another file, or to a word `fail`. The\n# run's shim adds the development token, which the kit never sends, and gives\n# each message an id of its own that keeps the kit's prefix; both are\n# departures of the run, not of munus.\n";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let came = match words.as_slice() {
        ["fetch", folder] => run::fetch(Path::new(folder)),
        ["shim", to, token] => shimmed(to, token),
        ["run", munus, folder, file] => judged(munus, folder, file, false),
        ["write", munus, folder, file] => judged(munus, folder, file, true),
        _ => Err("usage: a2a-kit fetch <folder> | run <munus> <folder> <file> | write <munus> <folder> <file>".to_owned()),
    };
    match came {
        Ok(()) => ExitCode::SUCCESS,
        Err(words) => {
            eprintln!("a2a-kit: {words}");
            ExitCode::FAILURE
        }
    }
}

/// Runs the kit, prints its table, and holds the result to `file`, or writes it there.
fn judged(munus: &str, folder: &str, file: &str, write: bool) -> Result<(), String> {
    let report = run::run(Path::new(munus), Path::new(folder))?;
    let result = result::read(&report)?;
    println!(
        "a2a-kit: kit a2a-tck {} (sha256:{}), bindings JSONRPC, HTTP+JSON",
        run::COMMIT,
        run::DIGEST
    );
    print!("{}", result::table(&result));
    println!("result: {}", result::counted(&result));
    let written = result::written(&result, HEADER);
    let failed = result::failures(&result);
    if write {
        std::fs::write(file, &written).map_err(|error| error.to_string())?;
    } else {
        let held = std::fs::read_to_string(file).unwrap_or_default();
        if held != written {
            return Err(format!(
                "the run's result is not `{file}`: run `a2a-kit write`, and judge the diff"
            ));
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("{} failed: {}", failed.len(), failed.join("; ")))
    }
}

/// Serves the shim alone, to munus's A2A at `to`, printing where it listens.
fn shimmed(to: &str, token: &str) -> Result<(), String> {
    let to = to.parse().map_err(|_| format!("`{to}` is no address"))?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    println!("{}", listener.local_addr().map_err(|error| error.to_string())?);
    shim::Shim::new(to, token).serve(listener);
    Ok(())
}
