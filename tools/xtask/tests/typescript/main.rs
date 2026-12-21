// SPDX-License-Identifier: Apache-2.0
//! The suite of a TypeScript member under `sdk/`, end to end through `xtask::run`, over the fake
//! machine of `verify`'s tests: which change runs it (`chosen`), and its run, read back from the
//! report Node writes (`run`). Each report here is what Node 26.15.1 wrote for a scratch project,
//! its folder written as the fake tree's `/r/sdk/typescript`.

#[expect(
    dead_code,
    reason = "the fake machine serves several test binaries, and this one uses a part of it"
)]
#[path = "../verify/fake.rs"]
mod fake;

mod chosen;
mod run;

use fake::{Fake, exits};

/// The member's manifest, which is all the fake tree holds of the member.
const MANIFEST: &str = "/r/sdk/typescript/package.json";

/// cargo's message for the program in the build of the workspace's tests, cut to the fields the
/// stage reads.
const PROGRAM: &str = r#"{"reason":"compiler-artifact","target":{"name":"munus","kind":["bin"]},"profile":{"test":false},"executable":"/r/target/debug/munus"}
"#;

/// The fake tree in git with `tracked` changed, as git writes it, the member when `member`, and
/// the program built.
fn tree(tracked: &str, member: bool) -> Fake {
    let fake = Fake::clean()
        .in_git(tracked, "")
        .answering("--no-run --workspace --message-format json", exits(0, PROGRAM));
    if member {
        fake.with_file(MANIFEST, "{}\n")
    } else {
        fake
    }
}
