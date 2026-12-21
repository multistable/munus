// SPDX-License-Identifier: Apache-2.0
//! The list of the four Docker Hub images whose copies CI pulls,
//! `.github/ci-images.txt`: each row an upstream by tag and by digest, and
//! its copy's name in the project's own namespace; each reference to them
//! that the tree holds, read where the code that pulls it reads it, a row's
//! copy at that row's tag and digest; and no tracked file but the list naming
//! a row's upstream, so that no version of the four moves without its row
//! and nothing in CI pulls from the upstreams. The other images CI pulls,
//! which the list's header names, are not copied, and no test here reads
//! them.

use xtask::change::changed::tracked;
use xtask::ci::shape::findings;
use xtask::context::Context;
use xtask::release::workflows::publish_only_in_the_release;
use xtask::stages::nextest::containers::image;
use xtask::stages::nextest::postgres::POSTGRES;
use xtask::system::OsSystem;

/// The list, as committed.
const LIST: &str = include_str!("../../../../.github/ci-images.txt");

/// The list's path, from the repository's root.
const LISTED: &str = ".github/ci-images.txt";

/// The workflow that copies the list's images, as committed.
const COPIES: &str = include_str!("../../../../.github/workflows/ci-images.yml");

/// The kit's runner, which declares the builder.
const KIT: &str = include_str!("../../../a2a-kit/src/run.rs");

/// The release's workflow, whose musl jobs run Alpine.
const RELEASE: &str = include_str!("../../../../.github/workflows/release.yml");

/// The release's table, which pins the image `buildkit`.
const PACKAGING: &str = include_str!("../../../../packaging/release.toml");

/// Where a copy lives: the project's own namespace on GitHub's registry.
const NAMESPACE: &str = "ghcr.io/multistable/munus-ci/";

/// The line of the list's header that shows its `docker tag` command at work,
/// before the command.
const WORKED: &str = "#     docker tag ";

/// A row of the list, read as its parts.
struct Row {
    /// The upstream's name, with no tag or digest.
    upstream: String,
    /// The upstream's tag.
    tag: String,
    /// The upstream's digest, `sha256:` and its hex digits.
    digest: String,
    /// The copy's name.
    copy: String,
}

impl Row {
    /// Returns the reference to the copy that the tree names: the copy at the
    /// row's tag and digest.
    fn pinned(&self) -> String {
        format!("{}:{}@{}", self.copy, self.tag, self.digest)
    }
}

/// Returns `reference` read as its parts: its name, then its tag and its
/// digest where it names them.
fn parts(reference: &str) -> (&str, Option<&str>, Option<&str>) {
    let (named, digest) = match reference.split_once('@') {
        Some((named, digest)) => (named, Some(digest)),
        None => (reference, None),
    };
    let tagged = named
        .rsplit('/')
        .next()
        .is_some_and(|last| last.contains(':'));
    match named.rsplit_once(':').filter(|_| tagged) {
        Some((name, tag)) => (name, Some(tag), digest),
        None => (named, None, digest),
    }
}

/// The list's rows, each its words, comments and blank lines left out.
fn rows() -> Vec<Vec<&'static str>> {
    LIST.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split(' ').collect())
        .collect()
}

/// Returns `rows` read as their parts, each that the list's check lets pass.
fn read(rows: &[Vec<&str>]) -> Vec<Row> {
    rows.iter()
        .filter(|row| misread(row).is_none())
        .filter_map(|row| {
            let (upstream, tag, digest) = parts(row.first()?);
            Some(Row {
                upstream: upstream.to_owned(),
                tag: tag?.to_owned(),
                digest: digest?.to_owned(),
                copy: (*row.get(1)?).to_owned(),
            })
        })
        .collect()
}

/// Returns the quoted value of each line of `text` that opens, once trimmed,
/// with `start`, with the line's number.
fn quoted(text: &str, start: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .filter_map(|(at, line)| {
            let rest = line.trim().strip_prefix(start)?;
            Some((
                at + 1,
                rest.split('"').nth(1).unwrap_or_default().to_owned(),
            ))
        })
        .collect()
}

