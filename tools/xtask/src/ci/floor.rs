// SPDX-License-Identifier: Apache-2.0
//! `ci floor`: the TypeScript client's suite on the oldest Node it promises, the pin `node-floor`,
//! as CI's job `verify` runs it after `verify`, on the Node that `actions/setup-node` installed at
//! that pin.
//!
//! The command runs the stage of [`MEMBER`] alone, whatever the change, on the Node that `node`
//! names, but for `--test-forbid-only`, which Node 22 does not know, and refuses any other Node than the pin's before it runs anything ([`refused`]): it names
//! no other Node, so that the leg holds the very version the package's `engines.node` promises,
//! `>=` the pin (`doctor`). The suite on the Node of the pin `node` is `verify`'s.

use crate::context::Context;
use crate::doctor::pins::FLOOR;
use crate::doctor::{Pinned, line_of, version};
use crate::finding::{Outcome, ToolFailure};
use crate::system::System;

/// The member whose suite runs on the floor: the one published project of Node's.
pub const MEMBER: &str = "sdk/typescript";

/// The table of the tool's manifest that holds the pins.
const PINS: &str = "[package.metadata.pins]";

/// Why the suite cannot run on the floor here: the pin is not stated, `node` does not start or
/// names no version, or it names another version than the pin; none where it is the pin's.
#[must_use]
pub fn refused(context: &Context, system: &dyn System) -> Option<Outcome> {
    let manifest = context.manifest();
    let Some(pin) = context.pin(FLOOR) else {
        return Some(failed(
            &format!("`{manifest}` states no pin `{FLOOR}` in `{PINS}`."),
            &format!(
                "State the oldest Node the TypeScript client runs on as `{FLOOR}` in `{PINS}` of `{manifest}`."
            ),
        ));
    };
    let tool = Pinned::NodeFloor;
    let invocation = tool.asks(context, system, pin);
    let output = match system.run(&invocation) {
        Ok(output) => output,
        Err(error) => {
            return Some(failed(
                &error.sentence(&invocation.program),
                &tool.install(pin),
            ));
        }
    };
    let Some(found) = output
        .succeeded()
        .then(|| version(&output.stdout))
        .flatten()
    else {
        return Some(failed(
            &format!(
                "`{}` reported no version. It printed: {}",
                invocation.shown(),
                output.last_words()
            ),
            &tool.install(pin),
        ));
    };
    if found == pin {
        return None;
    }
    let text = system
        .read(&context.root.join(&manifest))
        .unwrap_or_default();
    let line = line_of(&text, PINS, Some(FLOOR));
    Some(failed(
        &format!(
            "`cargo xtask ci floor` runs the suite of `{MEMBER}` on Node {pin}, the pin `{FLOOR}` at `{manifest}:{line}`, and `{}` reports {found}.",
            invocation.shown()
        ),
        &format!(
            "Put Node {pin} first on `PATH`, as CI's job `verify` does with `actions/setup-node` at the pin `cargo xtask ci pins` prints, and run `cargo xtask ci floor` again. The suite on another Node is `cargo xtask verify`'s."
        ),
    ))
}

/// The refusal of `ci floor`, saying `message` and what to do, `fix`.
fn failed(message: &str, fix: &str) -> Outcome {
    Outcome::failed(ToolFailure::new("node", message, fix))
}
