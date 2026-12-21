// SPDX-License-Identifier: Apache-2.0
//! The throwaway object store the stage `nextest` starts for the tests of the anchor as an object:
//! on a stand-in workspace of that anchor, the store on Postgres and the tool, the change touching
//! the anchor, with Docker's answers given by the fake as a real run printed them: the
//! container's id for `docker run`, its address for `docker port`, nothing for `docker exec`, and
//! the container's name for `docker rm`.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, MANIFEST, exits, manifest, run, tool_lines};

/// The variable that gives the anchor's tests their server.
const VARIABLE: &str = "MUNUS_TEST_OBJECT_STORE_URL";

/// The container's name for the build folder `/r/target`.
const NAME: &str = "munus-verify-objects-a96e2d8853e09de4";

/// The Postgres container's name for the same build folder.
const POSTGRES: &str = "munus-verify-postgres-a96e2d8853e09de4";

/// Returns an address of `http` with the user part of the key given, as id and secret, built from
/// its parts so that no line of the tree reads as a credential.
fn keyed((id, secret): (&str, &str), rest: &str) -> String {
    format!("http://{}@{rest}", [id, secret].join(":"))
}

/// Returns the address the tests are given: the throwaway keys, the published address, the bucket.
fn url() -> String {
    keyed(
        ("munus-verify", "munus-verify-throwaway"),
        "127.0.0.1:49160/munus",
    )
}

/// Returns what `cargo metadata --no-deps` prints of a workspace of the tool, the anchor as an
/// object and the store on Postgres; the tool's manifest pins both images.
fn workspace() -> String {
    let pins = r#""metadata":{"pins":{"cargo-nextest":"0.9.152"}}"#;
    format!(
        r#"{{"packages":[
        {{"name":"xtask","manifest_path":"{MANIFEST}","dependencies":[],"targets":[{{"kind":["lib"]}}],{pins}}},
        {{"name":"munus-anchor-object","manifest_path":"/r/crates/contexts/plane/infrastructure/anchor-object/Cargo.toml","dependencies":[],"targets":[{{"kind":["lib"]}}]}},
        {{"name":"munus-store-postgres","manifest_path":"/r/crates/contexts/plane/infrastructure/store-postgres/Cargo.toml","dependencies":[],"targets":[{{"kind":["lib"]}}]}}],
        "workspace_root":"/r","target_directory":"/r/target","version":1}}"#
    )
}

/// Returns the fake of a change at `path`, Docker starting, publishing, making the bucket and
/// answering as it does when all goes well.
fn changed(path: &str) -> Fake {
    let manifest_of = |word: &str, name: &str| {
        (
            format!("/r/crates/contexts/plane/infrastructure/{word}/Cargo.toml"),
            format!("[package]\nname = \"{name}\"\n\n[lints]\nworkspace = true\n"),
        )
    };
    let (anchor, anchor_text) = manifest_of("anchor-object", "munus-anchor-object");
    let (store, store_text) = manifest_of("store-postgres", "munus-store-postgres");
    Fake::clean()
        .answering("cargo metadata", exits(0, &workspace()))
        .answering("docker run", exits(0, "972937353fc3\n"))
        .answering("docker port", exits(0, "127.0.0.1:49160\n"))
        .answering("docker exec", exits(0, ""))
        .answering("docker rm", exits(0, &format!("{NAME}\n")))
        .in_git(&format!("M\0{path}\0"), "")
        .with_file(
            MANIFEST,
            &format!(
                "{}\n[package.metadata.images]\npostgres = \"16.15@sha256:abc\"\nversitygw = \"v1.11.0@sha256:def\"\n",
                manifest("0.13.6")
            ),
        )
        .with_file(&anchor, &anchor_text)
        .with_file(&store, &store_text)
}

/// The anchor's root, a file of the change.
const ANCHOR: &str = "crates/contexts/plane/infrastructure/anchor-object/src/lib.rs";

/// Docker's command lines when all goes well, in order: the image is held, so not pulled.
fn started() -> Vec<String> {
    vec![
        "docker image inspect --format {{.Id}} ghcr.io/versity/versitygw:v1.11.0@sha256:def"
            .to_owned(),
        format!(
            "docker run --detach --rm --name {NAME} --publish 127.0.0.1::7070 --env \
             ROOT_ACCESS_KEY --env ROOT_SECRET_KEY --env VGW_BACKEND=posix --env \
             VGW_BACKEND_ARG=/data --tmpfs /data ghcr.io/versity/versitygw:v1.11.0@sha256:def"
        ),
        format!("docker port {NAME} 7070/tcp"),
        format!("docker exec {NAME} mkdir -p /data/munus"),
        format!("docker exec {NAME} nc -z 127.0.0.1 7070"),
        format!("docker rm --force {NAME}"),
    ]
}

