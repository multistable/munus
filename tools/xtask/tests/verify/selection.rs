// SPDX-License-Identifier: Apache-2.0
//! What a change of some crates runs, on spike 0-18's stand-in workspace as
//! `cargo metadata --no-deps` describes it: the doc tests leave out a crate
//! with no library, and `dependents`, let in, compiles the crates that depend
//! on a changed one. Each compiler's and cargo's output here is what they
//! printed there, cut to the fields `verify` reads. The modules beside it hold
//! what the stages that run tests run, and with what.

use xtask::changed::{self, Base};
use xtask::context::Context;
use xtask::finding::{Exit, ToolFailure};
use xtask::render::Format;
use xtask::stage::Scope;
use xtask::stages::dependents::Dependents;
use xtask::stages::graph::Graph;

use crate::fake::{Answer, Fake, MANIFEST, Run, exits, run};

mod floor;
mod kit;
mod objects;
mod postgres;
mod pytest;
mod reads;
mod replay;
mod rewrite;
mod sdk;
mod steps;
mod switched;

/// The tree's tool and the four stand-ins: `kernel`, `store` on it,
/// `store-embedded` on both, and the host `server`, a binary alone, on all
/// three.
fn stand_ins() -> String {
    let pins = r#""metadata":{"pins":{"ast-grep":"0.51.3","cargo-nextest":"0.9.152","uv":"0.13.6","reuse":"6.3.0"}}"#;
    let on = |name: &str, folder: &str| {
        format!(r#"{{"name":"{name}","kind":null,"path":"/r/crates/{folder}"}}"#)
    };
    let kernel = on("kernel", "contexts/plane/domain/kernel");
    let store = on("store", "contexts/plane/ports/store");
    let embedded = on(
        "store-embedded",
        "contexts/plane/infrastructure/store-embedded",
    );
    format!(
        r#"{{"packages":[
        {{"name":"xtask","manifest_path":"{MANIFEST}","dependencies":[],"targets":[{{"kind":["lib"]}},{{"kind":["bin"]}},{{"kind":["test"]}}],{pins}}},
        {{"name":"kernel","manifest_path":"/r/crates/contexts/plane/domain/kernel/Cargo.toml","dependencies":[],"targets":[{{"kind":["lib"]}}]}},
        {{"name":"store","manifest_path":"/r/crates/contexts/plane/ports/store/Cargo.toml","dependencies":[{kernel}],"targets":[{{"kind":["lib"]}}]}},
        {{"name":"store-embedded","manifest_path":"/r/crates/contexts/plane/infrastructure/store-embedded/Cargo.toml","dependencies":[{kernel},{{"name":"rusqlite","kind":null}},{store}],"targets":[{{"kind":["lib"]}}]}},
        {{"name":"server","manifest_path":"/r/crates/hosts/server/Cargo.toml","dependencies":[{kernel},{store},{embedded}],"targets":[{{"kind":["bin"]}}]}}],
        "workspace_root":"/r","target_directory":"/r/target","version":1}}"#
    )
}

const KERNEL: &str = "crates/contexts/plane/domain/kernel/src/lib.rs";
const STORE: &str = "crates/contexts/plane/ports/store/src/lib.rs";
const SERVER: &str = "crates/hosts/server/src/main.rs";

/// The stand-in workspace in git, with `paths` changed against `main`; each
/// stand-in's manifest inherits the workspace's lints, as `inheritance` reads,
/// and cargo refuses the doc tests of `server` alone, as it did there.
fn changed(paths: &[&str]) -> Fake {
    let tracked: String = paths
        .iter()
        .map(|path| ["M\0", path, "\0"].concat())
        .collect();
    let refused = Answer::Exits(
        101,
        String::new(),
        "error: no library targets found in package `server`\n".to_owned(),
    );
    let mut fake = Fake::clean()
        .answering("cargo metadata", exits(0, &stand_ins()))
        .answering("cargo test --doc -p server", refused)
        .in_git(&tracked, "");
    for folder in [
        "contexts/plane/domain/kernel",
        "contexts/plane/ports/store",
        "contexts/plane/infrastructure/store-embedded",
        "hosts/server",
    ] {
        fake = fake.with_file(
            &format!("/r/crates/{folder}/Cargo.toml"),
            "[package]\nname = \"stand-in\"\n\n[lints]\nworkspace = true\n",
        );
    }
    fake
}

