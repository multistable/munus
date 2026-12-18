// SPDX-License-Identifier: Apache-2.0
//! The licence stage reads a copy of the files a checkout would hold, in a
//! folder no other stage writes to, so that nothing another stage does in the
//! tree reaches what `reuse` walks; and no build folder is among them, in git
//! or outside it.

use std::path::{Path, PathBuf};

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, metadata, run, tool_lines};

/// The whole of the licence stage's command line.
const REUSE: &str = "uvx --from reuse[charset-normalizer]==6.3.0 reuse --root . lint --lines";

/// The folder of the copy that `reuse` reads.
const COPY: &str = "/r/target/xtask/reuse";

/// What `reuse` printed where a file was gone before it was read.
const GONE: &str = "FileNotFoundError: [Errno 2] No such file or directory: 'site/node_modules/.pnpm/a@1.0.0/node_modules/a_tmp_3105/b.js'\n";

/// The files named to the one copy the machine was asked for.
fn read(fake: &Fake) -> Vec<String> {
    let copied = fake.copied();
    assert_eq!(copied.len(), 1, "{copied:?}");
    copied.into_iter().flat_map(|(_, files)| files).collect()
}

/// A file that comes and goes under an ignored folder while the licence stage
/// runs leaves it clean.
///
/// Scenario: in git, the change touches `README.md`; beside the licence stage
/// another writes files under `site/node_modules/`, which git ignores, and
/// removes them: so any command of `reuse` that walks the tree, `/r`, stops at
/// a file that is gone before it is read, and prints no finding.
///
/// Expected behavior:
/// - `verify --fast` exits 0, and reports no tool failure;
/// - `reuse` ran once, in the folder of the copy, the one the files were copied
///   to.
#[test]
fn a_file_that_comes_and_goes_under_an_ignored_folder_leaves_the_licence_stage_clean() {
    let fake = Fake::clean().in_git("M\0README.md\0", "").answering_within(
        "/r",
        "--lines",
        Answer::Exits(1, String::new(), GONE.to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(fake.lines("--lines"), [REUSE]);
    assert_eq!(fake.folders("--lines"), [Path::new(COPY)]);
    let copied: Vec<PathBuf> = fake
        .copied()
        .into_iter()
        .map(|(folder, _)| folder)
        .collect();
    assert_eq!(copied, [Path::new(COPY)]);
}

/// `reuse` finds no repository about the copy it reads.
///
/// Scenario: the clean machine, whose build folder lies in the tree, so that a
/// git asked in the copy would answer for the tree's own repository, or fail
/// in a folder which that one ignores, and what `reuse` reads would hang on it.
///
/// Expected behavior:
/// - `reuse` ran with `GIT_DIR` set to a folder of the copy that no file is
///   copied to, `.git`.
#[test]
fn reuse_finds_no_repository_about_the_copy_it_reads() {
    let fake = Fake::clean();

    run("verify --fast", &fake);

    assert_eq!(
        fake.found("--lines", "GIT_DIR"),
        [Some(format!("{COPY}/.git"))]
    );
    assert!(read(&fake).iter().all(|file| !file.starts_with(".git/")));
}

/// Outside git, the licence stage names the files of the tree, and none under the build folder.
///
/// Scenario: the clean machine stands outside a git repository, its build
/// folder, `/r/target`, inside the tree, and git lists no file there.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the files that `reuse` is given to read include `tools/xtask/Cargo.toml`
///   and `crates/map.toml`, and none lies under `target/`.
#[test]
fn outside_git_the_files_of_the_tree_are_named_and_none_under_the_build_folder() {
    let fake = Fake::clean().answering("git ls-files", exits(128, ""));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    let named = read(&fake);
    for file in ["tools/xtask/Cargo.toml", "crates/map.toml"] {
        assert!(named.iter().any(|path| path == file), "{named:?}");
    }
    assert!(
        named.iter().all(|path| !path.starts_with("target/")),
        "{named:?}"
    );
}

/// A tree in a folder that another repository ignores is read as one outside git.
///
/// Scenario: the clean machine stands in a git repository that lists no file of
/// the tree, as one does that ignores the folder the tree was unpacked in.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the files that `reuse` is given to read include `tools/xtask/Cargo.toml`
///   and `crates/map.toml`, and none lies under `target/`.
#[test]
fn a_tree_of_which_git_lists_no_file_is_read_as_one_outside_git() {
    let fake = Fake::clean().in_git("M\0README.md\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    let named = read(&fake);
    for file in ["tools/xtask/Cargo.toml", "crates/map.toml"] {
        assert!(named.iter().any(|path| path == file), "{named:?}");
    }
    assert!(
        named.iter().all(|path| !path.starts_with("target/")),
        "{named:?}"
    );
}

/// In git, `reuse` reads every file a checkout would hold, less a build folder that git does not
/// ignore.
///
/// Scenario: in git, the change touches `README.md`; git lists as a checkout's
/// files `Cargo.toml`, a file under `target/`, `README.md` and a file under
/// `site/node_modules/`.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the files that `reuse` is given to read are `Cargo.toml` and `README.md`,
///   the unchanged one among them.
#[test]
fn in_git_every_file_of_a_checkout_is_read_less_a_build_folder_git_does_not_ignore() {
    let fake = Fake::clean().in_git("M\0README.md\0", "").answering(
        "git ls-files -z --cached --others --exclude-standard",
        exits(
            0,
            "Cargo.toml\0target/debug/a.d\0README.md\0site/node_modules/x.js\0",
        ),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(read(&fake), ["Cargo.toml", "README.md"]);
}

/// A build folder outside the tree leaves every file of the tree to be read, a folder named
/// `target` among them.
///
/// Scenario: the clean machine stands outside a git repository, the tree holds
/// `target/a.md`, and `cargo metadata` gives the build folder as
/// `/elsewhere/target`, outside the tree.
///
/// Expected behavior:
/// - the files that `reuse` is given to read include `target/a.md`;
/// - they are copied under the build folder, and `reuse` runs there.
#[test]
fn a_build_folder_outside_the_tree_leaves_every_file_of_the_tree_to_be_read() {
    let fake = Fake::clean()
        .with_file("/r/target/a.md", "")
        .answering("git ls-files", exits(128, ""))
        .answering(
            "cargo metadata",
            exits(
                0,
                &metadata("0.13.6").replace("\"/r/target\"", "\"/elsewhere/target\""),
            ),
        );

    run("verify --fast", &fake);

    let named = read(&fake);
    assert!(named.iter().any(|path| path == "target/a.md"), "{named:?}");
    assert_eq!(
        fake.folders("--lines"),
        [Path::new("/elsewhere/target/xtask/reuse")]
    );
}

/// A tree that cannot be copied is this tool's failure, and `reuse` does not run.
///
/// Scenario: the machine refuses the copy, since no space is left.
///
/// Expected behavior:
/// - `verify --fast` exits 2, with one failed tool, whose line says what the
///   machine said;
/// - `reuse` did not run.
#[test]
fn a_tree_that_cannot_be_copied_is_a_tool_failure_and_reuse_does_not_run() {
    let fake = Fake::clean().copying_none("`README.md`: No space left on device");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("`README.md`: No space left on device"),
        "{lines:?}"
    );
    assert!(!fake.ran("--lines"));
}
