// SPDX-License-Identifier: Apache-2.0
//! The portal's build as a stage of `verify`: which changes run it, each fault
//! that it prints with a case that must fail and the controls that pass, and
//! the pins of Node and pnpm, which `doctor` checks, with no second home in a
//! project's `package.json`.
//! Each case under `cases/site/` was recorded on a scratch git repository, a
//! copy of the tree with one planted fault, run through `cargo xtask verify`;
//! it is read and replayed as the known findings' cases are.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, SITE_MANIFEST, exits, heads, run, tool_lines};
use crate::known::{NONE, replayed};

/// A change under `docs/` runs the portal's build, and no stage of Rust.
///
/// Scenario: in git, the change against `main` modifies `docs/spec/kernel.md`,
/// and nothing else.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - pnpm ran twice: `pnpm install --frozen-lockfile --prefer-offline`, then
///   `pnpm run build` into the build folder;
/// - neither rustfmt, clippy nor nextest ran;
/// - a note says that `site` ran.
#[test]
fn a_change_under_docs_runs_the_site_and_no_rust_stage() {
    let fake = Fake::clean().in_git("M\0docs/spec/kernel.md\0", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("pnpm"),
        [
            "pnpm install --frozen-lockfile --prefer-offline",
            "pnpm run build /r/target/xtask/site",
        ]
    );
    assert!(!fake.ran("cargo fmt") && !fake.ran("cargo clippy") && !fake.ran("nextest run"));
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `site` ran in "))
    );
}

/// A change to the lockfile audits nothing, and the note says that the audit is CI's.
///
/// Scenario: in git, the change against `main` modifies
/// `site/pnpm-lock.yaml`, and nothing else.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - no audit ran;
/// - the note of `site` ends by saying that it audits no package of
///   `site/pnpm-lock.yaml` against the advisories, which needs the network,
///   and that the job `advisories` of `.github/workflows/ci.yml` does.
#[test]
fn a_change_to_the_lockfile_audits_nothing_and_the_note_says_the_audit_is_ci_s() {
    let fake = Fake::clean().in_git("M\0site/pnpm-lock.yaml\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(!fake.ran("audit"));
    assert!(
        run.err.iter().any(|line| line.starts_with("note: `site` ran in ")
            && line.ends_with("It audits no package of `site/pnpm-lock.yaml` against the advisories, which needs the network: the job `advisories` of `.github/workflows/ci.yml` does.")),
        "{:?}",
        run.err
    );
}

/// A change under `site/` runs the portal's build.
///
/// Scenario: in git, the change against `main` modifies `site/sidebars.js`,
/// and nothing else.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the portal was built, and clippy did not run.
#[test]
fn a_change_under_site_runs_the_site() {
    let fake = Fake::clean().in_git("M\0site/sidebars.js\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran("pnpm run build") && !fake.ran("cargo clippy"));
}

/// A change elsewhere does not run the portal's build, and its note says why.
///
/// Scenario: in git, the change against `main` modifies a file of the tool's
/// stages, and nothing else.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - pnpm did not run;
/// - a note says that `site` did not run, since the change touches nothing
///   under `docs/` or `site/`.
#[test]
fn a_change_elsewhere_does_not_run_the_site_and_its_note_says_why() {
    let fake = Fake::clean().in_git("M\0tools/xtask/src/stages/format.rs\0", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(!fake.ran("pnpm"));
    assert!(
        run.err.contains(
            &"note: `site` did not run. The change touches nothing under `docs/` or `site/`."
                .to_owned()
        )
    );
}

/// A missing pnpm is a tool failure, with the pin's fix.
///
/// Scenario: outside git, `pnpm` is not on `PATH`.
///
/// Expected behavior:
/// - `verify --fast` exits 2;
/// - its one tool line says that `pnpm` was not found on `PATH`, with the fix
///   to install the Node and pnpm that the pins name.
#[test]
fn a_missing_pnpm_is_a_failed_tool_with_the_pin_s_fix() {
    let fake = Fake::clean().answering("pnpm install", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `pnpm` failed: The program `pnpm` was not found on `PATH`. — fix: Install the Node and pnpm that `[package.metadata.pins]` of `tools/xtask/Cargo.toml` names; `cargo xtask doctor` shows the versions."
        ]
    );
}

/// A missing Node stops the portal's build, as a tool failure with the pin's
/// fix.
///
/// Scenario: outside git, with pnpm 12.26.0, the pin's pnpm, which is one
/// program that needs no Node, and no Node on `PATH`: `pnpm install` passes,
/// and `pnpm run build` exits 127 with what it printed so on standard error,
/// the script's line, the shell's word that `node` is not found, and pnpm's
/// line on the script's exit.
///
/// Expected behavior:
/// - `verify --fast` exits 2, and reports no finding;
/// - its one tool line, of `node`, says that the build ended with code 127,
///   the shell's code for a program it did not find, quotes the shell's
///   line, and gives the fix to install the Node and pnpm that the pins name.
#[test]
fn a_missing_node_stops_the_build_as_a_failed_tool_with_the_pin_s_fix() {
    // What pnpm 12.26.0 printed for the portal's build with no Node on `PATH`.
    let without_node = Answer::Exits(
        127,
        String::new(),
        "$ node build.mjs /r/target/xtask/site\n/bin/sh: node: command not found\n[ELIFECYCLE] Command failed with exit code 127.\n".to_owned(),
    );
    let fake = Fake::clean().answering("pnpm run build", without_node);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `node` failed: `pnpm run build /r/target/xtask/site` ended with code 127, the shell's code for a program it did not find. It printed: /bin/sh: node: command not found. — fix: Install the Node and pnpm that `[package.metadata.pins]` of `tools/xtask/Cargo.toml` names; `cargo xtask doctor` shows the versions."
        ]
    );
}

