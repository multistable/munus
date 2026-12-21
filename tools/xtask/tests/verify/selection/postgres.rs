// SPDX-License-Identifier: Apache-2.0
//! The throwaway Postgres the stage `nextest` starts for the tests of the store on Postgres: on a
//! stand-in workspace of that store alone and the tool, the change touching the store, with
//! Docker's answers given by the fake.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, MANIFEST, exits, manifest, run, tool_lines};

/// The variable that gives the store's tests their database.
const VARIABLE: &str = "MUNUS_TEST_POSTGRES_URL";

/// The container's name for the build folder `/r/target`.
const NAME: &str = "munus-verify-postgres-a96e2d8853e09de4";

/// The store on Postgres, by its package's name and its manifest's path.
const STORE_PACKAGE: (&str, &str) = (
    "munus-store-postgres",
    "/r/crates/contexts/plane/infrastructure/store-postgres/Cargo.toml",
);

/// The program, by its package's name and its manifest's path.
const PROGRAM_PACKAGE: (&str, &str) = ("munus", "/r/crates/hosts/munus/Cargo.toml");

/// Returns what `cargo metadata --no-deps` prints of a workspace of the tool and `package`, the
/// store on Postgres or the program; the tool's manifest pins the image.
fn workspace((name, path): (&str, &str)) -> String {
    let pins = r#""metadata":{"pins":{"cargo-nextest":"0.9.152"}}"#;
    format!(
        r#"{{"packages":[
        {{"name":"xtask","manifest_path":"{MANIFEST}","dependencies":[],"targets":[{{"kind":["lib"]}}],{pins}}},
        {{"name":"{name}","manifest_path":"{path}","dependencies":[],"targets":[{{"kind":["lib"]}}]}}],
        "workspace_root":"/r","target_directory":"/r/target","version":1}}"#
    )
}

/// Returns the fake of a change to the store on Postgres, Docker starting, publishing and asked
/// as it answers when all goes well.
fn changed(path: &str) -> Fake {
    changed_in(path, STORE_PACKAGE)
}

/// Returns the fake of a change to `path` in a workspace of the tool and `package`, Docker
/// starting, publishing and asked as it answers when all goes well.
fn changed_in(path: &str, package: (&str, &str)) -> Fake {
    Fake::clean()
        .answering("cargo metadata", exits(0, &workspace(package)))
        .answering("docker run", exits(0, "0c1d2e\n"))
        .answering("docker port", exits(0, "127.0.0.1:49153\n"))
        .answering("docker exec", exits(0, ""))
        .answering("docker rm", exits(0, &format!("{NAME}\n")))
        .in_git(&format!("M\0{path}\0"), "")
        .with_file(
            MANIFEST,
            &format!(
                "{}\n[package.metadata.images]\npostgres = \"16.15@sha256:abc\"\n",
                manifest("0.13.6")
            ),
        )
        .with_file(
            package.1,
            &format!(
                "[package]\nname = \"{}\"\n\n[lints]\nworkspace = true\n",
                package.0
            ),
        )
}

/// The store's root, a file of the change.
const STORE: &str = "crates/contexts/plane/infrastructure/store-postgres/src/lib.rs";

/// The image the stage starts, by its pin.
const IMAGE: &str = "ghcr.io/multistable/munus-ci/library/postgres:16.15@sha256:abc";

/// Docker's command lines when all goes well, in order: the image is held, so not pulled.
fn started() -> Vec<String> {
    vec![
        format!("docker image inspect --format {{{{.Id}}}} {IMAGE}"),
        format!(
            "docker run --detach --rm --name {NAME} --publish 127.0.0.1::5432 --env \
             POSTGRES_HOST_AUTH_METHOD=trust --env POSTGRES_USER=munus --env POSTGRES_DB=munus \
             --tmpfs /var/lib/postgresql/data {IMAGE}"
        ),
        format!("docker port {NAME} 5432/tcp"),
        format!(
            "docker exec {NAME} pg_isready --host 127.0.0.1 --username munus --dbname munus --quiet"
        ),
        format!("docker rm --force {NAME}"),
    ]
}

