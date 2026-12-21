// SPDX-License-Identifier: Apache-2.0
//! The list of the four Docker Hub images whose copies CI pulls,
//! `.github/ci-images.txt`: each row an upstream by tag and by digest, and
//! its copy's name in the project's own namespace; and each of the four
//! references to them that the tree holds, read where each is written, a
//! row's copy at that row's tag and digest, never an upstream, so that no
//! version of the four moves without its row and nothing in CI pulls from
//! the upstreams. The other images CI pulls, which the list's header names,
//! are not copied, and no test here reads them.

use xtask::ci::shape::findings;
use xtask::release::workflows::publish_only_in_the_release;

/// The list, as committed.
const LIST: &str = include_str!("../../../../.github/ci-images.txt");

/// The workflow that copies the list's images, as committed.
const COPIES: &str = include_str!("../../../../.github/workflows/ci-images.yml");

/// Where a copy lives: the project's own namespace on GitHub's registry.
const NAMESPACE: &str = "ghcr.io/multistable/munus-ci/";

/// The tree's four references to the Docker Hub images that CI pulls, each
/// with where it is written.
fn references() -> Vec<(&'static str, String)> {
    let builder = include_str!("../../../a2a-kit/src/run.rs");
    let manifest = include_str!("../../Cargo.toml");
    let postgres = include_str!("../../src/stages/nextest/postgres.rs");
    let release = include_str!("../../../../.github/workflows/release.yml");
    let packaging = include_str!("../../../../packaging/release.toml");
    let quoted = |text: &str, start: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(start))
            .map_or_default(|rest| rest.split('"').nth(1).unwrap_or_default().to_owned())
    };
    let alpine = release
        .lines()
        .find_map(|line| line.trim().strip_prefix("ALPINE: "))
        .unwrap_or_default()
        .to_owned();
    vec![
        (
            "`BUILDER` of tools/a2a-kit/src/run.rs",
            quoted(builder, "pub const BUILDER: &str ="),
        ),
        (
            "Postgres's repository in tools/xtask/src/stages/nextest/postgres.rs and its pin in tools/xtask/Cargo.toml",
            format!(
                "{}:{}",
                quoted(postgres, "repository:"),
                quoted(manifest, "postgres =")
            ),
        ),
        ("`ALPINE` of .github/workflows/release.yml", alpine),
        (
            "`buildkit` of packaging/release.toml",
            quoted(packaging, "buildkit ="),
        ),
    ]
}

/// The list's rows, each its upstream and its copy, comments and blank
/// lines left out.
fn rows() -> Vec<Vec<&'static str>> {
    LIST.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split(' ').collect())
        .collect()
}

/// Why `row` is not as the list states a row, if it is not: an upstream by
/// `<registry>/<path>:<tag>@sha256:<64 hex>`, then a copy whose name is the
/// namespace and the upstream's path's tail.
fn misread(row: &[&str]) -> Option<String> {
    let [from, copy] = row else {
        return Some(format!("{row:?} is not two words"));
    };
    let Some((tagged, digest)) = from.split_once("@sha256:") else {
        return Some(format!("`{from}` names no digest"));
    };
    if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Some(format!("`{from}` names no digest of 64 hex digits"));
    }
    let Some((repository, tag)) = tagged.rsplit_once(':') else {
        return Some(format!("`{from}` names no tag"));
    };
    if tag.is_empty() || tag.contains('/') {
        return Some(format!("`{from}` names no tag"));
    }
    let Some(path) = copy.strip_prefix(NAMESPACE) else {
        return Some(format!("`{copy}` is not in `{NAMESPACE}`"));
    };
    if path.is_empty() || !repository.ends_with(&format!("/{path}")) {
        return Some(format!("`{copy}` is not named by `{repository}`'s path"));
    }
    None
}

/// The reference to `row`'s copy, at the row's tag and digest, which the
/// tree names: `<copy>:<tag>@sha256:<digest>`.
fn pinned(row: &[&str]) -> Option<String> {
    let [from, copy] = row else {
        return None;
    };
    let (tagged, digest) = from.split_once('@')?;
    let tag = tagged.rsplit_once(':')?.1;
    Some(format!("{copy}:{tag}@{digest}"))
}

/// Why `reference` is not a copy of one of `rows` at that row's tag and
/// digest, if it is not: it names a row's upstream, it names a copy at a
/// tag and digest that no row of it names, or it names no copy at all.
fn unpinned(reference: &str, rows: &[Vec<&str>]) -> Option<String> {
    let copies: Vec<String> = rows.iter().filter_map(|row| pinned(row)).collect();
    if copies.iter().any(|copy| copy == reference) {
        return None;
    }
    let upstream = rows.iter().find(|row| row.first() == Some(&reference));
    if let Some(copy) = upstream.and_then(|row| pinned(row)) {
        return Some(format!(
            "`{reference}` is the upstream of a row, which CI no longer pulls: name its copy, `{copy}`"
        ));
    }
    let named = reference.split(['@', ':']).next().unwrap_or_default();
    if rows.iter().any(|row| row.get(1) == Some(&named)) {
        return Some(format!(
            "`{reference}` names the copy `{named}` at a tag and digest that no row of it names: add the row first"
        ));
    }
    Some(format!("`{reference}` names no copy of the list"))
}