/// An install that pnpm 12 refuses is a tool failure that quotes pnpm's code
/// and its reason.
///
/// Scenario: outside git, `pnpm install` exits 1 with what pnpm 12.26.0 printed
/// on the portal when no setting decided its two build scripts, as when
/// `allowBuilds` is left out of `pnpm-workspace.yaml` or moved back into
/// `package.json`, which pnpm 12 no longer reads: the count of packages on
/// standard output, and on standard error `Error: ERR_PNPM_IGNORED_BUILDS`,
/// its reason on a later line after `╰─▶`, then a line of help.
///
/// Expected behavior:
/// - `verify --fast` exits 2;
/// - its one tool line says that `pnpm install` ended with code 1, and quotes
///   pnpm's code with its reason, not the line of help;
/// - its fix runs the portal's install in `site/` to read pnpm's whole message;
/// - the portal's build did not run.
#[test]
fn a_build_script_no_setting_decides_stops_the_install_with_pnpm_s_code() {
    // What pnpm 12.26.0 printed on the portal with no `allowBuilds`.
    let refused = Answer::Exits(
        1,
        "Packages: +1312 (100% reused)\n".to_owned(),
        "Error: ERR_PNPM_IGNORED_BUILDS\n\n  × installing dependencies\n  ╰─▶ Ignored build scripts: @swc/core@1.16.22, core-js@3.51.0\n  help: Run \"pnpm approve-builds\" to pick which dependencies should be allowed to run scripts.\n".to_owned(),
    );
    let fake = Fake::clean().answering("pnpm install", refused);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `pnpm` failed: `pnpm install` ended with code 1. It printed: ERR_PNPM_IGNORED_BUILDS Ignored build scripts: @swc/core@1.16.22, core-js@3.51.0. — fix: Run `pnpm install --frozen-lockfile --prefer-offline` in `site/` to read pnpm's whole message, and correct what it names."
        ]
    );
    assert!(!fake.ran("pnpm run build"));
}