/// The tree's references to the four images, each with where it is written,
/// read where the code that pulls it reads it: every declaration of the
/// kit's `BUILDER`; `postgres`, Postgres as the stage `nextest` composes it,
/// its repository at the pin of `[package.metadata.images]`; every `ALPINE`
/// of the release's workflow; and every `buildkit` of the release's table.
fn references(postgres: String) -> Vec<(String, String)> {
    let at = |place: &str, path: &str, (line, reference): (usize, String)| {
        (format!("`{place}` of {path}:{line}"), reference)
    };
    let alpine = RELEASE.lines().enumerate().filter_map(|(line, text)| {
        let reference = text.trim().strip_prefix("ALPINE:")?.trim().to_owned();
        Some((line + 1, reference))
    });
    let mut references = vec![(
        "Postgres of the stage `nextest`, from tools/xtask/src/stages/nextest/postgres.rs and tools/xtask/Cargo.toml".to_owned(),
        postgres,
    )];
    references.extend(
        quoted(KIT, "pub const BUILDER: &str =")
            .into_iter()
            .map(|found| at("BUILDER", "tools/a2a-kit/src/run.rs", found)),
    );
    references.extend(alpine.map(|found| at("ALPINE", ".github/workflows/release.yml", found)));
    references.extend(
        quoted(PACKAGING, "buildkit =")
            .into_iter()
            .map(|found| at("buildkit", "packaging/release.toml", found)),
    );
    references
}

/// Returns the lines of `text` that declare `name` as a constant or a
/// static, by their numbers.
fn declarations(text: &str, name: &str) -> Vec<usize> {
    let declares = [format!("const {name}:"), format!("static {name}:")];
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            declares
                .iter()
                .any(|declared| line.contains(declared.as_str()))
        })
        .map(|(at, _)| at + 1)
        .collect()
}

/// Why `row` is not as the list states a row, if it is not: an upstream by
/// `<registry>/<path>:<tag>@sha256:<64 hex>`, then a copy whose name is the
/// namespace and the last two parts of the upstream's path.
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
    let parts: Vec<&str> = repository.split('/').skip(1).collect();
    let tail = (parts.get(parts.len().saturating_sub(2)..))
        .unwrap_or_default()
        .join("/");
    if path != tail {
        return Some(format!(
            "`{copy}` is not `{NAMESPACE}{tail}`, the namespace and the last two parts of `{repository}`'s path"
        ));
    }
    None
}

/// Why `reference` is not a copy of one of `rows` at that row's tag and
/// digest, if it is not: it is a row's upstream; it names a row's copy with
/// its tag or its digest dropped, the rest the row's; it names a copy at a
/// tag and digest that no row of it names; or it names no copy at all.
fn unpinned(reference: &str, rows: &[Vec<&str>]) -> Option<String> {
    let rows = read(rows);
    if rows.iter().any(|row| row.pinned() == reference) {
        return None;
    }
    if let Some(row) = rows
        .iter()
        .find(|row| format!("{}:{}@{}", row.upstream, row.tag, row.digest) == reference)
    {
        return Some(format!(
            "`{reference}` is the upstream of a row, which CI no longer pulls: name its copy, `{}`",
            row.pinned()
        ));
    }
    let (named, tag, digest) = parts(reference);
    let agrees = |row: &&Row| {
        tag.is_none_or(|tag| tag == row.tag) && digest.is_none_or(|digest| digest == row.digest)
    };
    let dropped = match (tag, digest) {
        (Some(_), None) => Some("no digest"),
        (None, Some(_)) => Some("no tag"),
        (None, None) => Some("no tag and no digest"),
        (Some(_), Some(_)) => None,
    };
    let copies: Vec<&Row> = rows.iter().filter(|row| row.copy == named).collect();
    if let (Some(dropped), Some(row)) = (dropped, copies.iter().copied().find(agrees)) {
        return Some(format!(
            "`{reference}` names the copy `{named}` with {dropped}: name it as its row pins it, `{}`",
            row.pinned()
        ));
    }
    if !copies.is_empty() {
        return Some(format!(
            "`{reference}` names the copy `{named}` at a tag and digest that no row of it names: add the row first"
        ));
    }
    Some(format!("`{reference}` names no copy of the list"))
}

