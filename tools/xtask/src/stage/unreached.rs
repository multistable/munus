// SPDX-License-Identifier: Apache-2.0
//! What tells that a check could not reach its far side, a package index or
//! a registry, from a tool that failed: a closed list of the words that a
//! program prints there and nowhere else (`LISTED`), and for pnpm its own
//! codes, which [`crate::stages::pnpm`] reads. It fails closed: a tool that
//! ends in any other way failed.
//!
//! No exit tells the two apart, since `uvx` ends with 1 there and `reuse`
//! ends with 1 at a finding. The words can be those of a fault of the change
//! too, where it names what no far side holds, such as a version that does
//! not exist: offline, no program can tell the two. So a run with such a
//! check is never clean, and CI, which has its network, judges it.

use crate::finding::ToolFailure;
use crate::system::{Invocation, Output};

/// What to do where a check needs the network that it did not have.
pub const AGAIN: &str = "Run `cargo xtask verify --fast` again with the network";

/// What to do where a crate is not on the machine: cargo's checks are always
/// told to work offline, so the network alone does not give it to them.
const FETCH: &str =
    "Run `cargo fetch --locked` with the network, then `cargo xtask verify --fast` again";

/// Cargo's words where a crate that the lockfile names is not on the machine.
const CARGO: &str = "attempting to make an HTTP request, but --offline was specified";

/// Holds one entry of the list.
struct Listed {
    /// The tool, by the name its stage gives it.
    tool: &'static str,
    /// The words, each of which it prints on standard error.
    words: &'static [&'static str],
    /// What to do.
    fix: &'static str,
}

/// Every tool that says so, and its words: uv's where it runs under its
/// offline switch, which no stage gives it, and where no connection is made,
/// and cargo's in the two checks that ask it for every crate of the lockfile,
/// another platform's too.
const LISTED: [Listed; 4] = [
    Listed {
        tool: "reuse",
        words: &["Packages were unavailable because the network was disabled"],
        fix: AGAIN,
    },
    Listed {
        tool: "reuse",
        words: &["Failed to fetch", "client error (Connect)"],
        fix: AGAIN,
    },
    Listed {
        tool: "cargo-deny",
        words: &[CARGO],
        fix: FETCH,
    },
    Listed {
        tool: "cargo-shear",
        words: &[CARGO],
        fix: FETCH,
    },
];

/// Returns the check that ran `tool` as one that could not reach its far
/// side, where `output` holds all the words of an entry of the list; `None`
/// where it failed.
#[must_use]
pub fn read(tool: &str, invocation: &Invocation, output: &Output) -> Option<ToolFailure> {
    let listed = LISTED.iter().find(|listed| {
        listed.tool == tool
            && listed
                .words
                .iter()
                .all(|words| output.stderr.contains(words))
    })?;
    Some(said(tool, invocation, listed.words, listed.fix))
}

/// Returns `check` as one that could not reach its far side, since the
/// program of `invocation` says `words`, with `fix` as what to do.
#[must_use]
pub fn said(check: &str, invocation: &Invocation, words: &[&str], fix: &str) -> ToolFailure {
    let words: Vec<String> = words.iter().map(|words| format!("\"{words}\"")).collect();
    ToolFailure::unreached(
        check,
        &format!(
            "`{}` says {}. Nothing it checks was judged",
            invocation.shown(),
            words.join(" and ")
        ),
        fix,
    )
}