/// A build that fails with no fault it can read is a tool failure.
///
/// Scenario: outside git, the portal's build exits 1, printing an error that a
/// module cannot be found, with no place in a document.
///
/// Expected behavior:
/// - `verify --fast` exits 2;
/// - it prints one tool line, which begins by saying that `docusaurus` failed,
///   since the build ended with code 1 and reported no finding, and quotes the
///   error.
#[test]
fn a_build_that_fails_with_no_fault_it_can_read_is_a_failed_tool() {
    let broken = Answer::Exits(
        1,
        String::new(),
        "[ERROR] Error: Cannot find module './for-agents.js'\n".to_owned(),
    );
    let fake = Fake::clean().answering("pnpm run build", broken);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with(
        "tool `docusaurus` failed: `pnpm run build /r/target/xtask/site` ended with code 1 and reported no finding. It printed: [ERROR] Error: Cannot find module './for-agents.js'."
    ));
}

/// A package's file and one of the generator's, as a run of the site leaves
/// them in the tree.
const WRITTEN: [&str; 2] = [
    "/r/site/node_modules/.bin/docusaurus",
    "/r/site/.docusaurus/@easyops-cn/docusaurus-search-local/default/generated.js",
];

/// The clean machine outside git, where git lists no file, whose tree holds what
/// a run of the site wrote, and `site/planted.js`.
fn left_by_the_site() -> Fake {
    let fake = Fake::clean()
        .answering("git ls-files", exits(128, ""))
        .with_file("/r/site/planted.js", "");
    WRITTEN
        .iter()
        .fold(fake, |fake, path| fake.with_file(path, ""))
}

/// Outside git, the licence stage leaves out what the portal's build wrote.
///
/// Scenario: outside git, the tree holds two files with no licence that a run
/// of the portal wrote: a package's under `site/node_modules/` and a generated
/// file under `site/.docusaurus/`; and a file of the portal's own,
/// `site/planted.js`.
///
/// Expected behavior:
/// - `verify --fast` exits 0, and reports no tool failure;
/// - `reuse` is given one file of the three to read, `site/planted.js`.
#[test]
fn outside_git_the_licence_check_leaves_out_what_the_site_wrote() {
    let fake = left_by_the_site();

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    let given: Vec<String> = (fake.copied().into_iter().flat_map(|(_, files)| files))
        .filter(|file| {
            file == "site/planted.js" || WRITTEN.contains(&format!("/r/{file}").as_str())
        })
        .collect();
    assert_eq!(given, ["site/planted.js"]);
}

/// Outside git, the licence stage still finds a file of the portal's own.
///
/// Scenario: outside git, the tree holds the same three files, and `reuse lint`
/// reports no licence for `site/planted.js`.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - its one finding is `[reuse]` at `site/planted.js:1`.
#[test]
fn outside_git_the_licence_check_still_finds_a_file_of_the_site_s_own() {
    let found = exits(1, "site/planted.js: no license identifier\n");
    let fake = left_by_the_site().answering("reuse --root . lint", found);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(heads(&run.out), ["[reuse] site/planted.js:1"]);
}

/// A broken link is found at its document and line.
///
/// Scenario: a recorded change adds a page under `docs/guides/` that links, at
/// its third line, to a page of `docs/spec/` that does not exist.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[docusaurus]` finding at `docs/guides/planted.md:3`.
#[test]
fn a_broken_link_is_found_at_its_document_and_line() {
    assert_eq!(
        replayed(include_str!("cases/site/link.txt")),
        ["[docusaurus] docs/guides/planted.md:3"]
    );
}

/// A broken anchor is found at the line that links to it.
///
/// Scenario: a recorded change adds a page under `docs/guides/` that links, at
/// its third line, to a section of the specification that does not exist.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[docusaurus]` finding at `docs/guides/planted.md:3`.
#[test]
fn a_broken_anchor_is_found_at_the_line_that_links_to_it() {
    assert_eq!(
        replayed(include_str!("cases/site/anchor.txt")),
        ["[docusaurus] docs/guides/planted.md:3"]
    );
}

