// SPDX-License-Identifier: Apache-2.0
//! A change to who may approve a release, judged against the base's file by
//! the base's own script.

use xtask::context::Context;
use xtask::release::Release;
use xtask::stage::Stage;

use crate::fake::{Fake, exits};
use crate::tree;

/// The base's file of the cases: one key.
pub(crate) const BASE: &str = "owner ssh-ed25519 AAAA\n";

/// How the stage runs the base's script, written under the target
/// directory.
pub(crate) const BASE_S: &str = "/r/target/xtask/release/signers/approval.py signers";

/// How the stage would run the tree's script on the signers.
const TREE_S: &str = "packaging/approval.py signers";

/// The refusal of a change with no signature beside it.
pub(crate) const UNSIGNED: &str = "approval.py: the change to the signers file is refused: the signers file changed with no signature beside it.\n";

/// The paths a base with its script holds (`git ls-tree`).
pub(crate) const BOTH: &str = ".github/allowed_signers\0packaging/approval.py\0";

/// The change to the signers alone.
pub(crate) const SIGNERS: &str = "M\0.github/allowed_signers\0";

/// The stage's findings on `fake` with the change `tracked` against a base
/// whose signers file is `base` and that holds the paths `held`, its
/// `approval.py` the base's own; and the fake, for what it ran.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, which fails the test that calls it"
)]
fn judged(fake: Fake, tracked: &str, base: &str, held: &str) -> (Vec<String>, Fake) {
    let fake = measured(fake, tracked, base, held);
    let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
    context.change = xtask::changed::read(&fake, &context.root, &xtask::changed::Base::Default)
        .expect("the fake answers git");
    assert!(
        Release
            .detail(&context)
            .is_some_and(|note| note.contains("held by the rule for merging"))
    );
    let mut outcome = Release.run(&context, &fake);
    outcome.settle();
    let found = outcome.findings.iter().map(ToString::to_string).collect();
    (found, fake)
}

/// `fake` in a repository whose change against `main` is `tracked`, against
/// a base whose signers file is `base` and that holds the paths `held`, its
/// `approval.py` the base's own.
pub(crate) fn measured(fake: Fake, tracked: &str, base: &str, held: &str) -> Fake {
    fake.in_git(tracked, "")
        .answering("git ls-tree", exits(0, held))
        .answering("git show", exits(0, base))
        .answering(
            ":./packaging/approval.py",
            exits(0, "# the base's approval.py\n"),
        )
}

/// The stage finds a change to the signers that the base's script refuses,
/// and nothing in one it passes, and it runs the base's script, never the
/// tree's.
///
/// Scenario: a change to `.github/allowed_signers` against a base whose file
/// holds one key and that holds `packaging/approval.py`; the base's script,
/// run from under the target directory, first refuses the change, as one
/// with no signature beside it, and then passes it, naming the signer.
///
/// Expected behavior:
/// - each time, the stage gives a note, and the note holds
///   `held by the rule for merging`;
/// - for the refused change, some finding opens with
///   `[release] .github/allowed_signers:1` and holds
///   `not signed by a key that the base holds` and `no signature beside it`;
/// - for the passed change, no finding holds `allowed_signers`;
/// - each time the stage read the base's `packaging/approval.py` and ran it
///   from under the target directory, and never ran the tree's.
#[test]
fn a_change_to_the_signers_is_judged_against_the_base_s_file() {
    let (refused, refusing) = judged(
        tree().answering(BASE_S, exits(1, UNSIGNED)),
        SIGNERS,
        BASE,
        BOTH,
    );
    let (signed, passing) = judged(
        tree().answering(BASE_S, exits(0, "owner\n")),
        SIGNERS,
        BASE,
        BOTH,
    );

    assert!(
        refused.iter().any(
            |line| line.starts_with("[release] .github/allowed_signers:1")
                && line.contains("not signed by a key that the base holds")
                && line.contains("no signature beside it")
        ),
        "{refused:?}"
    );
    assert!(
        !signed.iter().any(|line| line.contains("allowed_signers")),
        "{signed:?}"
    );
    for fake in [&refusing, &passing] {
        assert!(fake.ran(":./packaging/approval.py"));
        assert!(fake.ran(BASE_S));
        assert!(!fake.ran(TREE_S));
    }
}

/// A signer added with no signature, in a change that also rewrites the
/// tree's script to check the line's form alone and loosens its case, is
/// refused: the base's script judges it.
///
/// Scenario: one change to `.github/allowed_signers` (a well-formed line for
/// a new login, no `.sig`), `packaging/approval.py` (its `signers` command
/// checking the form alone, so that the tree's script would pass the change)
/// and `packaging/approval_cases.py`; the base's file holds one key, and the
/// base's script refuses a change with no signature.
///
/// Expected behavior:
/// - some finding opens with `[release] .github/allowed_signers:1` and holds
///   `no signature beside it`;
/// - the tree's script was never asked about the signers.
#[test]
fn a_signer_added_with_the_tree_s_script_rewritten_is_refused_by_the_base_s() {
    let planted = tree()
        .with_file(
            "/r/.github/allowed_signers",
            "owner ssh-ed25519 AAAA\nnewcomer ssh-ed25519 BBBB\n",
        )
        .answering(TREE_S, exits(0, "the form holds\n"))
        .answering(BASE_S, exits(1, UNSIGNED));
    let three =
        "M\0.github/allowed_signers\0M\0packaging/approval.py\0M\0packaging/approval_cases.py\0";

    let (found, fake) = judged(planted, three, BASE, BOTH);

    assert!(
        found.iter().any(
            |line| line.starts_with("[release] .github/allowed_signers:1")
                && line.contains("no signature beside it")
        ),
        "{found:?}"
    );
    assert!(!fake.ran(TREE_S));
}

/// A base whose file holds a key and that holds no script to judge with is a
/// finding; a base whose file holds no key runs no script.
///
/// Scenario: a change to `.github/allowed_signers`; first against a base
/// whose file holds one key and that holds no `packaging/approval.py`; then
/// against a base whose file holds a comment alone.
///
/// Expected behavior:
/// - the first gives a finding at `[release] .github/allowed_signers:1` that
///   holds `has no judge`, and runs no script on the signers;
/// - the second gives no finding that holds `allowed_signers`, and runs no
///   script on the signers.
#[test]
fn a_base_without_its_script_is_a_finding_and_one_without_a_key_runs_none() {
    let (without, lacking) = judged(tree(), SIGNERS, BASE, ".github/allowed_signers\0");
    let (empty, keyless) = judged(tree(), SIGNERS, "# no key yet\n", BOTH);

    assert!(
        without.iter().any(
            |line| line.starts_with("[release] .github/allowed_signers:1")
                && line.contains("has no judge")
        ),
        "{without:?}"
    );
    assert!(
        !empty.iter().any(|line| line.contains("allowed_signers")),
        "{empty:?}"
    );
    for fake in [&lacking, &keyless] {
        assert!(!fake.ran("approval.py signers"));
    }
}
