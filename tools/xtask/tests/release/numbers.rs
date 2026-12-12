// SPDX-License-Identifier: Apache-2.0
//! The release's two numbers: the program's version, which the program and
//! each stable crate carry, and the internal crates' one `0.0.N`. Each case
//! plants one fault beside the tree's clean run.

use xtask::changed::{self, Base};
use xtask::context::Context;
use xtask::release::Release;
use xtask::stage::Stage;

use crate::fake::release::{
    RELEASE_HOME, release_internal, release_listing, release_listing_at, release_manifests_at,
    release_version,
};
use crate::fake::{Fake, ROOT_MANIFEST, exits, metadata};
use crate::listed::{Required, listed, required};
use crate::{found, heads, line_of, release_internal_after, release_next_minor, tree};

/// The fake's workspace with two published crates, `munus-wire` (stable) and
/// `munus-cli` (internal), beside `xtask`.
fn with_two_crates() -> String {
    let crate_json = |name: &str, manifest: &str| {
        format!(
            r#"{{"name":"{name}","manifest_path":"/r/{manifest}","publish":null,"description":"A crate.","license":"Apache-2.0","repository":"https://example.invalid/munus","readme":"README.md","dependencies":[],"targets":[{{"name":"x","kind":["lib"]}}]}},"#
        )
    };
    metadata("0.13.6").replace(
        r#"{"packages":["#,
        &format!(
            r#"{{"packages":[{}{}"#,
            crate_json("munus-wire", "crates/wire/Cargo.toml"),
            crate_json("munus-cli", "crates/cli/cli/Cargo.toml")
        ),
    )
}

/// The tree with both crates' manifests: the wire inheriting the program's
/// version, the command tree stating `cli`.
fn two_crates(cli: &str) -> Fake {
    tree()
        .answering("cargo metadata", exits(0, &with_two_crates()))
        .with_file(
            "/r/crates/wire/Cargo.toml",
            "[package]\nname = \"munus-wire\"\nversion.workspace = true\n",
        )
        .with_file(
            "/r/crates/cli/cli/Cargo.toml",
            &format!("[package]\nname = \"munus-cli\"\nversion = \"{cli}\"\n"),
        )
}

/// The stage passes a stable crate and an internal one, each at its number.
///
/// Scenario: a workspace with two published crates: `munus-wire`, stable, which
/// inherits the program's version, and `munus-cli`, internal, at the internal
/// crates' number.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives no finding.
#[test]
fn a_stable_and_an_internal_crate_each_at_their_number_are_clean() {
    assert_eq!(
        found(&two_crates(&release_internal())),
        Vec::<String>::new()
    );
}

/// The stage finds a published crate in neither list, and a tool in one.
///
/// Scenario: the two crates with `packaging/release.toml` listing another crate
/// in the place of `munus-wire`; and, apart, with the tool `xtask` added at the
/// opening of the list of internal crates.
///
/// Expected behavior:
/// - the stage runs with no tool failure each time;
/// - the crate in neither list gives one finding, at
///   `crates/wire/Cargo.toml:1`, whose message holds
///   ``is in neither `stable-crates` nor `internal-crates` ``;
/// - the listed tool gives one finding, at `packaging/release.toml:1`, whose
///   message holds ``lists `xtask`, a member outside `crates/` ``.
#[test]
fn a_published_crate_in_neither_list_and_a_tool_in_one_are_findings() {
    let neither = RELEASE_HOME.1.replace("\"munus-wire\"", "\"munus-other\"");
    let tool = RELEASE_HOME
        .1
        .replace("internal-crates = [", "internal-crates = [\"xtask\", ");

    let first = found(&two_crates(&release_internal()).with_file(RELEASE_HOME.0, &neither));
    let second = found(&two_crates(&release_internal()).with_file(RELEASE_HOME.0, &tool));

    assert_eq!(heads(&first), ["[release] crates/wire/Cargo.toml:1"]);
    assert!(first[0].contains("is in neither `stable-crates` nor `internal-crates`"));
    assert_eq!(heads(&second), ["[release] packaging/release.toml:1"]);
    assert!(second[0].contains("lists `xtask`, a member outside `crates/`"));
}