/// A change to the store on Postgres runs its tests on a throwaway Postgres, which is then
/// removed.
///
/// Scenario: the change touches the store on Postgres's root; the caller sets no database for its
/// tests, and Docker starts the pinned image, publishes its port on the loopback address and
/// answers that its server is ready.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - Docker starts the image by its pin, publishes its port, asks the server once, and removes
///   the container after the tests;
/// - the tests run once, given the container's address in `MUNUS_TEST_POSTGRES_URL`;
/// - the stage's note names the image the tests ran on.
#[test]
fn a_change_to_the_store_on_postgres_runs_its_tests_on_a_throwaway_postgres_then_removed() {
    let fake = changed(STORE);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(fake.lines("docker"), started());
    assert_eq!(
        fake.found("cargo nextest run", VARIABLE),
        [Some("postgresql://munus@127.0.0.1:49153/munus".to_owned())]
    );
    assert!(
        run.err.iter().any(|line| line.contains(
            "The tests of `munus-store-postgres` ran on a throwaway Postgres of \
             `ghcr.io/multistable/munus-ci/library/postgres:16.15@sha256:abc`, which the stage started and then removed."
        )),
        "{:?}",
        run.err
    );
}

/// A change to the program runs its tests on a throwaway Postgres too, since they serve and
/// migrate a store on it.
///
/// Scenario: in a workspace of the tool and the program, the change touches the program's root;
/// the caller sets no database, and Docker starts and readies the pinned image.
///
/// Expected behavior:
/// - Docker starts, asks and removes the container as for the store's tests;
/// - the tests run once, given its address in `MUNUS_TEST_POSTGRES_URL`;
/// - the stage's note names the program's tests.
#[test]
fn a_change_to_the_program_runs_its_tests_on_a_throwaway_postgres_too() {
    let fake = changed_in("crates/hosts/munus/src/main.rs", PROGRAM_PACKAGE);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(fake.lines("docker"), started());
    assert_eq!(
        fake.found("cargo nextest run", VARIABLE),
        [Some("postgresql://munus@127.0.0.1:49153/munus".to_owned())]
    );
    assert!(
        run.err
            .iter()
            .any(|line| line.contains("The tests of `munus` ran on a throwaway")),
        "{:?}",
        run.err
    );
}

/// A database the caller names is the one the tests take, and nothing is started.
///
/// Scenario: the change touches the store on Postgres; the caller sets `MUNUS_TEST_POSTGRES_URL`
/// to a database of its own.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - Docker is not run;
/// - the tests find the caller's address.
#[test]
fn a_database_the_caller_names_is_the_one_the_tests_take_and_nothing_is_started() {
    let fake = changed(STORE).with_var(VARIABLE, "postgresql://own@127.0.0.1:5432/own");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(fake.lines("docker"), Vec::<String>::new());
    assert_eq!(
        fake.found("cargo nextest run", VARIABLE),
        [Some("postgresql://own@127.0.0.1:5432/own".to_owned())]
    );
}

/// Without Docker the stage fails, naming what to install or what to set, and runs no test.
///
/// Scenario: the change touches the store on Postgres; no program `docker` is on `PATH`, and the
/// caller sets no database.
///
/// Expected behavior:
/// - `verify --tests` exits 2;
/// - its one failed tool is Docker, not found, with the fix to install Docker or to set
///   `MUNUS_TEST_POSTGRES_URL`;
/// - nextest does not run.
#[test]
fn without_docker_the_stage_fails_naming_what_to_install_or_set_and_runs_no_test() {
    let fake = changed(STORE).answering("docker", Answer::Missing);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `docker` failed: The program `docker` was not found on `PATH`. — fix: Install \
             Docker and start it, so that `verify` starts a throwaway Postgres for the tests of \
             `munus-store-postgres`, or set `MUNUS_TEST_POSTGRES_URL` to the address of a \
             database those tests may make schemas in."
        ]
    );
    assert_eq!(fake.lines("cargo nextest run"), Vec::<String>::new());
}