/// A warning is a finding, beside what it warns of.
///
/// Scenario: a recorded change adds the page with the broken anchor, and
/// changes the portal's configuration so that the build warns of a broken
/// anchor.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `[docusaurus]` findings, in order: at
///   `docs/guides/planted.md:3`, the anchor, and at
///   `site/docusaurus.config.js:1`, the warning.
#[test]
fn a_warning_is_a_finding_beside_what_it_warns_of() {
    assert_eq!(
        replayed(include_str!("cases/site/warning.txt")),
        [
            "[docusaurus] docs/guides/planted.md:3",
            "[docusaurus] site/docusaurus.config.js:1",
        ]
    );
}

/// A page with no Markdown is found at its source.
///
/// Scenario: a recorded change to the portal's `for-agents.js` stops it writing
/// the specification's Markdown.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `[docusaurus]` findings, in order: at
///   `docs/spec/kernel.md:1`, the page with no Markdown, and at
///   `site/for-agents.js:1`, since `llms.txt` links to a file that the site
///   does not hold.
#[test]
fn a_page_with_no_markdown_is_found_at_its_source() {
    assert_eq!(
        replayed(include_str!("cases/site/no-markdown.txt")),
        [
            "[docusaurus] docs/spec/kernel.md:1",
            "[docusaurus] site/for-agents.js:1",
        ]
    );
}

/// A page's Markdown that is not its source is found at the source.
///
/// Scenario: a recorded change to the portal's `for-agents.js` makes the
/// specification's Markdown differ from its source.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[docusaurus]` finding at `docs/spec/kernel.md:1`.
#[test]
fn a_markdown_that_is_not_its_source_is_found_at_the_source() {
    assert_eq!(
        replayed(include_str!("cases/site/md-differs.txt")),
        ["[docusaurus] docs/spec/kernel.md:1"]
    );
}

/// A link in served Markdown that leads nowhere is found at its line.
///
/// Scenario: a recorded change adds a page under `docs/guides/` that links, at
/// its third line, to `spec/kernel.md`, a path written from the root of
/// `docs/` and not from the page's own folder.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[docusaurus]` finding at `docs/guides/planted.md:3`.
#[test]
fn a_link_in_served_markdown_that_leads_nowhere_is_found_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/site/link-from-root.txt")),
        ["[docusaurus] docs/guides/planted.md:3"]
    );
}

/// A page in no sidebar is found at the sidebar.
///
/// Scenario: a recorded change to `site/sidebars.js` leaves a page under
/// `docs/guides/` out of every sidebar.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[docusaurus]` finding at `site/sidebars.js:1`.
#[test]
fn a_page_in_no_sidebar_is_found_at_the_sidebar() {
    assert_eq!(
        replayed(include_str!("cases/site/unlisted.txt")),
        ["[docusaurus] site/sidebars.js:1"]
    );
}

/// `llms.txt` that links the HTML page is found at the plugin.
///
/// Scenario: a recorded change to the portal's `for-agents.js` makes
/// `llms.txt` link the specification's HTML page in place of its Markdown.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `[docusaurus]` findings at `site/for-agents.js:1`: one that
///   `llms.txt` has no link to the page's Markdown, and one that it links to a
///   file that the site does not hold.
#[test]
fn llms_txt_linking_the_html_page_is_found_at_the_plugin() {
    assert_eq!(
        replayed(include_str!("cases/site/llms-link.txt")),
        [
            "[docusaurus] site/for-agents.js:1",
            "[docusaurus] site/for-agents.js:1",
        ]
    );
}

/// `llms-full.txt` that drops a title is found at the source.
///
/// Scenario: a recorded change to the portal's `for-agents.js` makes
/// `llms-full.txt` drop the specification's title.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[docusaurus]` finding at `docs/spec/kernel.md:1`.
#[test]
fn llms_full_txt_that_drops_a_title_is_found_at_the_source() {
    assert_eq!(
        replayed(include_str!("cases/site/llms-full.txt")),
        ["[docusaurus] docs/spec/kernel.md:1"]
    );
}