/// What `cargo check` printed after the kernel's `label` was renamed: the
/// host's import, once for its binary and once for its tests.
const UNRESOLVED: &str = r#"{"reason":"compiler-message","target":{"src_path":"/r/crates/hosts/server/src/main.rs"},"message":{"level":"error","code":{"code":"E0432"},"message":"unresolved import `kernel::label`","spans":[{"file_name":"crates/hosts/server/src/main.rs","line_start":7,"is_primary":true}],"children":[]}}
{"reason":"compiler-message","target":{"src_path":"/r/crates/hosts/server/src/main.rs"},"message":{"level":"error","code":{"code":"E0432"},"message":"unresolved import `kernel::label`","spans":[{"file_name":"crates/hosts/server/src/main.rs","line_start":7,"is_primary":true}],"children":[]}}
{"reason":"compiler-message","target":{"src_path":"/r/crates/hosts/server/src/main.rs"},"message":{"level":"failure-note","code":null,"message":"For more information about this error, try `rustc --explain E0432`.","spans":[],"children":[]}}"#;

const UNRESOLVED_LINE: &str = "[E0432] crates/hosts/server/src/main.rs:7: Unresolved import `kernel::label`. — fix: Read `rustc --explain E0432`, and change the code as it says.";

/// Runs `verify` with `scope` as `run` does, with the check of the dependents
/// let in after `clippy`, where it goes when it is switched on; `graph`, when
/// given, stands for the description that the fake answers. A fake that
/// answers neither `cargo metadata` nor git is refused as `run` refuses it.
fn with_dependents(fake: &Fake, scope: Scope, graph: Option<Graph>) -> Result<Run, ToolFailure> {
    let mut context = Context::load(fake)?;
    context.change = changed::read(fake, &context.root, &Base::Default)?;
    let graph = graph.unwrap_or_else(|| Graph::read(&context, fake));
    let mut stages = xtask::stages::standard(&context, &graph);
    stages.insert(2, Box::new(Dependents::new(&graph)));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = xtask::verify(
        &stages,
        scope,
        Format::Text,
        &context,
        fake,
        &mut out,
        &mut err,
    );
    let lines = |bytes: Vec<u8>| {
        String::from_utf8_lossy(&bytes)
            .lines()
            .map(str::to_owned)
            .collect()
    };
    Ok(Run {
        exit,
        out: lines(out),
        err: lines(err),
    })
}

fn note<'a>(err: &'a [String], stage: &str) -> Option<&'a str> {
    let head = format!("note: `{stage}` ");
    err.iter()
        .map(String::as_str)
        .find(|line| line.starts_with(&head))
}

/// A change to a crate with no library leaves the doc tests out, and says why.
///
/// Scenario: in git, the stand-in workspace of `kernel`, `store` on it,
/// `store-embedded` on both, and the host `server`, a binary alone, on all
/// three; the change touches the source of `server` alone.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - the note of `doctest` says that it did not run, since the change touches
///   only crates with no library for `cargo test --doc` to test: `server`;
/// - no doc test ran;
/// - clippy and nextest ran on `server`.
#[test]
fn a_change_to_a_crate_with_no_library_leaves_the_doc_tests_out_and_says_why() {
    let fake = changed(&[SERVER]);

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        note(&run.err, "doctest"),
        Some(
            "note: `doctest` did not run. The change touches only crates with no library for `cargo test --doc` to test: `server`."
        )
    );
    assert!(!fake.ran("cargo test --doc"));
    assert!(fake.ran("cargo clippy -p server") && fake.ran("cargo nextest run -p server"));
}