/// A container whose server never answers is removed, and the stage fails.
///
/// Scenario: the change touches the store on Postgres; Docker starts the container and publishes
/// its port, and every asking of its server answers that it does not accept connections.
///
/// Expected behavior:
/// - `verify --tests` exits 2, Docker's failure saying the server did not answer in 600 askings;
/// - the server is asked 600 times, and the container is then removed;
/// - nextest does not run.
#[test]
fn a_container_whose_server_never_answers_is_removed_and_the_stage_fails() {
    let fake = changed(STORE).answering("docker exec", exits(2, ""));

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert!(
        tool_lines(&run.err)
            .first()
            .is_some_and(|line| line.contains("did not answer") && line.contains("600 askings")),
        "{:?}",
        run.err
    );
    assert_eq!(fake.lines("docker exec").len(), 600);
    assert_eq!(
        fake.lines("docker rm"),
        [format!("docker rm --force {NAME}")]
    );
    assert_eq!(fake.lines("cargo nextest run"), Vec::<String>::new());
}

/// Tests that fail still have their container removed.
///
/// Scenario: the change touches the store on Postgres; Docker starts and readies the container,
/// and nextest ends with code 100, as a failed test makes it end.
///
/// Expected behavior:
/// - `verify --tests` does not exit 0;
/// - the container is removed after the tests, once.
#[test]
fn tests_that_fail_still_have_their_container_removed() {
    let fake = changed(STORE).answering("cargo nextest run", exits(100, ""));

    let run = run("verify --tests", &fake);

    assert_ne!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("docker rm"),
        [format!("docker rm --force {NAME}")]
    );
}

/// A change that holds no test of the store on Postgres starts nothing.
///
/// Scenario: the change touches the tool's own manifest alone, in the same workspace.
///
/// Expected behavior:
/// - Docker is not run;
/// - the tests run without `MUNUS_TEST_POSTGRES_URL`.
#[test]
fn a_change_that_holds_no_test_of_the_store_on_postgres_starts_nothing() {
    let fake = changed("tools/xtask/Cargo.toml");

    let run = run("verify --tests", &fake);

    assert_eq!(fake.lines("docker"), Vec::<String>::new(), "{:?}", run.err);
    assert_eq!(fake.found("cargo nextest run", VARIABLE), [None]);
}

/// Returns a report in which one test of the store on Postgres took `seconds`.
fn slow(seconds: &str) -> String {
    format!(
        r#"<testsuites><testsuite name="munus-store-postgres::store-postgres"><testcase name="groups::slow" classname="munus-store-postgres::store-postgres" time="{seconds}"/></testsuite></testsuites>"#
    )
}

/// A test of the store timed again alone runs on the same throwaway Postgres.
///
/// Scenario: the change touches the store on Postgres; Docker starts and readies the container,
/// and nextest's report says one of the store's tests took 5.21 s, so the stage times it again
/// alone, and that run's report says 5.18 s.
///
/// Expected behavior:
/// - the run timed alone is given the container's address in `MUNUS_TEST_POSTGRES_URL`, as the
///   first run is;
/// - the container is removed once, after both.
#[test]
fn a_test_of_the_store_timed_again_alone_runs_on_the_same_throwaway_postgres() {
    let fake = changed(STORE)
        .with_file("/r/target/nextest/verify/junit.xml", &slow("5.210"))
        .with_file(
            "/r/target/nextest/alone/1/verify-alone/junit.xml",
            &slow("5.180"),
        );

    let run = run("verify --tests", &fake);

    let url = || Some("postgresql://munus@127.0.0.1:49153/munus".to_owned());
    assert_eq!(
        fake.found("--profile verify-alone", VARIABLE),
        [url()],
        "{:?}",
        run.err
    );
    assert_eq!(fake.found("--profile verify ", VARIABLE), [url()]);
    assert_eq!(
        fake.lines("docker rm"),
        [format!("docker rm --force {NAME}")]
    );
}

