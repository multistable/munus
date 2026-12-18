// SPDX-License-Identifier: Apache-2.0
//! The portal's build as a stage of `verify`: which changes run it, each fault
//! that it prints with a case that must fail and the controls that pass, and
//! the pins of Node and pnpm in `site/package.json`, which `doctor` checks.
//! Each case under `cases/site/` was recorded on a scratch git repository, a
//! copy of the tree with one planted fault, run through `cargo xtask verify`;
//! it is read and replayed as the known findings' cases are.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, SITE_MANIFEST, exits, heads, run, tool_lines};
use crate::known::{NONE, recorded, replayed};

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
///   to install the Node and pnpm that `engines` of `site/package.json` names.
#[test]
fn a_missing_pnpm_is_a_failed_tool_with_the_pin_s_fix() {
    let fake = Fake::clean().answering("pnpm install", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `pnpm` failed: The program `pnpm` was not found on `PATH`. — fix: Install the Node and pnpm that `site/package.json`'s `engines` names; `cargo xtask doctor` shows the versions."
        ]
    );
}

/// A missing Node is a tool failure, with the pin's fix.
///
/// Scenario: outside git, `pnpm install` exits 127, saying, as pnpm 10.15.1
/// did with no Node on `PATH`, that `node` is no such file.
///
/// Expected behavior:
/// - `verify --fast` exits 2;
/// - its one tool line says that `pnpm install` ended with code 127, quotes
///   what it printed, and gives the fix to install the Node and pnpm that
///   `engines` names;
/// - the portal's build did not run.
#[test]
fn a_missing_node_is_a_failed_tool_with_the_pin_s_fix() {
    // What pnpm 10.15.1, a script of Node's, answered with no Node on `PATH`.
    let without_node = Answer::Exits(
        127,
        String::new(),
        "env: node: No such file or directory\n".to_owned(),
    );
    let fake = Fake::clean().answering("pnpm install", without_node);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `pnpm` failed: `pnpm install` ended with code 127. It printed: env: node: No such file or directory. — fix: Install the Node and pnpm that `site/package.json`'s `engines` names; `cargo xtask doctor` shows the versions."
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

/// A Node outside the pin stops the install, and is a tool failure.
///
/// Scenario: a recorded change to `site/package.json` whose `engines` admit
/// no Node in use, so that `pnpm install` stops with
/// `ERR_PNPM_UNSUPPORTED_ENGINE`.
///
/// Expected behavior:
/// - `verify` exits 2;
/// - the real run printed no finding;
/// - its one tool line says that `pnpm install` ended with code 1, quotes the
///   error, and gives the fix to install the Node and pnpm that `engines`
///   names.
#[test]
fn a_node_outside_the_pin_stops_the_install_and_is_a_failed_tool() {
    let (fake, args, printed) = recorded(include_str!("cases/site/engine.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(printed, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `pnpm` failed: `pnpm install` ended with code 1. It printed: ERR_PNPM_UNSUPPORTED_ENGINE Unsupported environment (bad pnpm and/or Node.js version). — fix: Install the Node and pnpm that `site/package.json`'s `engines` names; `cargo xtask doctor` shows the versions."
        ]
    );
}

/// `doctor` finds a Node outside the range, at its pin.
///
/// Scenario: `node --version` reports 27.0.1, and `site/package.json` pins
/// Node at `>=26.0.0 <27`.
///
/// Expected behavior:
/// - `doctor` exits 1;
/// - its one finding is `PIN-001` at `site/package.json:8`, the pin's line,
///   which says both, with the fix to install a Node that the range admits or
///   to move the range.
#[test]
fn doctor_finds_a_node_outside_the_range_at_its_pin() {
    let fake = Fake::clean().answering("node --version", exits(0, "v27.0.1\n"));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] site/package.json:8: `node --version` reports 27.0.1, and the pin is >=26.0.0 <27. — fix: Install a Node that `>=26.0.0 <27` admits, and put it on `PATH`. Or set `engines.node` in `site/package.json` to a range that admits 27.0.1 in the change that moves the tool to it."
        ]
    );
}

/// `doctor` finds another pnpm, at its pin.
///
/// Scenario: `pnpm --version` reports 10.16.0, and `site/package.json` pins
/// pnpm at 10.15.1.
///
/// Expected behavior:
/// - `doctor` exits 1;
/// - its one finding is `PIN-001` at `site/package.json:9`, the pin's line,
///   which says both versions, with the fix to install 10.15.1 or to move the
///   pin.
#[test]
fn doctor_finds_another_pnpm_at_its_pin() {
    let fake = Fake::clean().answering("pnpm --version", exits(0, "10.16.0\n"));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] site/package.json:9: `pnpm --version` reports 10.16.0, and the pin is 10.15.1. — fix: Install pnpm 10.15.1, and put it on `PATH`. Or set `engines.pnpm` and `packageManager` to 10.16.0 in the change that moves the tool to it."
        ]
    );
}

/// `doctor` finds a `packageManager` that names another pnpm.
///
/// Scenario: `packageManager` in `site/package.json` names `pnpm@10.16.0`,
/// and `engines.pnpm` pins 10.15.1.
///
/// Expected behavior:
/// - `doctor` exits 1;
/// - its one finding is `PIN-001` at `site/package.json:6`, the line of
///   `packageManager`, with the fix to set it to `pnpm@10.15.1`.
#[test]
fn doctor_finds_a_package_manager_that_names_another_pnpm() {
    let manifest = SITE_MANIFEST.1.replace(
        "\"packageManager\": \"pnpm@10.15.1\"",
        "\"packageManager\": \"pnpm@10.16.0\"",
    );
    let fake = Fake::clean().with_file(SITE_MANIFEST.0, &manifest);

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] site/package.json:6: `packageManager` is `pnpm@10.16.0`, and `engines.pnpm` pins 10.15.1. — fix: Set `packageManager` to `pnpm@10.15.1`, so that both name one version."
        ]
    );
}

/// `doctor` finds a range of Node that it cannot read.
///
/// Scenario: `engines.node` in `site/package.json` is `^26.0.0`, which is not of
/// the form `>=X.Y.Z <N`.
///
/// Expected behavior:
/// - `doctor` exits 1;
/// - its one finding is `PIN-001` at `site/package.json:8`, which says that the
///   pin cannot be read, with the fix to write it in the form that `doctor`
///   reads.
#[test]
fn doctor_finds_a_node_range_it_cannot_read() {
    let manifest = SITE_MANIFEST
        .1
        .replace("\"node\": \">=26.0.0 <27\"", "\"node\": \"^26.0.0\"");
    let fake = Fake::clean().with_file(SITE_MANIFEST.0, &manifest);

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] site/package.json:8: The pin of `node` cannot be read: `^26.0.0` is not of the form `>=X.Y.Z <N`. — fix: Write the pin as `>=X.Y.Z <N`, the form that `doctor` reads."
        ]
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
            "tool `node` failed: The program `node` was not found on `PATH`. — fix: Install a Node that `>=26.0.0 <27` admits, and put it on `PATH`.",
        ),
        (
            "pnpm --version",
            "tool `pnpm` failed: The program `pnpm` was not found on `PATH`. — fix: Install pnpm 10.15.1, and put it on `PATH`.",
        ),
    ] {
        let fake = Fake::clean().answering(program, Answer::Missing);

        let run = run("doctor", &fake);

        assert_eq!(run.exit, Exit::ToolFailed);
        assert_eq!(tool_lines(&run.err), [line]);
    }
}