/// A change to one crate of each kind tests the library alone, and says what it left out.
///
/// Scenario: in git, the stand-in workspace; the change touches the source of
/// `store`, a library, and of `server`, a binary alone.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - the doc tests ran once, on `store` alone, with `SNAPSHOTS` set empty;
/// - the note of `doctest` says that it ran with 0 findings, and that it left
///   out `server`, with no library for `cargo test --doc` to test.
#[test]
fn a_change_to_one_crate_of_each_kind_tests_the_library_alone_and_says_what_it_left_out() {
    let fake = changed(&[STORE, SERVER]);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("cargo test --doc"),
        ["cargo test --doc -p store --message-format json --locked --config env.SNAPSHOTS=\"\""]
    );
    assert_eq!(
        note(&run.err, "doctest"),
        Some(
            "note: `doctest` ran in 0.00 s, with 0 finding(s) and 0 failed tool(s). It left out `server`, with no library for `cargo test --doc` to test."
        )
    );
}

/// A crate with a library and a binary is tested.
///
/// Scenario: in git, the stand-in workspace in which `kernel` has a binary
/// beside its library; the change touches the source of `kernel`.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - the doc tests ran once, on `kernel`.
#[test]
fn a_crate_with_a_library_and_a_binary_is_tested() {
    let library_and_binary = stand_ins().replace(
        r#"/r/crates/contexts/plane/domain/kernel/Cargo.toml","dependencies":[],"targets":[{"kind":["lib"]}]"#,
        r#"/r/crates/contexts/plane/domain/kernel/Cargo.toml","dependencies":[],"targets":[{"kind":["lib"]},{"kind":["bin"]}]"#,
    );
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &library_and_binary))
        .in_git(&format!("M\0{KERNEL}\0"), "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("cargo test --doc"),
        ["cargo test --doc -p kernel --message-format json --locked --config env.SNAPSHOTS=\"\""]
    );
}

/// A change to every crate leaves the binaries to cargo.
///
/// Scenario: in git, the stand-in workspace; the change touches `Cargo.lock`,
/// so it touches every crate.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - the doc tests ran once, over the whole workspace, with no crate named.
#[test]
fn a_change_to_every_crate_leaves_the_binaries_to_cargo() {
    let fake = changed(&["Cargo.lock"]);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("cargo test --doc"),
        ["cargo test --doc --workspace --message-format json --locked --config env.SNAPSHOTS=\"\""]
    );
}

/// `--all` runs the whole workspace, and still judges the change against its base.
///
/// Scenario: in git, the stand-in workspace; the change touches the source of
/// `kernel`, and `verify` runs once with `--base main` and once with
/// `--all --base main`.
///
/// Expected behavior:
/// - without `--all`, nextest ran on `kernel`, and not over the whole
///   workspace;
/// - with `--all`, clippy and nextest ran over the whole workspace;
/// - with `--all`, the doc tests ran once, over the whole workspace;
/// - with `--all`, the branch's trailers were read with `git log`;
/// - with `--all`, the first note says that `--all` asks for every stage over
///   the whole workspace, and that the change against `main`, from
///   `0123456789ab`, holds 1 path.
#[test]
fn all_runs_the_whole_workspace_and_still_judges_the_change_against_its_base() {
    let narrow = changed(&[KERNEL]);
    let fake = changed(&[KERNEL]);

    run("verify --base main", &narrow);
    let run = run("verify --all --base main", &fake);

    assert!(
        narrow.ran("cargo nextest run -p kernel") && !narrow.ran("cargo nextest run --workspace")
    );
    assert!(fake.ran("cargo clippy --workspace") && fake.ran("cargo nextest run --workspace"));
    assert_eq!(
        fake.lines("cargo test --doc"),
        ["cargo test --doc --workspace --message-format json --locked --config env.SNAPSHOTS=\"\""]
    );
    assert!(
        fake.ran("git log"),
        "the branch's trailers are read: {:?}",
        run.err
    );
    assert!(
        run.err.first().is_some_and(|note| note.starts_with(
            "note: `--all` asks for every stage over the whole workspace; the change against `main`, from `0123456789ab`, holds 1 path(s)"
        )),
        "{:?}",
        run.err
    );
}

/// The stage `dependents` is not switched on.
///
/// Scenario: in git, the stand-in workspace; the change touches the source of
/// `kernel`, and `cargo check` would report the host's import of the renamed
/// `kernel::label` as unresolved.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - `cargo check` never ran;
/// - no note of `dependents` is printed.
#[test]
fn the_check_of_the_dependents_is_not_switched_on() {
    let fake = changed(&[KERNEL]).answering("cargo check", exits(101, UNRESOLVED));

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(!fake.ran("cargo check"));
    assert_eq!(note(&run.err, "dependents"), None);
}