/// The stage's findings on the two crates with the manifest of `munus-cli` one
/// internal number ahead, in a tree whose home and root manifest are `home` and
/// `root`.
fn one_ahead(home: &str, root: &str) -> Vec<String> {
    found(
        &two_crates(&release_internal_after(1))
            .with_file(RELEASE_HOME.0, home)
            .with_file(ROOT_MANIFEST.0, root),
    )
}

/// The heads of the findings at the root's requirements by path of the
/// internal crates that `home` lists, in the root's order, read from the
/// fixtures.
fn internal_heads(home: &str, root: &str) -> Vec<String> {
    let internal = listed(home, "internal-crates");
    required(root)
        .into_iter()
        .filter(|one| internal.contains(&one.name))
        .map(|one| format!("[release] Cargo.toml:{}", one.line))
        .collect()
}

/// The stage finds internal crates at two numbers, at a number not `0.0.N`, or
/// inheriting the program's version.
///
/// Scenario: the two crates with the manifest of `munus-cli` one internal
/// number ahead, while the root manifest requires the internal crates at the
/// tree's internal number and the producer names the crate's package and its
/// bill at that number; with the manifest of `munus-cli` at the program's
/// version; and with both crates inheriting the program's version. The findings
/// expected at the root are read from the fixtures, not from the stage: the
/// root's requirements by path of the crates that the home lists as internal,
/// in the root's order. Below, `<N>` stands for the tree's internal version,
/// `0.0.N` whole, `<N + 1>` for the next of it, and `<first>` for the first
/// internal crate that the root requires.
///
/// Expected behavior:
/// - the stage runs with no tool failure each time;
/// - the root requires at least one internal crate by path;
/// - one number ahead opens with one finding at each of those requirements, at
///   its line, in the root's order, and gives two findings more; the first
///   holds
///   `` `Cargo.toml` states `<first>` at `<N>`, and the internal crates are at `<N + 1>` ``;
/// - at the program's version, some finding holds
///   ``The internal crates are at `<the program's version>`, and an internal crate's version is `0.0.N` ``;
/// - inheriting gives one finding, at line 3 of the manifest of `munus-cli`,
///   whose message holds
///   ``The internal crate `munus-cli` inherits the program's version``;
/// - the first finding of one number ahead, and that of inheriting, both hold
///   `in each internal crate's manifest`.
#[test]
fn internal_crates_at_two_numbers_at_a_number_not_zero_zero_n_or_inheriting_are_findings() {
    let other = release_internal_after(1);
    let expected = internal_heads(RELEASE_HOME.1, ROOT_MANIFEST.1);
    let first = listed(RELEASE_HOME.1, "internal-crates");
    let first = required(ROOT_MANIFEST.1)
        .into_iter()
        .find(|one| first.contains(&one.name))
        .map_or_default(|one| one.name);
    let two = one_ahead(RELEASE_HOME.1, ROOT_MANIFEST.1);
    let not_internal = found(&two_crates(&release_version()));
    let inheriting = found(
        &tree()
            .answering("cargo metadata", exits(0, &with_two_crates()))
            .with_file(
                "/r/crates/cli/cli/Cargo.toml",
                "[package]\nname = \"munus-cli\"\nversion.workspace = true\n",
            )
            .with_file(
                "/r/crates/wire/Cargo.toml",
                "[package]\nname = \"munus-wire\"\nversion.workspace = true\n",
            ),
    );

    // The first place of an internal crate's version, its manifest, says
    // `0.0.(N + 1)`: the root manifest's requirements of the internal crates
    // disagree, and so do the names the producer gives the crate's package and
    // bill.
    assert_ne!(expected, [] as [String; 0]);
    assert_eq!(
        heads(&two).get(..expected.len()),
        Some(&expected.iter().map(String::as_str).collect::<Vec<_>>()[..])
    );
    assert_eq!(two.len(), expected.len() + 2, "{two:?}");
    assert!(two[0].contains(&format!(
        "`Cargo.toml` states `{first}` at `{}`, and the internal crates are at `{other}`",
        release_internal()
    )));
    assert!(
        not_internal.iter().any(|line| line.contains(&format!(
            "The internal crates are at `{}`, and an internal crate's version is `0.0.N`",
            release_version()
        ))),
        "{not_internal:?}"
    );
    assert_eq!(
        heads(&inheriting),
        ["[release] crates/cli/cli/Cargo.toml:3"]
    );
    assert!(
        inheriting[0].contains("The internal crate `munus-cli` inherits the program's version")
    );
    assert!(
        [&two[0], &inheriting[0]]
            .iter()
            .all(|line| line.contains("in each internal crate's manifest"))
    );
}