/// A page served away from its source is found at the source.
///
/// Scenario: two recorded changes: one to the portal's `for-agents.js` writes
/// the Markdown of the folder's page `docs/guides/index.md` away from its
/// source; the other adds `docs/guides/README.md`, which is served as the
/// folder's page.
///
/// Expected behavior:
/// - the first's replay prints what the real run printed, and exits 1, with
///   one `[docusaurus]` finding at `docs/guides/index.md:1`;
/// - the second's replay prints what the real run printed, and exits 1, with
///   one `[docusaurus]` finding at `docs/guides/README.md:1`.
#[test]
fn a_page_served_away_from_its_source_is_found_at_the_source() {
    assert_eq!(
        replayed(include_str!("cases/site/folder-page-lost.txt")),
        ["[docusaurus] docs/guides/index.md:1"]
    );
    assert_eq!(
        replayed(include_str!("cases/site/readme.txt")),
        ["[docusaurus] docs/guides/README.md:1"]
    );
}

/// A slug that moves a page is found at its line, and so are the links it breaks.
///
/// Scenario: a recorded change adds a page under `docs/guides/` whose `slug`,
/// at its second line, serves it at `/start`, and which links, at its seventh
/// line, to the specification by a path from its own folder.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `[docusaurus]` findings, in order, at
///   `docs/guides/planted.md:2` and at line 7.
#[test]
fn a_slug_that_moves_a_page_is_found_at_its_line_and_so_are_the_links_it_breaks() {
    assert_eq!(
        replayed(include_str!("cases/site/slug.txt")),
        [
            "[docusaurus] docs/guides/planted.md:2",
            "[docusaurus] docs/guides/planted.md:7",
        ]
    );
}

/// A lockfile that does not match is a finding.
///
/// Scenario: a recorded change to `site/package.json` that leaves
/// `site/pnpm-lock.yaml` as it was.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[pnpm]` finding at `site/pnpm-lock.yaml:1`.
#[test]
fn a_lockfile_that_does_not_match_is_a_finding() {
    assert_eq!(
        replayed(include_str!("cases/site/lockfile.txt")),
        ["[pnpm] site/pnpm-lock.yaml:1"]
    );
}

/// A page with good links, a folder's page, and a name with a space pass.
///
/// Scenario: three recorded changes, which is what varies: a page under
/// `docs/` whose links resolve, a folder's page, and a page whose file name
/// holds a space.
///
/// Expected behavior:
/// - in each case the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_page_with_good_links_a_folder_s_page_and_a_name_with_a_space_pass() {
    for case in [
        include_str!("cases/site/docs-page.txt"),
        include_str!("cases/site/folder-page.txt"),
        include_str!("cases/site/space-in-name.txt"),
    ] {
        assert_eq!(replayed(case), NONE);
    }
}

/// `doctor` finds another Node, at its pin.
///
/// Scenario: `node --version` reports 26.14.0, another patch of Node 26, and
/// the table of pins in `tools/xtask/Cargo.toml` pins Node at 26.15.1.
///
/// Expected behavior:
/// - `doctor` exits 1;
/// - its one finding is `PIN-001` at `tools/xtask/Cargo.toml:15`, the pin's
///   line, which says both versions, with the fix to install 26.15.1 or to
///   move the pin.
#[test]
fn doctor_finds_another_node_at_its_pin() {
    let fake = Fake::clean().answering("node --version", exits(0, "v26.14.0\n"));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] tools/xtask/Cargo.toml:15: `node --version` reports 26.14.0, and the pin is 26.15.1. — fix: Install Node 26.15.1, and put it on `PATH`. Or set the pin to 26.14.0 in the change that moves the tool to it."
        ]
    );
}

/// `doctor` finds another pnpm, at its pin.
///
/// Scenario: `pnpm --version` reports 10.15.1, and the table of pins in
/// `tools/xtask/Cargo.toml` pins pnpm at 12.26.0.
///
/// Expected behavior:
/// - `doctor` exits 1;
/// - its one finding is `PIN-001` at `tools/xtask/Cargo.toml:16`, the pin's
///   line, which says both versions, with the fix to install 12.26.0 or to
///   move the pin.
#[test]
fn doctor_finds_another_pnpm_at_its_pin() {
    let fake = Fake::clean().answering("pnpm --version", exits(0, "10.15.1\n"));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] tools/xtask/Cargo.toml:16: `pnpm --version` reports 10.15.1, and the pin is 12.26.0. — fix: Install pnpm 12.26.0, and put it on `PATH`. Or set the pin to 10.15.1 in the change that moves the tool to it."
        ]
    );
}

