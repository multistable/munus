// SPDX-License-Identifier: Apache-2.0
//! The generated files: `cargo xtask gen`, `gen --check`, and the stage `gen`
//! of `verify`, which finds a stale file (`[gen]`) and a change that an older
//! client could not read (`OUT-003`), a committed schema rewritten by hand
//! among them. Each case under `cases/gen/` was recorded on a scratch git
//! repository, as `known.rs` reads them; the rest run on the fake machine.

mod examples;

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, heads, run, tool_lines};
use crate::known::{NONE, recorded, replayed};

/// The generator's run with `--check`, as the stage starts it.
const CHECK: &str =
    "cargo run --quiet --message-format json -p munus-wire --example schemas -- --check";

/// The command tree's generator's run with `--check`, as the stage starts it.
const WORDS: &str =
    "cargo run --quiet --message-format json -p munus-cli --example words -- --check";

/// The served profile's generator's run with `--check`, as the stage starts it.
const PROFILE: &str =
    "cargo run --quiet --message-format json -p replay --example profile -- --check";

/// The start of the generator's run with `--base`.
const BASE: &str = "--example schemas -- --base";

/// The note of the stage `gen`.
fn note(err: &[String]) -> Option<&str> {
    err.iter()
        .map(String::as_str)
        .find(|line| line.starts_with("note: `gen` "))
}

/// A schema rewritten by hand after a field is removed is `OUT-003` against the base.
///
/// Scenario: a recorded change removes the field `section` from a word of the
/// description, in the wire's source and its fixtures, and rewrites the
/// committed schema of the description by hand to match; it is judged against
/// `main`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `OUT-003` findings at
///   `crates/wire/schemas/description.v1.json:1`.
#[test]
fn a_schema_rewritten_by_hand_after_a_field_is_removed_is_out_003_against_the_base() {
    assert_eq!(
        replayed(include_str!("cases/gen/by-hand.txt")),
        [
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
        ]
    );
}

/// The finding names the file, the break and the base, and its fix restores the file.
///
/// Scenario: the same recorded change: the field `section` removed, and the
/// committed schema of the description rewritten by hand.
///
/// Expected behavior:
/// - the first finding says that the file breaks a client written against its
///   copy at `main`, and from which commit;
/// - it names the break: the field `section` of the shape's `word` is removed;
/// - its fix restores the file with `git checkout` of the base, naming
///   `crates/wire/schemas/description.v1.json`;
/// - the run prints what the real run printed;
/// - the generator of `munus-wire` ran with `--check` and with `--base`.
#[test]
fn the_finding_names_the_file_the_break_and_the_base_and_restores_the_file() {
    let (fake, args, printed) = recorded(include_str!("cases/gen/by-hand.txt"));

    let run = run(&args, &fake);

    let first = run.out.first().map_or_default(String::as_str);
    assert!(first.contains("The file breaks a client written against its copy at `main`, from `"));
    assert!(first.contains("the shape#`word`.word: the field `section` is removed."));
    assert!(first.contains(" — fix: Restore the file with `git checkout "));
    assert!(first.contains(" -- crates/wire/schemas/description.v1.json`"));
    assert_eq!(run.out, printed);
    assert!(fake.ran(CHECK) && fake.ran(BASE));
}

/// A reason taken out of the registry by hand is `OUT-003`, by the registry's rule.
///
/// Scenario: a recorded change takes the reason `timed_out` out of the
/// committed registry of codes and reasons, by hand.
///
/// Expected behavior:
/// - it gives two findings, in order: `OUT-003` and `[gen]`, both at
///   `crates/wire/registry.v1.json:1`;
/// - the `OUT-003` finding says that the reason "`timed_out`" leaves the
///   registry.
#[test]
fn a_reason_taken_out_of_the_registry_by_hand_is_out_003_by_the_registry_s_rule() {
    let (fake, args, _) = recorded(include_str!("cases/gen/registry-by-hand.txt"));
    let run = run(&args, &fake);

    assert_eq!(
        heads(&run.out),
        [
            "[OUT-003] crates/wire/registry.v1.json:1",
            "[gen] crates/wire/registry.v1.json:1",
        ]
    );
    assert!(run.out[0].contains("the reason \"timed_out\" leaves the registry."));
}