/// The stage's findings on `fake`, measured against a base whose root
/// manifest is `base`.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, which fails the test that calls it"
)]
fn against(fake: Fake, base: &str) -> Vec<String> {
    let fake = fake
        .in_git("M\0Cargo.toml\0", "")
        .answering("git ls-tree", exits(0, "Cargo.toml\0"))
        .answering("git show", exits(0, base));
    let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
    context.change =
        changed::read(&fake, &context.root, &Base::Default).expect("the fake answers git");
    let mut outcome = Release.run(&context, &fake);
    outcome.settle();
    outcome.findings.iter().map(ToString::to_string).collect()
}

/// The stage passes a bump that moves both numbers, the internal one by one,
/// and finds each other bump.
///
/// Scenario: the root manifest, with each quoted version in it equal to the
/// program's moved to one number and each equal to the internal crates' moved
/// to another, measured against a base that holds the tree's own; the
/// producer's files and manifests with every mention of both moved too. The
/// bumps: the program to the next minor and the internal crates by one; the
/// program alone; the internal crates alone; and the program with the internal
/// crates by two. Below, `<now>` and `<next>` stand for the program's whole
/// version before and after, `<N>` for the internal crates' whole version,
/// `0.0.N`, and `<N + 1>` for the next of it.
///
/// Expected behavior:
/// - both bumped gives no finding;
/// - the program alone gives one finding, at the line of `Cargo.toml` that
///   opens with `version = `, whose message holds
///   ``from `<now>` to `<next>` and the internal crates' from `<N>` to `<N>` ``;
/// - the internal crates alone give a first finding that holds
///   `a release moves both`;
/// - the internal crates by two give a first finding that holds
///   ``and a release moves them by one, to `<N + 1>` ``.
#[test]
fn a_bump_moves_both_numbers_the_internal_one_by_one() {
    let (now, n) = (release_version(), release_internal());
    let (next_n, next) = (release_internal_after(1), release_next_minor(""));
    let bumped = |program: &str, internal: &str| {
        ROOT_MANIFEST
            .1
            .replace(&format!("\"{now}\""), &format!("\"{program}\""))
            .replace(&format!("\"{n}\""), &format!("\"{internal}\""))
    };
    let at = |program: &str, internal: &str| {
        tree()
            .with_file(ROOT_MANIFEST.0, &bumped(program, internal))
            .answering(
                "package.py files",
                exits(0, &release_listing_at(program, internal)),
            )
            .answering(
                "package.py manifests",
                exits(0, &release_manifests_at(program)),
            )
    };

    assert_eq!(
        against(at(&next, &next_n), ROOT_MANIFEST.1),
        Vec::<String>::new()
    );
    let program_alone = against(at(&next, &n), ROOT_MANIFEST.1);
    assert_eq!(
        heads(&program_alone),
        [format!(
            "[release] Cargo.toml:{}",
            line_of(ROOT_MANIFEST.1, "version = ")
        )]
    );
    assert!(program_alone[0].contains(&format!(
        "from `{now}` to `{next}` and the internal crates' from `{n}` to `{n}`"
    )));
    let internal_alone = against(at(&now, &next_n), ROOT_MANIFEST.1);
    assert!(
        internal_alone[0].contains("a release moves both"),
        "{internal_alone:?}"
    );
    let by_two = against(at(&next, &release_internal_after(2)), ROOT_MANIFEST.1);
    assert!(
        by_two[0].contains(&format!("and a release moves them by one, to `{next_n}`")),
        "{by_two:?}"
    );
}