/// Each row of the list is an upstream by tag and digest and its copy's
/// name, each of the tree's references to the four images is a row's copy at
/// that row's tag and digest, and the header's worked `docker tag` line is a
/// row's.
///
/// Scenario: `.github/ci-images.txt` as committed, and the references that
/// the tree holds, read where the code that pulls each reads it: the one
/// declaration of the builder of `a2a-kit`; Postgres as the stage `nextest`
/// composes it, from the repository of its server and the pin of
/// `[package.metadata.images]`; every `ALPINE` of the release's workflow; and
/// every `buildkit` of the release's table.
///
/// Expected behavior:
/// - the list has rows, and every row is two words: an upstream by
///   `<registry>/<path>:<tag>@sha256:<64 hex>`, and a copy named
///   `ghcr.io/multistable/munus-ci/` and the last two parts of the upstream's
///   path;
/// - no two rows name one copy at one digest;
/// - the kit declares its builder once, and that declaration is read as
///   one reference; the tree holds at least one `ALPINE` and one `buildkit`;
/// - each reference is, whole, a row's copy at the row's tag and digest;
/// - the header holds one worked `docker tag` line, which tags a row's
///   upstream at its digest as its copy at its tag.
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
    let context =
        Context::load(&OsSystem::default()).unwrap_or_else(|failure| panic!("{failure:?}"));
    let postgres = image(&context, &OsSystem::default(), &POSTGRES);
    assert!(
        postgres.is_some(),
        "`[package.metadata.images]` of tools/xtask/Cargo.toml pins no `postgres`"
    );
    let references = references(postgres.unwrap_or_default());
    let held = |place: &str| {
        (references.iter())
            .filter(|(at, _)| at.starts_with(&format!("`{place}` of ")))
            .count()
    };
    let worked: Vec<&str> = LIST
        .lines()
        .filter(|line| line.starts_with(WORKED))
        .collect();
    let tagged: Vec<String> = read(&rows)
        .iter()
        .map(|row| {
            format!(
                "{WORKED}{}@{} {}:{}",
                row.upstream, row.digest, row.copy, row.tag
            )
        })
        .collect();

    assert_ne!(rows, Vec::<Vec<&str>>::new());
    for row in &rows {
        assert_eq!(misread(row), None);
    }
    assert_eq!(copies.len(), rows.len());
    assert_eq!(
        declarations(KIT, "BUILDER").len(),
        1,
        "tools/a2a-kit/src/run.rs declares `BUILDER` at its lines {:?}, not once",
        declarations(KIT, "BUILDER")
    );
    assert_eq!(
        held("BUILDER"),
        1,
        "the kit's `BUILDER` is not read once as `pub const BUILDER: &str = \"…\"`: {references:?}"
    );
    assert!(held("ALPINE") > 0 && held("buildkit") > 0, "{references:?}");
    for (place, reference) in references {
        assert_eq!(unpinned(&reference, &rows), None, "{place}");
    }
    assert_eq!(worked.len(), 1, "{worked:?}");
    assert!(
        tagged.iter().any(|line| line == worked[0]),
        "`{}` tags no row's upstream as its copy",
        worked[0]
    );
}