/// The notice reworded in a copy, or in its one source, leaves a copy stale.
///
/// Scenario: two recorded changes: one rewords the notice in its copy in
/// `models/reference/README.md`, and the other rewords it in its one source, in
/// `docs/spec/index.md`.
///
/// Expected behavior:
/// - the first's replay prints what the real run printed, and exits 1, with
///   one `[gen]` finding at `models/reference/README.md:1`;
/// - the second's replay prints what the real run printed, and exits 1, with
///   two `[gen]` findings, at the first line of `models/reference/README.md`
///   and of `site/docusaurus.config.js`.
#[test]
fn the_notice_reworded_in_a_copy_or_in_its_one_source_leaves_a_copy_stale() {
    assert_eq!(
        replayed(include_str!("cases/gen/notice-reworded.txt")),
        ["[gen] models/reference/README.md:1"]
    );
    assert_eq!(
        replayed(include_str!("cases/gen/notice-source-reworded.txt")),
        [
            "[gen] models/reference/README.md:1",
            "[gen] site/docusaurus.config.js:1"
        ]
    );
}

/// A generated file that is deleted is stale, and a break against the base.
///
/// Scenario: a recorded change deletes the committed registry of codes and
/// reasons.
///
/// Expected behavior:
/// - it gives four findings, in order: `GUIDE-001` at
///   `crates/wire/AGENTS.md:60`, the hub's link to the file; `OUT-003` and
///   `[gen]` at `crates/wire/registry.v1.json:1`; and `[rustc]` at
///   `crates/wire/tests/wire/schemas.rs:26`, a test that reads the file;
/// - the `OUT-003` finding says that the file is removed.
#[test]
fn a_generated_file_deleted_is_stale_and_a_break_against_the_base() {
    let (fake, args, _) = recorded(include_str!("cases/gen/removed.txt"));
    let run = run(&args, &fake);

    assert_eq!(
        heads(&run.out),
        [
            "[GUIDE-001] crates/wire/AGENTS.md:60",
            "[OUT-003] crates/wire/registry.v1.json:1",
            "[gen] crates/wire/registry.v1.json:1",
            "[rustc] crates/wire/tests/wire/schemas.rs:26",
        ]
    );
    assert!(run.out[1].contains("the file is removed"));
}

/// A field removed, with its schema left as it was, is `OUT-003` against the sources.
///
/// Scenario: a recorded change removes the field `section` from a word of the
/// description, in the wire's source and its fixtures, and leaves the committed
/// schema as it was.
///
/// Expected behavior:
/// - it gives two `OUT-003` findings at
///   `crates/wire/schemas/description.v1.json:1`;
/// - each says that the sources now give a file that breaks a client written
///   against the committed one;
/// - the generator was not run with `--base`.
#[test]
fn a_field_removed_and_its_schema_left_as_it_was_is_out_003_against_the_sources() {
    let (fake, args, _) = recorded(include_str!("cases/gen/unregenerated.txt"));
    let run = run(&args, &fake);

    assert_eq!(
        heads(&run.out),
        [
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
        ]
    );
    assert!(run.out.iter().all(|line| line.contains(
        "The sources now give a file that breaks a client written against the committed one:"
    )));
    assert!(!fake.ran(BASE));
}

/// A change of words left ungenerated is a stale file.
///
/// Scenario: a recorded change rewords the wire's source of the description,
/// and leaves its schema as it was.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[gen]` finding at `crates/wire/schemas/description.v1.json:1`.
#[test]
fn a_change_of_words_left_ungenerated_is_a_stale_file() {
    assert_eq!(
        replayed(include_str!("cases/gen/stale.txt")),
        ["[gen] crates/wire/schemas/description.v1.json:1"]
    );
}

