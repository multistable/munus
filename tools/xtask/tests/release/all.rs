// SPDX-License-Identifier: Apache-2.0
//! The checks of a change against its base, under `verify --all` as CI runs
//! it: `--all` runs every stage over the whole workspace and keeps the change
//! against the base aside, and each check still reads that change.

use crate::fake::release::{
    release_internal, release_listing_at, release_manifests_at, release_version,
};
use crate::fake::{ROOT_MANIFEST, exits, run};
use crate::signers::{BASE, BASE_S, BOTH, SIGNERS, UNSIGNED, measured};
use crate::{line_of, release_internal_after, release_next_minor, tree};

/// `verify --all`, as CI runs it, judges a change to the signers as a plain
/// `verify` does: `--all` runs every stage over the whole workspace, and the
/// guard still reads the change against the base.
///
/// Scenario: `verify --all --base main` over a change to
/// `.github/allowed_signers` against a base whose file holds one key and that
/// holds `packaging/approval.py`; the base's script first refuses the change,
/// as one with no signature beside it, and then passes it, naming the signer.
///
/// Expected behavior:
/// - for the refused change, `verify` prints a finding that opens with
///   `[release] .github/allowed_signers:1` and holds
///   `not signed by a key that the base holds`, and its note on the stage
///   holds `held by the rule for merging`;
/// - for the signed change, it prints no finding that holds
///   `allowed_signers`;
/// - each time it ran the base's script from under the target directory.
#[test]
fn verify_all_judges_a_change_to_the_signers_against_the_base() {
    let refusing = measured(
        tree().answering(BASE_S, exits(1, UNSIGNED)),
        SIGNERS,
        BASE,
        BOTH,
    );
    let passing = measured(
        tree().answering(BASE_S, exits(0, "owner\n")),
        SIGNERS,
        BASE,
        BOTH,
    );

    let refused = run("verify --all --base main", &refusing);
    let signed = run("verify --all --base main", &passing);

    assert!(
        refused.out.iter().any(
            |line| line.starts_with("[release] .github/allowed_signers:1")
                && line.contains("not signed by a key that the base holds")
        ),
        "{:?}",
        refused.out
    );
    assert!(
        refused
            .err
            .iter()
            .any(|line| line.contains("held by the rule for merging")),
        "{:?}",
        refused.err
    );
    assert!(
        !signed
            .out
            .iter()
            .any(|line| line.contains("allowed_signers")),
        "{:?}",
        signed.out
    );
    for fake in [&refusing, &passing] {
        assert!(fake.ran(BASE_S));
    }
}

/// `verify --all`, as CI runs it, finds a bump that moves one number alone as
/// a plain `verify` does: `--all` runs every stage over the whole workspace,
/// and the check still reads the change against the base.
///
/// Scenario: `verify --all --base main` over the root manifest with each
/// quoted version equal to the program's moved to its next minor, the
/// internal crates' unmoved, and the producer's files and manifests moved
/// alike, against a base that holds the tree's own; then the same with the
/// internal crates moved by one too. Below, `<now>` and `<next>` stand for
/// the program's whole version before and after, and `<N>` for the internal
/// crates' whole version.
///
/// Expected behavior:
/// - the program alone gives a finding at the line of `Cargo.toml` that
///   opens with `version = `, whose message holds
///   ``from `<now>` to `<next>` and the internal crates' from `<N>` to `<N>` ``;
/// - both moved give no finding that holds `a release moves both`.
#[test]
fn verify_all_finds_a_bump_that_moves_one_number_alone() {
    let (now, n) = (release_version(), release_internal());
    let (next_n, next) = (release_internal_after(1), release_next_minor(""));
    let all = |internal: &str| {
        let manifest = (ROOT_MANIFEST.1)
            .replace(&format!("\"{now}\""), &format!("\"{next}\""))
            .replace(&format!("\"{n}\""), &format!("\"{internal}\""));
        let fake = tree()
            .with_file(ROOT_MANIFEST.0, &manifest)
            .answering(
                "package.py files",
                exits(0, &release_listing_at(&next, internal)),
            )
            .answering(
                "package.py manifests",
                exits(0, &release_manifests_at(&next)),
            )
            .in_git("M\0Cargo.toml\0", "")
            .answering("git ls-tree", exits(0, "Cargo.toml\0"))
            .answering("git show", exits(0, ROOT_MANIFEST.1));
        run("verify --all --base main", &fake).out
    };

    let alone = all(&n);
    let both = all(&next_n);

    let line = format!(
        "[release] Cargo.toml:{}: ",
        line_of(ROOT_MANIFEST.1, "version = ")
    );
    let moved = format!("from `{now}` to `{next}` and the internal crates' from `{n}` to `{n}`");
    assert!(
        alone
            .iter()
            .any(|found| found.starts_with(&line) && found.contains(&moved)),
        "{alone:?}"
    );
    assert!(
        !both
            .iter()
            .any(|found| found.contains("a release moves both")),
        "{both:?}"
    );
}
