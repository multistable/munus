// SPDX-License-Identifier: Apache-2.0
//! Which change runs a TypeScript member's suite, `sdk/typescript`: one under its own folder or
//! under `crates/`, as a Python client's suite is run, and no other; and none runs in a tree where
//! no folder under `sdk/` holds a `package.json`.

use crate::fake::run;
use crate::{Member, tree};

/// Returns whether Node's test runner ran for a change of the one path `tracked`, as git writes
/// it, in the fake tree, `member` held or not.
fn tested(tracked: &str, member: Member) -> bool {
    let fake = tree(tracked, member);
    run("verify --tests", &fake);
    fake.ran("node --test")
}

/// The member's suite runs for its own folder and for `crates/`, not for the portal, and no suite
/// runs in a tree with no member.
///
/// Scenario: in git, a change of one path, which is what varies: a file of the wire under
/// `crates/`, the portal's `site/package.json`, or a file of the member `sdk/typescript`; once in
/// a tree whose `sdk/typescript` holds a `package.json`, once in a tree with none under `sdk/`.
///
/// Expected behavior:
/// - with the member, Node's test runner runs for the wire's file and the member's, and not for
///   the portal's;
/// - without it, Node's test runner runs for none of them.
#[test]
fn the_member_s_suite_runs_for_its_folder_and_the_crates_and_none_runs_without_a_member() {
    let changes = [
        "M\0crates/wire/src/lib.rs\0",
        "M\0site/package.json\0",
        "M\0sdk/typescript/src/index.ts\0",
    ];

    let with: Vec<bool> = changes
        .iter()
        .map(|path| tested(path, Member::Held))
        .collect();
    let without: Vec<bool> = changes
        .iter()
        .map(|path| tested(path, Member::Absent))
        .collect();

    assert_eq!(with, [true, false, true]);
    assert_eq!(without, [false, false, false]);
}