/// The stage passes a change that renames the program's version to an
/// earlier one, the internal crates' number unmoved, as the first release does
/// when it names itself a pre-release: a released version is followed by a
/// later one, so the base's was never released.
///
/// Scenario: the tree as it is, measured against a base whose program's
/// version is the next minor of the tree's, the internal crates at the tree's
/// own number; then the tree's version moved to that next minor alone,
/// measured against the tree as its base. Below, `<now>` and `<next>` stand for
/// the program's whole version and its next minor, and `<N>` for the internal
/// crates' whole version.
///
/// Expected behavior:
/// - from `<next>` to `<now>`, `<N>` unmoved, gives no finding;
/// - from `<now>` to `<next>`, `<N>` unmoved, gives the finding that holds
///   `a release moves both`.
#[test]
fn renaming_the_program_s_version_to_an_earlier_one_moves_no_internal_number() {
    let (now, n) = (release_version(), release_internal());
    let next = release_next_minor("");
    let at = |program: &str| {
        let manifest = ROOT_MANIFEST
            .1
            .replace(&format!("\"{now}\""), &format!("\"{program}\""));
        tree()
            .with_file(ROOT_MANIFEST.0, &manifest)
            .answering(
                "package.py files",
                exits(0, &release_listing_at(program, &n)),
            )
            .answering(
                "package.py manifests",
                exits(0, &release_manifests_at(program)),
            )
    };
    let later_base = ROOT_MANIFEST
        .1
        .replace(&format!("\"{now}\""), &format!("\"{next}\""));

    let renamed = against(at(&now), &later_base);
    let raised = against(at(&next), ROOT_MANIFEST.1);

    assert_eq!(renamed, Vec::<String>::new());
    assert!(
        raised
            .first()
            .is_some_and(|line| line.contains("a release moves both")),
        "{raised:?}"
    );
}

/// The stage finds an artefact other than an internal crate's at the internal
/// number, and an internal crate's artefact away from it.
///
/// Scenario: the producer lists the `darwin-arm64` npm package at the internal
/// crates' number; and, apart, the package of the internal crate `munus-cli`
/// and its bill, whose names hold the package's, at the program's version.
/// Below, `<N>` stands for the internal crates' whole version, `0.0.N`, and
/// `<version>` for the program's.
///
/// Expected behavior:
/// - the stage runs with no tool failure each time;
/// - the npm package gives one finding, at `packaging/package.py:1`, whose
///   message holds ``carries the internal crates' version `<N>` ``;
/// - the crate gives two findings, both at `packaging/package.py:1`, and some
///   finding holds
///   `` `munus-cli-<version>.crate` does not carry the internal crates' version `<N>` ``.
#[test]
fn no_artefact_but_an_internal_crate_s_carries_the_internal_number() {
    let (now, n) = (release_version(), release_internal());
    let npm = release_listing().replace(
        &format!("munus-darwin-arm64-{now}.tgz"),
        &format!("munus-darwin-arm64-{n}.tgz"),
    );
    let internal = release_listing().replace(
        &format!("munus-cli-{n}.crate"),
        &format!("munus-cli-{now}.crate"),
    );

    let first = found(&tree().answering("package.py files", exits(0, &npm)));
    let second = found(&tree().answering("package.py files", exits(0, &internal)));

    assert_eq!(heads(&first), ["[release] packaging/package.py:1"]);
    assert!(first[0].contains(&format!("carries the internal crates' version `{n}`")));
    // The package and its bill, each.
    assert_eq!(heads(&second), ["[release] packaging/package.py:1"; 2]);
    assert!(second.iter().any(|line| line.contains(&format!(
        "`munus-cli-{now}.crate` does not carry the internal crates' version `{n}`"
    ))));
}

