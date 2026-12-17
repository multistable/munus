// SPDX-License-Identifier: Apache-2.0
//! Runs A2A's conformance kit against munus.
//!
//! Its result is held to `docs/a2a-kit.toml`.
//!
//! - `a2a-kit run <repo> <folder> <file>`: runs the kit, in containers alone, against a munus built
//!   from the workspace at `repo`, in `folder`; prints the result's table, and fails where a word
//!   is `fail` or one the file does not hold. With no container runtime it refuses.
//! - `a2a-kit write <repo> <folder> <file>`: the same, and writes the file from the result.
//! - `a2a-kit run <repo> <folder> <file> --munus <program>`: the same against a Linux program of
//!   munus built already, a release's, the tool alone built from the workspace.
//! - `a2a-kit serve <munus>`: in munus's container, serves munus, the agent and the shim.
//! - `a2a-kit read <folder> <file> [--write]`: holds the report a run left in `folder` to the file,
//!   or writes the file from it, with no run.

mod agent;
mod result;
mod run;
mod shim;

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

/// The file's header: what it is, how it is written, and the run's three departures, each of the
/// shim's.
const HEADER: &str = "# SPDX-License-Identifier: Apache-2.0
# A2A's conformance kit against munus: each requirement's word on each binding,
# written by `a2a-kit write` from the kit's report, never by hand. `cargo xtask
# a2a-kit` fails where a run comes to another file, or to a word `fail`.
#
# A row's `level` is the kit's. `doesn't apply`: for a MUST, the card is the
# cause, as it declares none of what the requirement is about, or the
# requirement is another binding's; a MAY that munus does not take says so as
# its reason. `not tested by the kit` names, on each binding, the test of ours
# that proves it there, or why it does not apply; each named test is held to
# the tree.
#
# The run's shim, between the kit and munus on their container's loopback, changes three things,
# each a departure of the run and not of munus:
# 1. it adds the development token, which the kit never sends;
# 2. it gives each message an id of its own that keeps the kit's prefix, since
#    the kit sends one id with many texts, and takes that suffix out of every
#    answer, so that the kit reads its own ids back;
# 3. it holds a message whose text the kit sent to the same agent within the
#    run's repeats window, `1s`, the least an owner's line takes, until that
#    window has passed, and changes no byte of it: munus's guard on repeats
#    (§6.7) refuses the same message while the first is unattended, held by
#    `setting::the_owner_s_limit_lands_and_the_repeats_guard_counts_over_the_owner_s_window`
#    (refused within the window, admitted after it).
";

/// The kit's `JUnit` report, which says why it skipped each case it skipped.
const JUNIT: &str = "kit/reports/junitreport.xml";

/// What the words of a run with no result begin with.
pub const NO_RESULT_SAID: &str = "the run has no result:";

/// The kit's report, as the run leaves it.
const REPORT: &str = "kit/reports/compatibility.json";

#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the command's one output, and its note on standard error"
)]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut out = io::stdout();
    let came = match words.as_slice() {
        ["serve", munus] => run::serve(Path::new(munus)),
        ["run", repo, folder, file] => judged((repo, folder, file), None, Writing::Hold, &mut out),
        ["write", repo, folder, file] => judged((repo, folder, file), None, Writing::File, &mut out),
        ["run", repo, folder, file, "--munus", munus] => {
            judged((repo, folder, file), Some(munus), Writing::Hold, &mut out)
        }
        ["read", folder, file] => held(folder, file, Writing::Hold, &mut out),
        ["read", folder, file, "--write"] => held(folder, file, Writing::File, &mut out),
        _ => Err("usage: a2a-kit run|write <repo> <folder> <file> | run <repo> <folder> <file> --munus <program> | serve <munus> | read <folder> <file> [--write]".to_owned()),
    };
    match came {
        Ok(()) => ExitCode::SUCCESS,
        Err(words) => {
            let _ = writeln!(io::stderr(), "a2a-kit: {words}");
            ExitCode::FAILURE
        }
    }
}

/// What a run does with the result's file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Writing {
    /// Holds the result to it.
    Hold,
    /// Writes it from the result.
    File,
}

/// Runs the kit, then holds or writes its result as `write` says.
fn judged(
    (repo, folder, file): (&str, &str, &str),
    munus: Option<&str>,
    write: Writing,
    out: &mut dyn io::Write,
) -> Result<(), String> {
    run::run(Path::new(repo), Path::new(folder), munus.map(Path::new))?;
    held(folder, file, write, out)
}

/// Reads the report in `folder`, prints its table, and holds it to `file`, or writes it there.
fn held(folder: &str, file: &str, write: Writing, out: &mut dyn io::Write) -> Result<(), String> {
    let report = std::fs::read(Path::new(folder).join(REPORT))
        .map_err(|error| format!("the kit wrote no report: {error}"))?;
    let report = serde_json::from_slice(&report).map_err(|error| error.to_string())?;
    let junit = std::fs::read_to_string(Path::new(folder).join(JUNIT)).unwrap_or_default();
    let result = result::read(&report, &result::skips::read(&junit))?;
    let printed = writeln!(
        out,
        "a2a-kit: kit a2a-tck {} (sha256:{}), bindings JSON-RPC and HTTP+JSON",
        run::COMMIT,
        run::DIGEST
    )
    .and_then(|()| write!(out, "{}", result::table(&result)))
    .and_then(|()| writeln!(out, "result: {}", result::counted(&result)));
    printed.map_err(|error| error.to_string())?;
    // A case skipped for a reason of the kit's own leaves the run with no result: not a word,
    // and no fault of munus. It is run again; the file is never written from such a run.
    let unknown: Vec<String> = result
        .iter()
        .flat_map(|(id, words)| {
            (result::BINDINGS.iter().zip(words))
                .filter(|(_, word)| word.word == result::NO_RESULT)
                .map(move |((_, binding), word)| format!("{id} on {binding}: {}", word.reason))
        })
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "{NO_RESULT_SAID} the kit skipped {} case(s) for a reason that is neither the card's nor a known one: {}. Run it again; `--write` writes no file from such a run",
            unknown.len(),
            unknown.join("; ")
        ));
    }
    let failed = result::failures(&result);
    if !failed.is_empty() {
        return Err(format!("{} failed: {}", failed.len(), failed.join("; ")));
    }
    let written = result::written(&result, HEADER)?;
    if write == Writing::File {
        std::fs::write(file, &written).map_err(|error| error.to_string())?;
        // The page's sentence, which a test holds to the file: the one to put under Conformance.
        writeln!(out, "docs/a2a.md says: {}", result::claim(&written)?)
            .map_err(|error| error.to_string())?;
        return Ok(());
    }
    // The run's file and the committed one are held whole, byte for byte.
    let committed = std::fs::read_to_string(file).unwrap_or_default();
    let apart = result::differs(&written, &committed);
    if apart.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the run's result is not `{file}`, {} line(s) apart: {}. Where the change is meant, `cargo xtask a2a-kit --write` writes it, and its diff is judged in review",
            apart.len(),
            apart
                .iter()
                .take(40)
                .cloned()
                .collect::<Vec<_>>()
                .join(" | ")
        ))
    }
}