/// A change of words, generated and committed, passes against the base.
///
/// Scenario: a recorded change rewords the wire's source of the description,
/// and commits the schema that the generator writes from it.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the generator ran with `--base`;
/// - the note of `gen` says that the change touches
///   `crates/wire/schemas/description.v1.json`, judged against its copy at
///   `main`.
#[test]
fn a_change_of_words_generated_and_committed_passes_against_the_base() {
    let (fake, args, _) = recorded(include_str!("cases/gen/reworded.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert!(fake.ran(BASE));
    assert!(note(&run.err).is_some_and(|line| line.contains(
        "the change touches `crates/wire/schemas/description.v1.json`, each judged against its copy at `main`"
    )));
}

/// In a repository with no commit, nothing is held against a base, and the note says so.
///
/// Scenario: a recorded run of `verify --fast` in a repository that holds no
/// commit.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the generator of `munus-wire` ran with `--check`, and never with
///   `--base`;
/// - no command line names `no commit` as a base, since git refuses
///   `ls-tree` or `show` of it;
/// - the note of `gen` ends by saying that the repository holds no commit, so
///   no generated file was held against a base.
#[test]
fn in_a_repository_with_no_commit_nothing_is_held_against_a_base_and_the_note_says_so() {
    let (fake, args, _) = recorded(include_str!("cases/gen/no-commit.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert!(fake.ran(CHECK) && !fake.ran(BASE));
    // A repository with no commit has none to ask git for: a real git
    // refuses `ls-tree` or `show` of one, which would be a failed tool.
    assert_eq!(fake.lines("no commit"), Vec::<String>::new());
    assert!(note(&run.err).is_some_and(|line| line.ends_with(
        "The repository holds no commit, so no generated file was held against a base."
    )));
}

/// On a base of `HEAD`, the uncommitted change is held, and the note says so.
///
/// Scenario: a recorded run against the base `HEAD`, in which an uncommitted
/// change takes the reason `timed_out` out of the committed registry.
///
/// Expected behavior:
/// - it gives two findings, in order: `OUT-003` and `[gen]`, both at
///   `crates/wire/registry.v1.json:1`;
/// - the `OUT-003` finding names the file's copy at `HEAD`;
/// - the note of `gen` ends by saying that the base is `HEAD`, so only the
///   uncommitted change is held.
#[test]
fn on_a_base_of_head_the_uncommitted_change_is_held_and_the_note_says_so() {
    let (fake, args, _) = recorded(include_str!("cases/gen/base-head.txt"));

    let run = run(&args, &fake);

    assert_eq!(
        heads(&run.out),
        [
            "[OUT-003] crates/wire/registry.v1.json:1",
            "[gen] crates/wire/registry.v1.json:1",
        ]
    );
    assert!(run.out[0].contains("its copy at `HEAD`"));
    assert!(note(&run.err).is_some_and(|line| {
        line.ends_with("The base is `HEAD`, so only the uncommitted change is held.")
    }));
}

/// A base that git cannot read is a tool failure of git, which names what was not held.
///
/// Scenario: a recorded change removes the field `section` and rewrites the
/// committed schema of the description by hand, and git exits 128 when asked
/// for the base's copy of the files.
///
/// Expected behavior:
/// - `verify --fast` exits 2, and prints no finding, as the real run did;
/// - a tool line says that `git` failed, and that
///   `crates/wire/schemas/description.v1.json` was not held against the base;
/// - the generator was not run with `--base`.
#[test]
fn a_base_that_git_cannot_read_is_git_s_failure_naming_what_was_not_held() {
    let (fake, args, printed) = recorded(include_str!("cases/gen/unreadable.txt"));

    let run = run(&args, &fake);

    assert_eq!((run.exit, run.out.clone()), (Exit::ToolFailed, printed));
    let failed = tool_lines(&run.err);
    assert!(
        failed
            .iter()
            .any(|line| line.starts_with("tool `git` failed: ")
                && line.contains(
                    "So `crates/wire/schemas/description.v1.json` was not held against the base."
                )),
        "{failed:?}"
    );
    assert!(!fake.ran(BASE));
}

/// Outside a git repository, each generator is checked, and no file is held against a base.
///
/// Scenario: the clean machine stands outside a git repository, so the changed
/// set is unknown.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the generators of `munus-wire` and of `munus-cli` each ran once with
///   `--check`;
/// - no generator ran with `--base`;
/// - the note of `gen` says that it ran with 0 findings and 0 failed tools,
///   that it ran `munus-wire schemas`, `munus-wire reasons`,
///   `munus-api-a2a extensions`, `munus-api-a2a tables`, `munus-cli`,
///   `replay schema`, `replay profile`, `xtask hubs` and `xtask copies` with
///   `--check`, and that, the changed set being unknown, no generated file was
///   held against a base.
#[test]
fn outside_a_git_repository_each_generator_is_checked_and_none_is_held_against_a_base() {
    let fake = Fake::clean();

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!((fake.lines(CHECK).len(), fake.lines(WORDS).len()), (1, 1));
    assert!(!fake.ran(BASE));
    assert_eq!(
        note(&run.err).map(|line| line.split_once(" s, ").map(|(_, rest)| rest.to_owned())),
        Some(Some("with 0 finding(s) and 0 failed tool(s). It ran `munus-wire schemas`, `munus-wire reasons`, `munus-api-a2a extensions`, `munus-api-a2a tables`, `munus-cli`, `replay schema`, `replay profile`, `xtask hubs`, `xtask copies` with `--check`. The changed set is unknown, so no generated file was held against a base.".to_owned()))
    );
}

/// A change to none of a generator's paths does not run it.
///
/// Scenario: in git, the change against `main` modifies a file of the model
/// `models/reference`, and nothing else.
///
/// Expected behavior:
/// - no generator's example ran;
/// - the note of `gen` says that it did not run, since the change touches no
///   generator's sources or files and not the workspace's build.
#[test]
fn a_change_to_none_of_a_generator_s_paths_does_not_run_it() {
    let fake = Fake::clean().in_git("M\0models/reference/kernel/admit.py\0", "");

    let run = run("verify --fast", &fake);

    assert!(!fake.ran("--example"));
    assert_eq!(
        note(&run.err),
        Some(
            "note: `gen` did not run. The change touches no generator's sources or files and not the workspace's build."
        )
    );
}

/// A change to the workspace's build or to a source checks the generator, and holds nothing against a base.
///
/// Scenario: in git, a change of one path, which is what varies: `Cargo.lock`,
/// or a source file of `wire`.
///
/// Expected behavior:
/// - in each case the generator of `munus-wire` ran once with `--check`;
/// - in each case it never ran with `--base`;
/// - in each case the note of `gen` ends by saying that the change rewrites no
///   file that a generator holds against its base.
#[test]
fn a_change_to_the_workspace_s_build_or_a_source_checks_the_generator_and_holds_nothing() {
    for path in ["Cargo.lock", "crates/wire/src/describe.rs"] {
        let fake = Fake::clean().in_git(&format!("M\0{path}\0"), "");

        let run = run("verify --fast", &fake);

        assert_eq!(fake.lines(CHECK).len(), 1, "{path}");
        assert!(!fake.ran(BASE), "{path}");
        assert!(
            note(&run.err).is_some_and(|line| line
                .ends_with("The change rewrites no file that a generator holds against its base.")),
            "{path}"
        );
    }
}

/// A change to any path the served profile watches checks the profile, beside the generators that
/// watch that path too.
///
/// Scenario: in git, a change of one path, which is what varies: a source of `replay`, a source of
/// `wire`, the kit's list of the vectors that pass through the machine, or the specification.
///
/// Expected behavior:
/// - in each case the generator `replay profile` ran once with `--check`;
/// - the generator `munus-wire schemas` ran for the source of `wire` alone, and that of
///   `munus-cli` for the specification alone.
#[test]
fn a_change_to_a_path_the_served_profile_watches_checks_the_profile() {
    let cases = [
        ("tools/replay/src/profile.rs", false, false),
        ("crates/wire/src/lib.rs", true, false),
        ("spec/machine-passed.txt", false, false),
        ("docs/spec/kernel.md", false, true),
    ];
    for (path, wire, words) in cases {
        let fake = Fake::clean().in_git(&format!("M\0{path}\0"), "");

        run("verify --fast", &fake);

        assert_eq!(fake.lines(PROFILE).len(), 1, "{path}");
        assert_eq!((fake.ran(CHECK), fake.ran(WORDS)), (wire, words), "{path}");
    }
}

/// A generator that does not build is the compiler's finding, and no tool failure.
///
/// Scenario: in git, a change to `crates/wire/src/describe.rs`, and the
/// generator of `munus-wire` exits 101 with the compiler's `E0425` at that
/// file's ninth line.
///
/// Expected behavior:
/// - its one finding is `[E0425]` at `crates/wire/src/describe.rs:9`;
/// - it reports no tool failure.
#[test]
fn a_generator_that_does_not_build_is_the_compiler_s_finding_and_no_failed_tool() {
    let message = r#"{"reason":"compiler-message","message":{"level":"error","code":{"code":"E0425"},"message":"cannot find value `x` in this scope","spans":[{"file_name":"crates/wire/src/describe.rs","line_start":9,"is_primary":true}],"children":[],"rendered":"error[E0425]"}}"#;
    let fake = Fake::clean()
        .in_git("M\0crates/wire/src/describe.rs\0", "")
        .answering(CHECK, exits(101, &format!("{message}\n")));

    let run = run("verify --fast", &fake);

    assert_eq!(heads(&run.out), ["[E0425] crates/wire/src/describe.rs:9"]);
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// What cargo printed when the generator of `munus-wire` was run and cargo's
/// own lint, denied in the workspace, stopped its build: a build script with
/// a dependency it does not use.
const STOPPED: &str = "error: unused dependency `memchr`
  --> crates/wire/Cargo.toml:28:1
   |
28 | memchr = \"2.8.3\"
   | ^^^^^^^^^^^^^^^^
   |
   = note: `cargo::unused_dependencies` is set to `deny` in `[lints]`
help: consider removing the dependency on `memchr`
error: could not finalize `munus-wire` (manifest) due to 1 previous error
";

/// A generator whose build a denied lint of cargo's stops is the lint's finding, and no tool failure.
///
/// Scenario: in git, a change to a source file of `wire`, and the generator of
/// `munus-wire` exits 101, cargo's `unused_dependencies` stopping its build at
/// a dependency `memchr` that nothing uses.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - it prints one finding, `[cargo::unused_dependencies]` at
///   `crates/wire/Cargo.toml:28`, with cargo's help as its fix;
/// - it reports no tool failure.
#[test]
fn a_generator_whose_build_a_denied_cargo_lint_stops_is_the_lint_s_finding_and_no_failed_tool() {
    let fake = Fake::clean()
        .in_git("M\0crates/wire/src/describe.rs\0", "")
        .answering(CHECK, Answer::Exits(101, String::new(), STOPPED.to_owned()));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[cargo::unused_dependencies] crates/wire/Cargo.toml:28: Unused dependency `memchr`. — fix: Consider removing the dependency on `memchr`."
        ]
    );
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// A generator that fails without a line is its own tool failure.
///
/// Scenario: outside git, the generator of `munus-wire` exits 2, printing on
/// standard error that the copy is not JSON, with no place.
///
/// Expected behavior:
/// - `verify --fast` exits 2;
/// - its one tool line says that `munus-wire` failed, since `cargo run` ended
///   with code 2 and reported no finding, quotes what it printed, and gives the
///   fix to run the generator alone.
#[test]
fn a_generator_that_fails_without_a_line_is_its_failed_tool() {
    let fake = Fake::clean().answering(
        CHECK,
        Answer::Exits(2, String::new(), "error: the copy is not JSON\n".to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `munus-wire` failed: `cargo run` ended with code 2 and reported no finding. It printed: error: the copy is not JSON. — fix: Run `cargo run --quiet --message-format json -p munus-wire --example schemas -- --check` alone to read the whole of its output, and correct what stops it."
        ]
    );
}

/// `gen` writes, and names each file it wrote.
///
/// Scenario: a recorded run of `cargo xtask gen` on a tree whose wire sources
/// changed, so that the generator of `munus-wire` writes the description's
/// schema.
///
/// Expected behavior:
/// - `gen` exits 0 and prints no finding;
/// - the note of `munus-wire` says that it ran with 0 findings and 0 failed
///   tools, and wrote `crates/wire/schemas/description.v1.json`.
#[test]
fn gen_writes_and_names_each_file_it_wrote() {
    let (fake, args, _) = recorded(include_str!("cases/gen/gen-writes.txt"));

    let run = run(&args, &fake);

    assert_eq!((run.exit, run.out.clone()), (Exit::Clean, Vec::new()));
    assert!(run.err.iter().any(|line| line.starts_with("note: `munus-wire schemas` ran in ")
        && line.ends_with(
            "with 0 finding(s) and 0 failed tool(s). It wrote `crates/wire/schemas/description.v1.json`."
        )));
}

/// `gen` on a fresh tree writes nothing, and says so.
///
/// Scenario: a recorded run of `cargo xtask gen` on a tree whose generated
/// files are what their generators write.
///
/// Expected behavior:
/// - `gen` exits 0 and prints no finding;
/// - the note of each generator, `munus-wire schemas`, `munus-wire reasons`,
///   `munus-api-a2a extensions`, `munus-api-a2a tables`, `munus-cli`,
///   `replay schema`, `replay profile`, `xtask hubs` and `xtask copies`, says
///   that it wrote nothing, since every file it generates was already what it
///   writes;
/// - a note says that `gen` ran 9 generators.
#[test]
fn gen_on_a_fresh_tree_writes_nothing_and_says_so() {
    let (fake, args, _) = recorded(include_str!("cases/gen/gen-fresh.txt"));

    let run = run(&args, &fake);

    assert_eq!((run.exit, run.out.clone()), (Exit::Clean, Vec::new()));
    for generator in [
        "munus-wire schemas",
        "munus-wire reasons",
        "munus-api-a2a extensions",
        "munus-api-a2a tables",
        "munus-cli",
        "replay schema",
        "replay profile",
        "xtask hubs",
        "xtask copies",
    ] {
        assert!(
            run.err.iter().any(
                |line| line.starts_with(&format!("note: `{generator}` ran in "))
                    && line.ends_with(
                        "It wrote nothing: every file it generates was already what it writes."
                    )
            ),
            "{generator}: {:?}",
            run.err
        );
    }
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `gen` ran 9 generator(s) in "))
    );
}

/// A change to the specification's words, left ungenerated, is a stale table.
///
/// Scenario: a recorded change to the words of `docs/spec/kernel.md`, which
/// leaves the table of words of `cli` as it was.
///
/// Expected behavior:
/// - it prints one finding, `[gen]` at `crates/cli/cli/src/words.rs:1`, which
///   says that the file is not what the generator `munus-cli` writes, with the
///   fix to run `cargo xtask gen` and commit what it writes;
/// - the generator of `munus-cli` ran with `--check`;
/// - the generator of `munus-wire` ran neither with `--check` nor with
///   `--base`.
#[test]
fn a_change_to_the_specification_s_words_left_ungenerated_is_a_stale_table() {
    let (fake, args, _) = recorded(include_str!("cases/gen/words-stale.txt"));

    let run = run(&args, &fake);

    assert_eq!(
        run.out,
        [
            "[gen] crates/cli/cli/src/words.rs:1: The file is not what the generator `munus-cli` writes from the sources as they stand. — fix: Run `cargo xtask gen`, and commit what it writes."
        ]
    );
    assert!(fake.ran(WORDS) && !fake.ran(CHECK) && !fake.ran(BASE));
}

/// `gen --check` names a stale table of words.
///
/// Scenario: a recorded run of `cargo xtask gen --check` on a tree whose
/// specification's words changed, and whose table of words was not
/// generated again.
///
/// Expected behavior:
/// - `gen --check` exits 1;
/// - its one finding is `[gen]` at `crates/cli/cli/src/words.rs:1`;
/// - the generators of `munus-wire` and of `munus-cli` both ran with
///   `--check`.
#[test]
fn gen_check_names_a_stale_table_of_words() {
    let (fake, args, _) = recorded(include_str!("cases/gen/words-check-stale.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(heads(&run.out), ["[gen] crates/cli/cli/src/words.rs:1"]);
    assert!(fake.ran(CHECK) && fake.ran(WORDS));
}

/// `gen` writes the table of words, and names it.
///
/// Scenario: a recorded run of `cargo xtask gen` on a tree whose
/// specification's words changed.
///
/// Expected behavior:
/// - `gen` exits 0 and prints no finding;
/// - the note of `munus-cli` says that it wrote `crates/cli/cli/src/words.rs`.
#[test]
fn gen_writes_the_table_of_words_and_names_it() {
    let (fake, args, _) = recorded(include_str!("cases/gen/words-gen-writes.txt"));

    let run = run(&args, &fake);

    assert_eq!((run.exit, run.out.clone()), (Exit::Clean, Vec::new()));
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `munus-cli` ran in ")
                && line.ends_with("It wrote `crates/cli/cli/src/words.rs`."))
    );
}

/// A change to the specification alone checks the words, and not the wire.
///
/// Scenario: in git, the change against `main` modifies `docs/spec/kernel.md`,
/// and nothing else.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the generator of `munus-cli` ran once with `--check`;
/// - the generator `munus-wire schemas` ran neither with `--check` nor with
///   `--base`;
/// - the note of `gen` says that it ran `munus-wire reasons`, whose pages link the
///   specification's sections, `munus-cli` and `replay profile`, whose table is in
///   the specification, with `--check`.
#[test]
fn a_change_to_the_specification_alone_checks_the_words_and_not_the_wire() {
    let fake = Fake::clean().in_git("M\0docs/spec/kernel.md\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(fake.lines(WORDS).len(), 1);
    assert!(!fake.ran(CHECK) && !fake.ran(BASE));
    assert!(note(&run.err).is_some_and(|line| {
        line.contains("It ran `munus-wire reasons`, `munus-cli`, `replay profile` with `--check`.")
    }));
}

/// `gen` refuses a change that an older client could not read, and writes nothing.
///
/// Scenario: a recorded run of `cargo xtask gen` on a tree whose wire sources
/// take the field `section` out of a word of the description, which the
/// command tree still passes to `Word::new`.
///
/// Expected behavior:
/// - `gen` exits 1;
/// - it gives three findings, in order: `[E0061]` at
///   `crates/cli/cli/src/describe/lookup.rs:149`, since the generator of
///   `munus-cli` does not build, and two `OUT-003` at
///   `crates/wire/schemas/description.v1.json:1`;
/// - the note of `munus-wire` says that it ran with 2 findings and 0 failed
///   tools, and wrote nothing;
/// - the note of `munus-cli` says that it ran with 1 finding and 0 failed
///   tools, and wrote nothing;
/// - it reports no tool failure.
#[test]
fn gen_refuses_a_change_an_older_client_could_not_read_and_writes_nothing() {
    let (fake, args, _) = recorded(include_str!("cases/gen/gen-refuses.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Findings);
    // The command tree calls `Word::new` with the section that the change
    // takes out, so its generator does not build: the compiler's finding,
    // and no failed tool.
    assert_eq!(
        heads(&run.out),
        [
            "[E0061] crates/cli/cli/src/describe/lookup.rs:149",
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
        ]
    );
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `munus-wire schemas` ")
                && line.ends_with("with 2 finding(s) and 0 failed tool(s). It wrote nothing."))
    );
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `munus-cli` ")
                && line.ends_with("with 1 finding(s) and 0 failed tool(s). It wrote nothing."))
    );
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// `gen --check` finds a stale file, and names the command that mends it.
///
/// Scenario: a recorded run of `cargo xtask gen --check` on a tree whose wire
/// sources changed, and whose description's schema was not generated again.
///
/// Expected behavior:
/// - `gen --check` exits 1;
/// - it prints one finding, `[gen]` at
///   `crates/wire/schemas/description.v1.json:1`, which says that the file is
///   not what the generator `munus-wire` writes, with the fix to run
///   `cargo xtask gen` and commit what it writes;
/// - the generator of `munus-wire` ran with `--check`.
#[test]
fn gen_check_finds_a_stale_file_and_names_the_command_that_mends_it() {
    let (fake, args, _) = recorded(include_str!("cases/gen/check-stale.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[gen] crates/wire/schemas/description.v1.json:1: The file is not what the generator `munus-wire schemas` writes from the sources as they stand. — fix: Run `cargo xtask gen`, and commit what it writes."
        ]
    );
    assert!(fake.ran(CHECK));
}

/// `gen --check` on a fresh tree is clean.
///
/// Scenario: a recorded run of `cargo xtask gen --check` on a tree whose
/// generated files are what their generators write.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn gen_check_on_a_fresh_tree_is_clean() {
    assert_eq!(replayed(include_str!("cases/gen/check-fresh.txt")), NONE);
}
