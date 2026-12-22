// SPDX-License-Identifier: Apache-2.0
//! A TypeScript member under `sdk/`, end to end through `xtask::run`, over the fake machine of
//! `verify`'s tests: which change runs its suite (`chosen`), the suite's run, read back from the
//! report Node writes (`run`), what ran that the source holds no test of (`unread`), a case timed
//! again alone (`again`), a run that does not end (`hung`), the member's install (`install`), and
//! its compiler, linter and formatter (`lint`). Each report here is what the tool wrote for a
//! scratch project, its folder written as the fake tree's `/r/sdk/typescript`.

#[expect(
    dead_code,
    reason = "the fake machine serves several test binaries, and this one uses a part of it"
)]
#[path = "../verify/fake.rs"]
mod fake;

mod again;
mod chosen;
mod hung;
mod install;
mod lint;
mod run;
mod unread;

use fake::{Fake, exits};

/// The member's manifest.
const MANIFEST: &str = "/r/sdk/typescript/package.json";

/// The member's tools that its install links, each at `node_modules/.bin/<tool>`.
const LINKED: [&str; 4] = ["tsc", "oxlint", "tsgolint", "prettier"];

/// cargo's message for the program in the build of the workspace's tests, cut to the fields the
/// stage reads.
const PROGRAM: &str = r#"{"reason":"compiler-artifact","target":{"name":"munus","kind":["bin"]},"profile":{"test":false},"executable":"/r/target/debug/munus"}
"#;

/// Whether the fake tree holds the member `sdk/typescript`.
#[derive(Clone, Copy, Debug)]
enum Member {
    /// The tree holds it: its `package.json`, and the link of each of its tools that its install
    /// makes.
    Held,
    /// The tree holds it, and its install linked each of its tools but the one named.
    Unlinked(&'static str),
    /// No folder under `sdk/` holds a `package.json`.
    Absent,
}

/// The fake tree in git with `tracked` changed, as git writes it, `member` held or not, and the
/// program built.
fn tree(tracked: &str, member: Member) -> Fake {
    let fake = Fake::clean().in_git(tracked, "").answering(
        "--no-run --workspace --message-format json",
        exits(0, PROGRAM),
    );
    let linked = |fake: Fake, missing: Option<&str>| {
        (LINKED.iter())
            .filter(|tool| Some(**tool) != missing)
            .fold(fake.with_file(MANIFEST, "{}\n"), |fake, tool| {
                fake.with_file(&format!("/r/sdk/typescript/node_modules/.bin/{tool}"), "")
            })
    };
    match member {
        Member::Held => linked(fake, None),
        Member::Unlinked(tool) => linked(fake, Some(tool)),
        Member::Absent => fake,
    }
}