/// A rename that breaks a dependent is the compiler's finding, and the note names the crates.
///
/// Scenario: in git, the stand-in workspace, with the stage `dependents` let in
/// after `clippy` and every stage run; the change touches the source of
/// `kernel`, and `cargo check` reports the host's import of the renamed
/// `kernel::label` as unresolved, once for its binary and once for its tests.
///
/// Expected behavior:
/// - `verify` exits 1;
/// - it prints one finding, `[E0432]` at `crates/hosts/server/src/main.rs:7`;
/// - `cargo check` ran once, on `store`, `store-embedded` and `server`, with
///   every target;
/// - the note of `dependents` says that it ran with 1 finding, and that it
///   checked the crates that depend on `kernel`, directly or through others:
///   `store`, `store-embedded` and `server`;
/// - clippy ran on `kernel`, with every target.
#[test]
fn a_rename_that_breaks_a_dependent_is_the_compiler_s_finding_and_the_note_names_the_crates() {
    let fake = changed(&[KERNEL]).answering("cargo check", exits(101, UNRESOLVED));

    let run = with_dependents(&fake, Scope::All, None).expect("the fake answers every program");

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [UNRESOLVED_LINE]);
    assert_eq!(
        fake.lines("cargo check"),
        [
            "cargo check -p store -p store-embedded -p server --all-targets --message-format json --locked"
        ]
    );
    assert_eq!(
        note(&run.err, "dependents"),
        Some(
            "note: `dependents` ran in 0.00 s, with 1 finding(s) and 0 failed tool(s). It checked the crates that depend on `kernel`, directly or through others: `store`, `store-embedded` and `server`."
        )
    );
    assert!(fake.ran("cargo clippy -p kernel --all-targets"));
}

/// A dependent that the change also touches is clippy's, and its finding is printed once.
///
/// Scenario: in git, the stand-in workspace, with the stage `dependents` let in
/// and the lints alone run; the change touches the sources of `kernel` and of
/// `server`, clippy reports the host's unresolved import, and `cargo check`
/// passes.
///
/// Expected behavior:
/// - `verify` exits 1;
/// - it prints the finding of the unresolved import once;
/// - `cargo check` ran once, on `store` and `store-embedded`, leaving `server`
///   to clippy.
#[test]
fn a_dependent_that_the_change_also_touches_is_clippy_s_and_its_finding_is_printed_once() {
    let fake = changed(&[KERNEL, SERVER])
        .answering("cargo clippy", exits(101, UNRESOLVED))
        .answering("cargo check", exits(0, ""));

    let run = with_dependents(&fake, Scope::Lints, None).expect("the fake answers every program");

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [UNRESOLVED_LINE]);
    assert_eq!(
        fake.lines("cargo check"),
        ["cargo check -p store -p store-embedded --all-targets --message-format json --locked"]
    );
}

/// A crate that nothing depends on runs no `cargo check`, and the note says why.
///
/// Scenario: in git, the stand-in workspace, with the stage `dependents` let in
/// and the lints alone run; the change touches the source of `server`, on which
/// no crate depends.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - `cargo check` never ran;
/// - the note of `dependents` says that it did not run, since no crate depends
///   on `server`, which the change touches.
#[test]
fn a_crate_that_nothing_depends_on_runs_no_check_and_the_note_says_why() {
    let fake = changed(&[SERVER]);

    let run = with_dependents(&fake, Scope::Lints, None).expect("the fake answers every program");

    assert_eq!(run.exit, Exit::Clean);
    assert!(!fake.ran("cargo check"));
    assert_eq!(
        note(&run.err, "dependents"),
        Some(
            "note: `dependents` did not run. No crate depends on `server`, which the change touches."
        )
    );
}