/// Returns Docker's answer of a pull that failed, printing `error` on standard error.
fn refused(error: &str) -> Answer {
    Answer::Exits(1, String::new(), error.to_owned())
}

/// What a failed pull of a copy says of the list that names it.
const COPIED: &str = "The image is a copy that `.github/ci-images.txt` lists: on a machine with no \
                      network that holds it under its upstream's name, the `docker tag` line of \
                      that file's header gives it this name.";

/// What a dropped pull prints: more than one line, the cause on the first.
const DROPPED: &str = "Error response from daemon: Head \"https://ghcr.io/v2/\": EOF\n\
                       while pulling the image's index\n";

/// An image Docker does not hold is pulled as a step of its own, and a dropped pull is tried
/// again.
///
/// Scenario: the change touches the store on Postgres; Docker holds no such image, and its pull
/// fails twice as a registry drops it, then succeeds.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - Docker is asked whether it holds the image, pulls it three times, then starts it.
#[test]
fn a_dropped_pull_is_tried_again_before_the_container_starts() {
    let fake = changed(STORE)
        .answering("docker image inspect", refused("Error: No such image\n"))
        .answering_in_turn("docker pull", vec![refused(DROPPED), refused(DROPPED)]);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    let pull = format!("docker pull --quiet {IMAGE}");
    let lines = fake.lines("docker");
    assert_eq!(lines[1..4], [pull.clone(), pull.clone(), pull]);
    assert!(lines[4].starts_with("docker run"), "{lines:?}");
}

/// A pull that never succeeds fails the stage after three tries, quoting Docker's error whole.
///
/// Scenario: the change touches the store on Postgres; Docker holds no such image, and every
/// pull fails with an error of two lines.
///
/// Expected behavior:
/// - `verify --tests` exits 2, and no container is started;
/// - the image is pulled three times;
/// - the failure says so, names the list of the copies and its `docker tag` line, and quotes both
///   lines of Docker's error.
#[test]
fn a_pull_that_never_succeeds_fails_after_three_tries_with_docker_s_whole_error() {
    let fake = changed(STORE)
        .answering("docker image inspect", refused("Error: No such image\n"))
        .answering("docker pull", refused(DROPPED));

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(fake.lines("docker pull").len(), 3);
    assert!(!fake.ran("docker run"));
    let said = tool_lines(&run.err).join("\n");
    assert!(said.contains("failed in 3 of 3 tries."), "{said}");
    assert!(said.contains(COPIED), "{said}");
    assert!(
        said.contains("EOF while pulling the image's index"),
        "{said}"
    );
}

/// A pull Docker's words say no try can mend fails at its first try.
///
/// Scenario: the change touches the store on Postgres; Docker holds no such image, and the
/// registry answers that it holds no such digest.
///
/// Expected behavior:
/// - `verify --tests` exits 2;
/// - the image is pulled once, and the failure says no other try mends it and names the list of
///   the copies and its `docker tag` line.
#[test]
fn a_pull_of_a_digest_the_registry_lacks_fails_at_its_first_try() {
    let fake = changed(STORE)
        .answering("docker image inspect", refused("Error: No such image\n"))
        .answering(
            "docker pull",
            refused("Error response from daemon: manifest unknown\n"),
        );

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(fake.lines("docker pull").len(), 1);
    let said = tool_lines(&run.err).join("\n");
    assert!(
        said.contains("failed in 1 of 3 tries, which no other try mends."),
        "{said}"
    );
    assert!(said.contains(COPIED), "{said}");
}
