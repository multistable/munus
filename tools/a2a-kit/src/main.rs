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
//!
//! It exits 0 where the run is clean, 1 with a finding, and 2 where a tool failed or the run has no
//! result; its last line then says what happened and the fix (`ending`).

mod agent;
mod ending;
mod result;
mod run;
mod shim;

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use ending::Ending;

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
        ["write", repo, folder, file] => {
            judged((repo, folder, file), None, Writing::File, &mut out)
        }
        ["run", repo, folder, file, "--munus", munus] => {
            judged((repo, folder, file), Some(munus), Writing::Hold, &mut out)
        }
        ["read", folder, file] => held(folder, file, Writing::Hold, &mut out),
        ["read", folder, file, "--write"] => held(folder, file, Writing::File, &mut out),
        _ => Err(Ending::Usage),
    };
    match came {
        Ok(()) => ExitCode::SUCCESS,
        Err(ending) => {
            let _ = writeln!(io::stderr(), "{ending}");
            ExitCode::from(ending.exit())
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

/// Runs the kit, then holds or writes its result as `write` says. An ending that slowness may
/// have caused names each call the shim cut.
fn judged(
    (repo, folder, file): (&str, &str, &str),
    munus: Option<&str>,
    write: Writing,
    out: &mut dyn io::Write,
) -> Result<(), Ending> {
    run::run(Path::new(repo), Path::new(folder), munus.map(Path::new))
        .and_then(|()| held(folder, file, write, out))
        .map_err(|ending| {
            let log = std::fs::read_to_string(Path::new(folder).join(run::LOG)).unwrap_or_default();
            ending.slowed(&shim::cuts(&log))
        })
}

/// Reads the report in `folder`, prints its table, and holds it to `file`, or writes it there.
fn held(folder: &str, file: &str, write: Writing, out: &mut dyn io::Write) -> Result<(), Ending> {
    let machine = |error: io::Error| Ending::Machine(error.to_string());
    let report = std::fs::read(Path::new(folder).join(REPORT))
        .map_err(|error| Ending::NoReport(error.to_string()))?;
    let report =
        serde_json::from_slice(&report).map_err(|error| Ending::NoReport(error.to_string()))?;
    let junit = std::fs::read_to_string(Path::new(folder).join(JUNIT)).unwrap_or_default();
    let result = result::read(&report, &result::skips::read(&junit)).map_err(Ending::NoReport)?;
    let printed = writeln!(
        out,
        "a2a-kit: kit a2a-tck {} (sha256:{}), bindings JSON-RPC and HTTP+JSON",
        run::COMMIT,
        run::DIGEST
    )
    .and_then(|()| write!(out, "{}", result::table(&result)))
    .and_then(|()| writeln!(out, "result: {}", result::counted(&result)));
    printed.map_err(machine)?;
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
        return Err(Ending::NoResult(format!(
            "the kit skipped {} case(s) for a reason that is neither the card's nor a known one, and no file is written from such a run: {}",
            unknown.len(),
            unknown.join("; ")
        )));
    }
    let failed = result::failures(&result);
    if !failed.is_empty() {
        return Err(Ending::Failed(failed));
    }
    let written = result::written(&result, HEADER).map_err(Ending::NoReport)?;
    if write == Writing::File {
        std::fs::write(file, &written).map_err(machine)?;
        // The page's sentence, which a test holds to the file: the one to put under Conformance.
        let claim = result::claim(&written).map_err(Ending::NoReport)?;
        return writeln!(out, "docs/a2a.md says: {claim}").map_err(machine);
    }
    // The run's file and the committed one are held whole, byte for byte.
    let committed = std::fs::read_to_string(file).unwrap_or_default();
    let apart = result::differs(&written, &committed);
    if apart.is_empty() {
        Ok(())
    } else {
        Err(Ending::Apart(file.to_owned(), apart))
    }
}