/// A graph that cannot be read checks every crate but the changed one.
///
/// Scenario: in git, the stand-in workspace, with the stage `dependents` let in
/// and the lints alone run; the change touches the source of `kernel`, and
/// which crates depend on which is unknown, since `cargo metadata` failed with a
/// planted fault.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - `cargo check` ran once, over the whole workspace but `kernel`, with every
///   target;
/// - the note of `dependents` ends by saying that it checked every crate but
///   `kernel`, since which crates depend on them is unknown, and quotes the
///   failure of `cargo metadata`.
#[test]
fn a_graph_that_cannot_be_read_checks_every_crate_but_the_changed_one() {
    let fake = changed(&[KERNEL]);
    let unknown = Graph::Unknown("`cargo metadata` failed: error: a planted fault.".to_owned());

    let run = with_dependents(&fake, Scope::Lints, Some(unknown))
        .expect("the fake answers every program");

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("cargo check"),
        ["cargo check --workspace --exclude kernel --all-targets --message-format json --locked"]
    );
    assert!(note(&run.err, "dependents").is_some_and(|line| line.ends_with(
        "It checked every crate but `kernel`, since which crates depend on them is unknown. `cargo metadata` failed: error: a planted fault."
    )));
}

/// The graph is read once more for a change of some crates, and not for any other.
///
/// Scenario: in git, the stand-in workspace, and three changes, which is what
/// varies: the source of `kernel`, the specification, and `Cargo.lock`.
///
/// Expected behavior:
/// - in each case `verify --fast` exits 0;
/// - `cargo metadata --no-deps` is read twice for the change to `kernel`, and
///   once for the specification and for `Cargo.lock`.
#[test]
fn the_graph_is_read_once_for_a_change_of_some_crates_and_not_for_any_other() {
    let some = changed(&[KERNEL]);
    let none = changed(&["docs/spec/kernel.md"]);
    let every = changed(&["Cargo.lock"]);

    for (fake, reads) in [(&some, 2), (&none, 1), (&every, 1)] {
        assert_eq!(run("verify --fast", fake).exit, Exit::Clean);
        assert_eq!(
            fake.lines("cargo metadata --format-version 1 --no-deps")
                .len(),
            reads
        );
    }
}

/// What clippy printed on standard error for three dependencies by path that
/// nothing uses, in one manifest of the stand-in workspace.
const UNUSED: &str = "error: unused dependency `alpha`
  --> crates/contexts/plane/infrastructure/store-embedded/Cargo.toml:17:1
   |
17 | alpha = { path = \"../utils/alpha\" }
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = note: `cargo::unused_dependencies` is set to `deny` in `[lints]`
help: consider removing the dependency on `alpha`
error: unused dependency `beta`
  --> crates/contexts/plane/infrastructure/store-embedded/Cargo.toml:18:1
   |
18 | beta = { path = \"../utils/beta\" }
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
help: consider removing the dependency on `beta`
error: unused dependency `gamma`
  --> crates/contexts/plane/infrastructure/store-embedded/Cargo.toml:19:1
   |
19 | gamma = { path = \"../utils/gamma\" }
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
help: consider removing the dependency on `gamma`
error: could not finalize `store-embedded` (manifest) due to 3 previous errors
";

/// Three unused dependencies of one manifest are three lines, under one id.
///
/// Scenario: outside git, clippy exits 101, and cargo says on standard error
/// that three dependencies by path of the manifest of `store-embedded`,
/// `alpha`, `beta` and `gamma`, are unused.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - it prints three `[cargo::unused_dependencies]` findings, one for each
///   dependency, at lines 17, 18 and 19 of
///   `crates/contexts/plane/infrastructure/store-embedded/Cargo.toml`, each
///   with the fix to remove it.
#[test]
fn three_unused_dependencies_of_one_manifest_are_three_lines_under_one_id() {
    let fake = Fake::clean().answering(
        "cargo clippy",
        Answer::Exits(101, String::new(), UNUSED.to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let manifest = "crates/contexts/plane/infrastructure/store-embedded/Cargo.toml";
    assert_eq!(
        run.out,
        [("alpha", 17), ("beta", 18), ("gamma", 19)].map(|(name, line)| format!(
            "[cargo::unused_dependencies] {manifest}:{line}: Unused dependency `{name}`. — fix: Consider removing the dependency on `{name}`."
        ))
    );
}