/// No tracked file but the list names a row's upstream, by its name with no
/// tag or digest: nothing in the tree, CI's workflows among it, pulls one of
/// the four from its upstream.
///
/// Scenario: every file that git tracks, or would track, at the root, as the
/// tool's lints list them over a tree whose change is unknown, read whole;
/// and the list's rows.
///
/// Expected behavior:
/// - the files are listed, the list among them;
/// - no file but the list holds a row's upstream's name.
#[test]
fn no_tracked_file_but_the_list_names_a_row_s_upstream() {
    let context =
        Context::load(&OsSystem::default()).unwrap_or_else(|failure| panic!("{failure:?}"));
    let files = tracked(&context, &OsSystem::default()).unwrap_or_default();
    let rows = read(&rows());
    let named: Vec<String> = (files.iter())
        .filter(|path| path.as_str() != LISTED)
        .flat_map(|path| {
            let bytes = std::fs::read(context.root.join(path)).unwrap_or_default();
            let text = String::from_utf8_lossy(&bytes);
            (rows.iter())
                .filter(|row| text.contains(row.upstream.as_str()))
                .map(|row| {
                    format!(
                        "`{path}` names `{}`, the upstream of a row, which CI no longer pulls: name its copy, `{}`",
                        row.upstream,
                        row.pinned()
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();

    assert!(files.iter().any(|path| path == LISTED), "{}", files.len());
    assert_eq!(named, Vec::<String>::new());
}

/// The check of a reference refuses one that is a row's upstream, one that
/// names a row's copy with its tag or digest dropped, and one that names a
/// copy at a digest or a tag no row of it names, each with its reason, and
/// lets a row's copy pass.
///
/// Scenario: a list of one row, the upstream of the image `busybox` on
/// Amazon's gallery and its copy; and eight references: the copy at the row's tag and digest; the
/// row's upstream; the copy with its digest dropped; with its tag dropped;
/// with both dropped; the copy at another digest; at another tag; and the
/// project's own image.
///
/// Expected behavior:
/// - the copy at the row's tag and digest passes;
/// - each other is refused, exactly so: the upstream, with the copy to name
///   instead; the copy with a part dropped, with what it dropped and the
///   row's own reference, written out; the copy at another digest and at
///   another tag, each with the row to add first; the project's own image,
///   as no copy of the list.
#[test]
fn the_check_of_a_reference_refuses_an_upstream_and_a_copy_no_row_names() {
    let digest = format!("sha256:{}", "a".repeat(64));
    let upstream = format!("public.ecr.aws/docker/library/busybox:1.37@{digest}");
    let copy = "ghcr.io/multistable/munus-ci/library/busybox";
    let rows = vec![vec![upstream.as_str(), copy]];
    let pinned = format!("{copy}:1.37@{digest}");
    let no_digest = format!("{copy}:1.37");
    let no_tag = format!("{copy}@{digest}");
    let other_digest = format!("{copy}:1.37@sha256:{}", "b".repeat(64));
    let other_tag = format!("{copy}:1.38@{digest}");
    let own = format!("ghcr.io/multistable/munus:0.1.0@{digest}");

    assert_eq!(unpinned(&pinned, &rows), None);
    assert_eq!(
        unpinned(&upstream, &rows),
        Some(format!(
            "`{upstream}` is the upstream of a row, which CI no longer pulls: name its copy, `{pinned}`"
        ))
    );
    for (reference, dropped) in [
        (no_digest.as_str(), "no digest"),
        (no_tag.as_str(), "no tag"),
        (copy, "no tag and no digest"),
    ] {
        assert_eq!(
            unpinned(reference, &rows),
            Some(format!(
                "`{reference}` names the copy `{copy}` with {dropped}: name it as its row pins it, `{pinned}`"
            ))
        );
    }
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
/// project's own image, `ghcr.io/multistable/munus`; a third word; a digest
/// of 63 hex digits; its copy named by the last part of the upstream's path
/// alone; and by its last three.
///
/// Expected behavior:
/// - each is refused, exactly so: no digest; not in the namespace; not two
///   words; no digest of 64 hex digits; and, for each of the last two, the
///   copy's name it must have, from the last two parts of the upstream's
///   path.
#[test]
fn the_list_s_check_refuses_each_row_that_is_not_as_the_list_states_one() {
    let repository = "public.ecr.aws/docker/library/busybox";
    let tagged = format!("{repository}:1.37");
    let from = format!("{tagged}@sha256:{}", "a".repeat(64));
    let short = format!("{tagged}@sha256:{}", "a".repeat(63));
    let copy = "ghcr.io/multistable/munus-ci/library/busybox";
    let named =
        format!("is not `{copy}`, the namespace and the last two parts of `{repository}`'s path");
    let cases = [
        (
            vec![tagged.as_str(), copy],
            format!("`{tagged}` names no digest"),
        ),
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
        (
            vec![from.as_str(), "ghcr.io/multistable/munus-ci/busybox"],
            format!("`ghcr.io/multistable/munus-ci/busybox` {named}"),
        ),
        (
            vec![
                from.as_str(),
                "ghcr.io/multistable/munus-ci/docker/library/busybox",
            ],
            format!("`ghcr.io/multistable/munus-ci/docker/library/busybox` {named}"),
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