/// A change to the anchor as an object runs its tests on a throwaway versitygw, which is then
/// removed.
///
/// Scenario: the change touches the anchor's root; the caller sets no server for its tests, and
/// Docker starts the pinned image, publishes its port on the loopback address, makes the bucket's
/// folder and answers that the server is listening.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - Docker starts the image by its pin, with the keys named and not given in its arguments,
///   publishes its port, makes the bucket, asks the server once, and removes the container after
///   the tests;
/// - Docker's own environment holds the throwaway keys;
/// - the tests run once, given the address with the keys and the bucket in
///   `MUNUS_TEST_OBJECT_STORE_URL`;
/// - the stage's note names the image the tests ran on, and nothing the tool prints holds the
///   secret.
#[test]
fn a_change_to_the_anchor_as_an_object_runs_its_tests_on_a_throwaway_versitygw_then_removed() {
    let fake = changed(ANCHOR);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(fake.lines("docker"), started());
    assert_eq!(
        (
            fake.found("docker run", "ROOT_ACCESS_KEY"),
            fake.found("docker run", "ROOT_SECRET_KEY")
        ),
        (
            vec![Some("munus-verify".to_owned())],
            vec![Some("munus-verify-throwaway".to_owned())]
        )
    );
    assert_eq!(fake.found("cargo nextest run", VARIABLE), [Some(url())]);
    assert!(
        run.err.iter().any(|line| line.contains(
            "The tests of `munus-anchor-object` ran on a throwaway versitygw of \
             `ghcr.io/versity/versitygw:v1.11.0@sha256:def`, which the stage started and then removed."
        )),
        "{:?}",
        run.err
    );
    assert!(
        !run.err
            .iter()
            .chain(&run.out)
            .any(|line| line.contains("throwaway@")),
        "{:?}",
        run.err
    );
}

/// A server the caller names is the one the tests take, and nothing is started.
///
/// Scenario: the change touches the anchor; the caller sets `MUNUS_TEST_OBJECT_STORE_URL` to a
/// server of its own.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - Docker is not run;
/// - the tests find the caller's address.
#[test]
fn a_server_the_caller_names_is_the_one_the_tests_take_and_nothing_is_started() {
    let own = keyed(("own", "own"), "127.0.0.1:9000/own");
    let fake = changed(ANCHOR).with_var(VARIABLE, &own);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(fake.lines("docker"), Vec::<String>::new());
    assert_eq!(fake.found("cargo nextest run", VARIABLE), [Some(own)]);
}

/// Without Docker the stage fails, naming what to install or what to set, and runs no test.
///
/// Scenario: the change touches the anchor; no program `docker` is on `PATH`, and the caller sets
/// no server.
///
/// Expected behavior:
/// - `verify --tests` exits 2;
/// - its one failed tool is Docker, not found, with the fix to install Docker or to set
///   `MUNUS_TEST_OBJECT_STORE_URL`;
/// - nextest does not run.
#[test]
fn without_docker_the_object_store_s_stage_fails_naming_what_to_install_or_set() {
    let fake = changed(ANCHOR).answering("docker", Answer::Missing);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `docker` failed: The program `docker` was not found on `PATH`. — fix: Install \
             Docker and start it, so that `verify` starts a throwaway object store for the tests \
             of `munus-anchor-object`, or set `MUNUS_TEST_OBJECT_STORE_URL` to the `http` \
             address of a server on the loopback address, its user part the key's id and secret \
             joined by `:` and its path a bucket those tests may write in."
        ]
    );
    assert_eq!(fake.lines("cargo nextest run"), Vec::<String>::new());
}

/// A container whose bucket cannot be made, or whose server never answers, is removed, and the
/// stage fails.
///
/// Scenario: the change touches the anchor; Docker starts the container and publishes its port;
/// in one run the bucket's folder cannot be made, and in another every asking of the server
/// answers that nothing listens.
///
/// Expected behavior:
/// - each run exits 2, and nextest does not run;
/// - the first names the `mkdir` that did not succeed, and asks the server nothing;
/// - the second asks the server 600 times and says it did not answer in 600 askings;
/// - each removes the container once.
#[test]
fn a_container_with_no_bucket_or_no_answer_is_removed_and_the_stage_fails() {
    let unmade = changed(ANCHOR).answering("mkdir", exits(1, ""));
    let silent = changed(ANCHOR).answering("nc -z", exits(1, ""));

    let runs = [
        run("verify --tests", &unmade),
        run("verify --tests", &silent),
    ];

    assert_eq!(runs.each_ref().map(|run| run.exit), [Exit::ToolFailed; 2]);
    let first = |run: &crate::fake::Run| -> String {
        tool_lines(&run.err)
            .first()
            .map_or_default(ToString::to_string)
    };
    assert!(
        first(&runs[0]).contains("mkdir -p /data/munus` did not succeed"),
        "{:?}",
        runs[0].err
    );
    assert_eq!(unmade.lines("nc -z"), Vec::<String>::new());
    assert!(first(&runs[1]).contains("did not answer") && first(&runs[1]).contains("600 askings"));
    assert_eq!(silent.lines("nc -z").len(), 600);
    for fake in [&unmade, &silent] {
        assert_eq!(
            fake.lines("docker rm"),
            [format!("docker rm --force {NAME}")]
        );
        assert_eq!(fake.lines("cargo nextest run"), Vec::<String>::new());
    }
}