const LOCKFILE: &str = include_str!("../../../../Cargo.lock");

/// A bump of a tree: its root manifest and lockfile bumped, the crates it
/// bumped, and the fake that holds them.
struct Bumped {
    root: String,
    lock: String,
    crates: Vec<String>,
    fake: Fake,
}

// The bump learns the crates from the fixtures (`listed`): every crate that
// the home lists, and every crate that the root requires by path, so that a
// crate the home forgot is still judged. It reads no crate's own manifest: it
// gives each the form that its kind takes, `version = "0.0.N"` for an internal
// crate and `version.workspace = true` for any other. That the tree's real
// manifests are in those two forms is held by the stage itself, which judges
// each published crate's manifest on the tree whenever one changes
// (`the_stage_runs_for_a_file_of_the_release_or_the_root_manifest_and_for_nothing_else`):
// an internal crate at a number not `0.0.N`, or inheriting the program's, is a
// finding
// (`internal_crates_at_two_numbers_at_a_number_not_zero_zero_n_or_inheriting_are_findings`),
// and so is a stable crate that states its own
// (`a_published_crate_that_states_its_own_version_is_a_finding_at_that_line`).
// So every real manifest is in one of the two forms, held there; and a bump of
// those two forms passes, held here.
/// Bumps the tree whose home, root manifest and lockfile are `home`, `root`
/// and `lock`: the program and each stable crate to the next minor, each
/// internal crate by one.
fn bump(home: &str, root: &str, lock: &str) -> Bumped {
    let (next, next_n) = (release_next_minor(""), release_internal_after(1));
    let internal = listed(home, "internal-crates");
    let required = required(root);
    let mut crates: Vec<String> = listed(home, "stable-crates");
    crates.extend(internal.iter().cloned());
    for one in &required {
        if !crates.contains(&one.name) {
            crates.push(one.name.clone());
        }
    }
    let mut lock = lock.to_owned();
    let mut fake = tree().with_file(RELEASE_HOME.0, home);
    let mut packages = Vec::new();
    for name in &crates {
        let (was, is) = numbers(name, &internal);
        let manifest = required
            .iter()
            .find(|one| &one.name == name)
            .map_or_else(|| format!("crates/{name}"), |one| one.path.clone())
            + "/Cargo.toml";
        let version = if internal.contains(name) {
            format!("version = \"{is}\"")
        } else {
            "version.workspace = true".to_owned()
        };
        lock = lock.replace(
            &format!("name = \"{name}\"\nversion = \"{was}\""),
            &format!("name = \"{name}\"\nversion = \"{is}\""),
        );
        fake = fake.with_file(
            &format!("/r/{manifest}"),
            &format!("[package]\nname = \"{name}\"\n{version}\n"),
        );
        packages.push(format!(
            r#"{{"name":"{name}","manifest_path":"/r/{manifest}","publish":null,"description":"A crate.","license":"Apache-2.0","repository":"https://example.invalid/munus","readme":"README.md","dependencies":[],"targets":[{{"name":"x","kind":["lib"]}}]}},"#
        ));
    }
    let root = bumped_root(root, &internal, &required);
    let members = metadata("0.13.6").replace(
        r#"{"packages":["#,
        &format!(r#"{{"packages":[{}"#, packages.concat()),
    );
    let fake = fake
        .with_file(ROOT_MANIFEST.0, &root)
        .with_file("/r/Cargo.lock", &lock)
        .answering("cargo metadata", exits(0, &members))
        .answering(
            "package.py files",
            exits(0, &release_listing_at(&next, &next_n)),
        )
        .answering(
            "package.py manifests",
            exits(0, &release_manifests_at(&next)),
        );
    Bumped {
        root,
        lock,
        crates,
        fake,
    }
}

/// The number a bump moves the crate `name` from and to: the internal crates'
/// when `internal` lists it, the program's otherwise.
fn numbers(name: &str, internal: &[String]) -> (String, String) {
    if internal.iter().any(|one| one == name) {
        (release_internal(), release_internal_after(1))
    } else {
        (release_version(), release_next_minor(""))
    }
}

/// The root manifest `root` bumped: its program's version, and each of its
/// requirements by path `required`, on the requirement's own line.
fn bumped_root(root: &str, internal: &[String], required: &[Required]) -> String {
    let (now, next) = (release_version(), release_next_minor(""));
    let mut lines: Vec<String> = root
        .replace(
            &format!("[workspace.package]\nversion = \"{now}\""),
            &format!("[workspace.package]\nversion = \"{next}\""),
        )
        .lines()
        .map(str::to_owned)
        .collect();
    for one in required {
        let (was, is) = numbers(&one.name, internal);
        if let Some(line) = one.line.checked_sub(1).and_then(|at| lines.get_mut(at)) {
            *line = line.replace(
                &format!("version = \"{was}\""),
                &format!("version = \"{is}\""),
            );
        }
    }
    lines.join("\n") + "\n"
}

/// The root manifest `root` with a requirement by path of the crate
/// `munus-extra`, at `crates/extra`, at `version`, as its first requirement.
fn requiring_extra(root: &str, version: &str) -> String {
    root.replace(
        "[workspace.dependencies]\n",
        &format!("[workspace.dependencies]\nextra = {{ package = \"munus-extra\", path = \"crates/extra\", version = \"{version}\" }}\n"),
    )
}

/// The stage passes a correct bump of the tree's crates, as its home lists them
/// and its root requires them, in every place.
///
/// Scenario: the tree's own home, root manifest and lockfile. The crates are
/// read from those fixtures, not from the stage: every crate that the home
/// lists, stable or internal, and every crate that the root requires by path.
/// The bump moves the program and the stable crates to the next minor, and the
/// internal crates by one: in the root, the workspace's version and each
/// requirement by path; in the lockfile, each crate's entry. Each crate is
/// given a manifest in the form its kind takes, `version = "0.0.N"` at the
/// bumped number for an internal crate and `version.workspace = true` for any
/// other; the crates' own
/// manifests in the tree are not read. What holds those real manifests to the
/// two forms is the stage itself, which judges each on the tree whenever one
/// changes
/// (`internal_crates_at_two_numbers_at_a_number_not_zero_zero_n_or_inheriting_are_findings`,
/// `a_published_crate_that_states_its_own_version_is_a_finding_at_that_line`).
/// The producer's files and manifests move every mention of both numbers, and
/// all of it is measured against a base whose root manifest is the tree's own.
///
/// Expected behavior:
/// - every crate that the home lists, and every crate that the root requires by
///   path, is among the crates bumped;
/// - the bumped root manifest differs from the tree's;
/// - the bumped lockfile differs from the tree's;
/// - the stage gives no finding.
#[test]
fn a_correct_bump_of_the_tree_s_own_files_in_every_place_passes() {
    let bumped = bump(RELEASE_HOME.1, ROOT_MANIFEST.1, LOCKFILE);
    let mut wanted = listed(RELEASE_HOME.1, "stable-crates");
    wanted.extend(listed(RELEASE_HOME.1, "internal-crates"));
    wanted.extend(required(ROOT_MANIFEST.1).into_iter().map(|one| one.name));

    assert!(
        wanted.iter().all(|name| bumped.crates.contains(name)),
        "{wanted:?}"
    );
    assert_ne!(bumped.root, ROOT_MANIFEST.1);
    assert_ne!(bumped.lock, LOCKFILE);
    assert_eq!(against(bumped.fake, ROOT_MANIFEST.1), Vec::<String>::new());
}

/// A crate added to the home and to the root is bumped, and counted, with no
/// other test naming it.
///
/// Scenario: the tree's home with an internal crate `munus-extra` added at the
/// opening of its list; the root manifest with a requirement by path of it, at
/// `crates/extra` and the tree's internal number, as its first requirement; and
/// the lockfile with an entry for it at that number. The findings expected at
/// the root are read from those fixtures, as in the test of internal crates at
/// two numbers; and the tree as it stands is run one number ahead beside it.
///
/// Expected behavior:
/// - `munus-extra` is among the crates bumped;
/// - the bump, measured against that root, gives no finding;
/// - the root's requirements of internal crates, read from the fixtures, hold
///   the line of the root that opens with `extra = `;
/// - one number ahead, the stage runs with no tool failure, for that tree and
///   for the tree as it stands;
/// - one number ahead opens with one finding at each of those requirements, at
///   its line, in the root's order;
/// - one number ahead gives one finding more than for the tree as it stands.
#[test]
fn a_crate_added_to_the_home_and_the_root_is_bumped_and_counted_with_no_test_naming_it() {
    let n = release_internal();
    let home = RELEASE_HOME.1.replace(
        "internal-crates = [",
        "internal-crates = [\"munus-extra\", ",
    );
    let root = requiring_extra(ROOT_MANIFEST.1, &n);
    let lock = format!("{LOCKFILE}\n[[package]]\nname = \"munus-extra\"\nversion = \"{n}\"\n");
    let bumped = bump(&home, &root, &lock);
    let expected = internal_heads(&home, &root);
    let tree_ahead = one_ahead(RELEASE_HOME.1, ROOT_MANIFEST.1);
    let ahead = one_ahead(&home, &root);

    assert!(bumped.crates.contains(&"munus-extra".to_owned()));
    assert_eq!(against(bumped.fake, &root), Vec::<String>::new());
    assert!(expected.contains(&format!(
        "[release] Cargo.toml:{}",
        line_of(&root, "extra = ")
    )));
    assert_eq!(
        heads(&ahead).get(..expected.len()),
        Some(&expected.iter().map(String::as_str).collect::<Vec<_>>()[..])
    );
    assert_eq!(ahead.len(), tree_ahead.len() + 1, "{ahead:?}");
}

/// A crate that the root requires by path and the home lists in neither list is
/// a finding of the bump.
///
/// Scenario: the tree's home and lockfile, and the root manifest with a
/// requirement by path of a crate `munus-extra`, at `crates/extra` and the
/// program's version, that neither of the home's lists names; the bump, which
/// takes its crates from the home and the root, measured against that root.
///
/// Expected behavior:
/// - the stage gives one finding, at `crates/extra/Cargo.toml:1`, the manifest
///   that the bump gave the crate;
/// - its message holds
///   ``The published crate `munus-extra` is in neither `stable-crates` nor `internal-crates` ``.
#[test]
fn a_crate_the_root_requires_by_path_and_the_home_lists_in_neither_list_is_a_finding_of_the_bump() {
    let root = requiring_extra(ROOT_MANIFEST.1, &release_version());

    let found = against(bump(RELEASE_HOME.1, &root, LOCKFILE).fake, &root);

    assert_eq!(heads(&found), ["[release] crates/extra/Cargo.toml:1"]);
    assert!(found[0].contains(
        "The published crate `munus-extra` is in neither `stable-crates` nor `internal-crates`"
    ));
}