/// `doctor` finds each second home of a version in a project's `package.json`,
/// at its line, and none in the tree's own.
///
/// Scenario: one key is put in a project's manifest after `"private": true`,
/// at line 4 of `site/package.json` and line 3 of `.perch/package.json`, which
/// is what varies: `packageManager` and `devEngines` in `site/package.json`;
/// `engines` stating `pnpm`, on line 5; `packageManager` in
/// `.perch/package.json`; and `engines` stating `node` alone, a range that a
/// published package may promise its users. Beside them, the two manifests as
/// the tree holds them.
///
/// Expected behavior:
/// - each of the first four gives one finding, `PIN-001` at the key's file
///   and line, which names the key and the pins' one home, with the fix to
///   remove the key;
/// - `engines` stating `node` alone gives none, and `doctor` exits 0;
/// - the tree's own manifests give none, and `doctor` exits 0.
#[test]
fn doctor_finds_a_second_home_of_a_version_in_a_project_s_manifest() {
    let perch = (
        "/r/.perch/package.json",
        include_str!("../../../../.perch/package.json"),
    );
    let homed = |(path, text): (&str, &str), key: &str| {
        let text = text.replacen(
            "\"private\": true,\n",
            &format!("\"private\": true,\n{key}"),
            1,
        );
        run(
            "doctor",
            &Fake::clean()
                .with_file(perch.0, perch.1)
                .with_file(path, &text),
        )
    };
    let finding = |at: &str, key: &str| {
        let file = at.split(':').next().unwrap_or_default();
        format!(
            "[PIN-001] {at}: `{key}` in `{file}` names a version of pnpm or of Node beside their one home, `[package.metadata.pins]` of `tools/xtask/Cargo.toml`. — fix: Remove `{key}`, and move a version by changing its pin."
        )
    };
    for (manifest, key, at, named) in [
        (
            SITE_MANIFEST,
            "  \"packageManager\": \"pnpm@12.26.0\",\n",
            "site/package.json:4",
            "packageManager",
        ),
        (
            SITE_MANIFEST,
            "  \"devEngines\": {\"packageManager\": {\"name\": \"pnpm\", \"version\": \"12.26.0\"}},\n",
            "site/package.json:4",
            "devEngines",
        ),
        (
            SITE_MANIFEST,
            "  \"engines\": {\n    \"pnpm\": \"12.26.0\"\n  },\n",
            "site/package.json:5",
            "engines.pnpm",
        ),
        (
            perch,
            "  \"packageManager\": \"pnpm@12.26.0\",\n",
            ".perch/package.json:3",
            "packageManager",
        ),
    ] {
        let run = homed(manifest, key);

        assert_eq!(run.exit, Exit::Findings, "{named}");
        assert_eq!(run.out, [finding(at, named)]);
    }
    let node = homed(
        SITE_MANIFEST,
        "  \"engines\": {\n    \"node\": \">=22\"\n  },\n",
    );
    assert_eq!((node.exit, node.out), (Exit::Clean, Vec::<String>::new()));
    let tree = run("doctor", &Fake::clean().with_file(perch.0, perch.1));
    assert_eq!((tree.exit, tree.out), (Exit::Clean, Vec::<String>::new()));
}

