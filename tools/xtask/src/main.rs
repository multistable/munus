// SPDX-License-Identifier: Apache-2.0
//! Runs `cargo xtask <command>` on the machine itself.

use std::io;
use std::process::ExitCode;

use xtask::system::OsSystem;

#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the command's one output, and its notes on standard error"
)]
fn main() -> ExitCode {
    // An argument that is not Unicode is read with replacement characters,
    // so that it is refused as a word the command does not take.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let exit = xtask::run(
        &args,
        &OsSystem::default(),
        &mut io::stdout(),
        &mut io::stderr(),
    );
    ExitCode::from(exit.code())
}
