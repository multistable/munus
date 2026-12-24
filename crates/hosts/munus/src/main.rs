// SPDX-License-Identifier: Apache-2.0
//! The program `munus`: it composes the command tree with the process's line, variables and clock, and holds no logic.
//!
//! What serves a start of `serve` is composed here too, in `serve`, since only a program imports
//! the store, the machine and the API together; the command tree is given it as a value.

mod serve;

use std::process::ExitCode;

/// The release of this program, as its build states it: the one place it is read.
const RELEASE: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    cli::main(
        RELEASE,
        std::env::args_os().skip(1),
        |name| std::env::var_os(name),
        &cli::SystemClock,
        &serve::Composed,
        &a2a::front::Fronts,
    )
}