/// `doctor` holds the TypeScript client's promised Node to the floor's pin
/// whole, and finds a second home in its manifest as in the others'.
///
/// Scenario: the client's `package.json` as the tree holds it, then with
/// `engines.node` changed to `>=22.12.0`, then to `>=24.0.0`; then with
/// `engines` removed, which leaves line 1; then with
/// `"packageManager": "pnpm@12.26.0"` put before the package's `"type"`, at
/// its line; the pin `node-floor` is 22.24.0. Each line is found in the
/// manifest's text, by the line that holds the field.
///
/// Expected behavior:
/// - the tree's own gives no finding, and `doctor` exits 0;
/// - each changed range gives one `PIN-001` finding at the line of
///   `"node":`, naming the range and the floor, with the fix to set
///   `>=22.24.0` from the pin;
/// - with no `engines`, the finding is at line 1 and says none is stated;
/// - `packageManager` gives the second home's finding at its line, where
///   `"type"` stood.
#[test]
fn doctor_holds_the_typescript_client_s_node_to_the_floor_s_pin() {
    const CLIENT: &str = "/r/sdk/typescript/package.json";
    let text = include_str!("../../../../sdk/typescript/package.json");
    let doctor = |text: &str| run("doctor", &Fake::clean().with_file(CLIENT, text));
    // The line of the manifest's text, counted from 1, that `holds` says is the field's.
    let line = |holds: &dyn Fn(&str) -> bool| {
        text.lines()
            .position(holds)
            .map(|index| index + 1)
            .expect("the manifest holds the field")
    };
    let node = line(&|line| line.trim_start().starts_with("\"node\":"));
    let kind = line(&|line| line == "  \"type\": \"module\",");
    let fix = "Set `engines.node` to `>=22.24.0`, from the pin `node-floor` of `[package.metadata.pins]` of `tools/xtask/Cargo.toml`; move both together.";

    let tree = doctor(text);
    assert_eq!((tree.exit, tree.out), (Exit::Clean, Vec::<String>::new()));
    for range in [">=22.12.0", ">=24.0.0"] {
        let moved = doctor(&text.replace("\">=22.24.0\"", &format!("\"{range}\"")));

        assert_eq!(moved.exit, Exit::Findings, "{range}");
        assert_eq!(
            moved.out,
            [format!(
                "[PIN-001] sdk/typescript/package.json:{node}: `sdk/typescript/package.json` promises Node `{range}` in `engines.node`, where the oldest Node its suite is run on is 22.24.0. — fix: {fix}"
            )]
        );
    }
    let unstated =
        doctor(&text.replace("  \"engines\": {\n    \"node\": \">=22.24.0\"\n  },\n", ""));
    assert_eq!(
        unstated.out,
        [format!(
            "[PIN-001] sdk/typescript/package.json:1: `sdk/typescript/package.json` is published and states no `engines.node`, the range of Node it promises its users. — fix: {fix}"
        )]
    );
    let homed = doctor(&text.replacen(
        "  \"type\": \"module\",",
        "  \"packageManager\": \"pnpm@12.26.0\",\n  \"type\": \"module\",",
        1,
    ));
    assert_eq!(
        homed.out,
        [format!(
            "[PIN-001] sdk/typescript/package.json:{kind}: `packageManager` in `sdk/typescript/package.json` names a version of pnpm or of Node beside their one home, `[package.metadata.pins]` of `tools/xtask/Cargo.toml`. — fix: Remove `packageManager`, and move a version by changing its pin."
        )]
    );
}

/// `doctor` exits 2 when Node or pnpm is missing.
///
/// Scenario: one of two programs is not on `PATH`, which is what varies:
/// `node`, or `pnpm`.
///
/// Expected behavior:
/// - in each case `doctor` exits 2;
/// - in each case its one tool line says that the program was not found on
///   `PATH`, with the fix to install the version that its pin names.
#[test]
fn doctor_exits_two_when_node_or_pnpm_is_missing() {
    for (program, line) in [
        (
            "node --version",
            "tool `node` failed: The program `node` was not found on `PATH`. — fix: Install Node 26.15.1, and put it on `PATH`.",
        ),
        (
            "pnpm --version",
            "tool `pnpm` failed: The program `pnpm` was not found on `PATH`. — fix: Install pnpm 12.26.0, and put it on `PATH`.",
        ),
    ] {
        let fake = Fake::clean().answering(program, Answer::Missing);

        let run = run("doctor", &fake);

        assert_eq!(run.exit, Exit::ToolFailed);
        assert_eq!(tool_lines(&run.err), [line]);
    }
}