/// Tests that fail, and a test timed again alone, each have the same container, removed once.
///
/// Scenario: the change touches the anchor; Docker starts and readies the container; in one run
/// nextest ends with code 100, as a failed test makes it end; in another, nextest's report says
/// one of the anchor's tests took 5.21 s, so the stage times it again alone, in 5.18 s.
///
/// Expected behavior:
/// - the first does not exit 0, and removes the container once;
/// - in the second, the run timed alone is given the container's address, as the first run is,
///   and the container is removed once, after both.
#[test]
fn failed_and_timed_tests_run_on_the_same_container_removed_once() {
    let slow = |seconds: &str| {
        format!(
            r#"<testsuites><testsuite name="munus-anchor-object::anchor-object"><testcase name="group::slow" classname="munus-anchor-object::anchor-object" time="{seconds}"/></testsuite></testsuites>"#
        )
    };
    let failing = changed(ANCHOR).answering("cargo nextest run", exits(100, ""));
    let timed = changed(ANCHOR)
        .with_file("/r/target/nextest/verify/junit.xml", &slow("5.210"))
        .with_file(
            "/r/target/nextest/alone/1/verify-alone/junit.xml",
            &slow("5.180"),
        );

    let failed = run("verify --tests", &failing);
    let again = run("verify --tests", &timed);

    assert_ne!(failed.exit, Exit::Clean);
    assert_eq!(
        failing.lines("docker rm"),
        [format!("docker rm --force {NAME}")]
    );
    assert_eq!(
        timed.found("--profile verify-alone", VARIABLE),
        [Some(url())],
        "{:?}",
        again.err
    );
    assert_eq!(timed.found("--profile verify ", VARIABLE), [Some(url())]);
    assert_eq!(
        timed.lines("docker rm"),
        [format!("docker rm --force {NAME}")]
    );
}

/// A change to both stores' crates starts both servers, and where the second fails the first is
/// removed.
///
/// Scenario: the change touches the anchor and the store on Postgres, and the caller sets neither
/// variable; in one run both containers start and answer; in another the object store's bucket
/// cannot be made after Postgres's container answered.
///
/// Expected behavior:
/// - the first exits 0, its tests given both addresses, and removes both containers;
/// - the second exits 2, runs no test, and removes the object store's container and then
///   Postgres's.
#[test]
fn a_change_to_both_starts_both_and_the_second_s_failure_removes_the_first() {
    let both = || {
        changed(ANCHOR)
            .in_git(
                &format!(
                    "M\0{ANCHOR}\0M\0crates/contexts/plane/infrastructure/store-postgres/src/lib.rs\0"
                ),
                "",
            )
            .answering("docker rm", exits(0, ""))
    };
    let well = both();
    let unmade = both().answering("mkdir", exits(1, ""));

    let ran = run("verify --tests", &well);
    let failed = run("verify --tests", &unmade);

    assert_eq!(ran.exit, Exit::Clean, "{:?}", ran.err);
    assert_eq!(well.found("cargo nextest run", VARIABLE), [Some(url())]);
    assert_eq!(
        well.found("cargo nextest run", "MUNUS_TEST_POSTGRES_URL"),
        [Some("postgresql://munus@127.0.0.1:49160/munus".to_owned())]
    );
    let removed = [
        format!("docker rm --force {POSTGRES}"),
        format!("docker rm --force {NAME}"),
    ];
    assert_eq!(well.lines("docker rm"), removed);
    assert_eq!(failed.exit, Exit::ToolFailed);
    assert_eq!(unmade.lines("cargo nextest run"), Vec::<String>::new());
    assert_eq!(
        unmade.lines("docker rm"),
        [
            format!("docker rm --force {NAME}"),
            format!("docker rm --force {POSTGRES}"),
        ]
    );
}

/// A failed pull of versitygw's image, which the project does not copy, names no list of copies.
///
/// Scenario: the change touches the anchor's root; Docker holds no such image, and the registry
/// answers that it holds no such digest.
///
/// Expected behavior:
/// - `verify --tests` exits 2;
/// - the failure names the image's pull, and not `.github/ci-images.txt`.
#[test]
fn a_failed_pull_of_an_image_the_project_does_not_copy_names_no_list_of_copies() {
    let refused = |error: &str| Answer::Exits(1, String::new(), error.to_owned());
    let fake = changed(ANCHOR)
        .answering("docker image inspect", refused("Error: No such image\n"))
        .answering(
            "docker pull",
            refused("Error response from daemon: manifest unknown\n"),
        );

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let said = tool_lines(&run.err).join("\n");
    assert!(
        said.contains(
            "`docker pull --quiet ghcr.io/versity/versitygw:v1.11.0@sha256:def` failed in 1 of 3 tries"
        ),
        "{said}"
    );
    assert!(!said.contains("ci-images.txt"), "{said}");
}