/// Each row of the list is an upstream by tag and digest and its copy's
/// name, and each of the tree's four references to the Docker Hub images
/// that CI pulls is a row's copy at that row's tag and digest.
///
/// Scenario: `.github/ci-images.txt` as committed, and the four references
/// that the tree holds: the builder of `a2a-kit`, Postgres of the stage
/// `nextest`, Alpine of the release's musl jobs, and the release's `buildkit`.
///
/// Expected behavior:
/// - the list has rows, and every row is two words: an upstream by
///   `<registry>/<path>:<tag>@sha256:<64 hex>`, and a copy named
///   `ghcr.io/multistable/munus-ci/` and the upstream's path's tail;
/// - no two rows name one copy at one digest;
/// - each reference is, whole, a row's copy at the row's tag and digest.
#[test]
fn each_row_names_its_upstream_by_digest_and_each_reference_is_a_row_s_copy() {
    let rows = rows();
    let mut copies: Vec<String> = rows
        .iter()
        .filter_map(|row| {
            let digest = row.first()?.split_once('@')?.1;
            Some(format!("{}@{digest}", row.get(1)?))
        })
        .collect();
    copies.sort();
    copies.dedup();

    assert_ne!(rows, Vec::<Vec<&str>>::new());
    for row in &rows {
        assert_eq!(misread(row), None);
    }
    assert_eq!(copies.len(), rows.len());
    for (place, reference) in references() {
        assert_eq!(unpinned(&reference, &rows), None, "{place}");
    }
}

/// The check of a reference refuses one that names an upstream of the list,
/// and one that names a copy at a digest or a tag no row of it names, each
/// with its reason, and lets a row's copy pass.
///
/// Scenario: a list of one row, Alpine's upstream on Amazon's mirror and its
/// copy; and five references: the copy at the row's tag and digest; the
/// row's upstream; the copy at another digest; the copy at another tag; and
/// the project's own image.
///
/// Expected behavior:
/// - the copy at the row's tag and digest passes;
/// - each other is refused, exactly so: the upstream, with the copy to name
///   instead; the copy at another digest and at another tag, each with the
///   row to add first; the project's own image, as no copy of the list.
#[test]
fn the_check_of_a_reference_refuses_an_upstream_and_a_copy_no_row_names() {
    let digest = format!("sha256:{}", "a".repeat(64));
    let upstream = format!("public.ecr.aws/docker/library/alpine:3.24@{digest}");
    let copy = "ghcr.io/multistable/munus-ci/library/alpine";
    let rows = vec![vec![upstream.as_str(), copy]];
    let pinned = format!("{copy}:3.24@{digest}");
    let other_digest = format!("{copy}:3.24@sha256:{}", "b".repeat(64));
    let other_tag = format!("{copy}:3.25@{digest}");
    let own = format!("ghcr.io/multistable/munus:0.1.0@{digest}");

    assert_eq!(unpinned(&pinned, &rows), None);
    assert_eq!(
        unpinned(&upstream, &rows),
        Some(format!(
            "`{upstream}` is the upstream of a row, which CI no longer pulls: name its copy, `{pinned}`"
        ))
    );
    for reference in [&other_digest, &other_tag] {
        assert_eq!(
            unpinned(reference, &rows),
            Some(format!(
                "`{reference}` names the copy `{copy}` at a tag and digest that no row of it names: add the row first"
            ))
        );
    }
    assert_eq!(
        unpinned(&own, &rows),
        Some(format!("`{own}` names no copy of the list"))
    );
}

/// The list's own check refuses each row that is not as the list states one,
/// with its reason.
///
/// Scenario: a row of the list's shape, broken one way at a time: its
/// upstream with no digest; its copy outside the namespace, as the
/// project's own image, `ghcr.io/multistable/munus`; a third word; and a
/// digest of 63 hex digits.
///
/// Expected behavior:
/// - each is refused, exactly so: no digest; not in the namespace; not two
///   words; no digest of 64 hex digits.
#[test]
fn the_list_s_check_refuses_each_row_that_is_not_as_the_list_states_one() {
    let tagged = "public.ecr.aws/docker/library/alpine:3.24";
    let from = format!("{tagged}@sha256:{}", "a".repeat(64));
    let short = format!("{tagged}@sha256:{}", "a".repeat(63));
    let copy = "ghcr.io/multistable/munus-ci/library/alpine";
    let cases = [
        (vec![tagged, copy], format!("`{tagged}` names no digest")),
        (
            vec![from.as_str(), "ghcr.io/multistable/munus"],
            format!("`ghcr.io/multistable/munus` is not in `{NAMESPACE}`"),
        ),
        (
            vec![from.as_str(), copy, "more"],
            format!("[\"{from}\", \"{copy}\", \"more\"] is not two words"),
        ),
        (
            vec![short.as_str(), copy],
            format!("`{short}` names no digest of 64 hex digits"),
        ),
    ];

    for (row, refused) in cases {
        assert_eq!(misread(&row), Some(refused));
    }
}

/// The workflow that copies the list's images holds its shape, and the
/// release's stage admits its job's grant to write packages.
///
/// Scenario: `.github/workflows/ci-images.yml` as committed.
///
/// Expected behavior:
/// - the shape gives no finding;
/// - the release's stage, which holds every workflow's grants, gives no
///   finding.
#[test]
fn the_workflow_that_copies_ci_s_images_holds_its_shape_and_its_grants() {
    let path = ".github/workflows/ci-images.yml";

    assert_eq!(findings(path, COPIES), Vec::new());
    assert_eq!(
        publish_only_in_the_release(&[(path.to_owned(), COPIES.to_owned())]),
        Vec::new()
    );
}
