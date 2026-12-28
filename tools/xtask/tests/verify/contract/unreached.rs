// SPDX-License-Identifier: Apache-2.0
//! A stage that could not reach its far side, a package index or a registry:
//! what it prints, the exit it earns alone, beside a failed tool and beside a
//! finding, and what only looks like it, which stays a failed tool.
//!
//! What each program prints here is what it printed in a real run, its paths
//! and its command made the fake tree's: uv 0.13.6, cargo-deny 0.21.0 and
//! cargo-shear 1.14.0, each at its pin, and pnpm 12.25.1, told to work
//! offline with nothing kept, or given a proxy or a registry at an address
//! that nothing listens on.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run, tool_lines};

/// What uv prints of the package that the licence stage runs, with its extra,
/// where it resolves no version: offline with nothing kept, and the same where
/// there is no such version.
const UV_UNRESOLVED: &str = "error: No solution found when resolving tool dependencies\n  cause: Because there is no version of reuse[charset-normalizer]==6.3.0 and you require reuse[charset-normalizer]==6.3.0, we can conclude that your requirements are unsatisfiable.\n";

/// What uv prints of the package without its extra, where it is told to work
/// offline and keeps no package.
const UV_OFFLINE: &str = "error: No solution found when resolving tool dependencies\n  cause: Because reuse was not found in the cache and you require reuse==6.3.0, we can conclude that your requirements are unsatisfiable.\n\nhint: Packages were unavailable because the network was disabled. When the network is disabled, registry packages may only be read from the cache.\n";

/// What uv prints where the index refuses the connection and it tries again as
/// often as it does by default, of the package with its extra and without.
const UV_RETRIED: &str = "error: Request failed after 3 retries in 6.1s\n  cause: Failed to fetch: http://127.0.0.1:9/simple/reuse/\n  cause: error sending request for url (http://127.0.0.1:9/simple/reuse/)\n  cause: client error (Connect)\n  cause: tcp connect error\n  cause: Connection refused (os error 61)\n";

/// What uv prints where the index refuses the connection and it is told to try
/// no second time.
const UV_REFUSED: &str = "error: Failed to fetch: https://pypi.org/simple/reuse/\n  cause: error sending request for url (https://pypi.org/simple/reuse/)\n  cause: client error (Connect)\n  cause: tunnel error: failed to create underlying connection\n  cause: tcp connect error\n  cause: Connection refused (os error 61)\n";

/// What uv prints of the package without its extra where the index, asked or
/// kept, holds no such version.
const UV_NO_VERSION: &str = "error: No solution found when resolving tool dependencies\n  cause: Because there is no version of reuse==6.3.0 and you require reuse==6.3.0, we can conclude that your requirements are unsatisfiable.\n";

/// What cargo-deny prints where a crate is not on the machine.
const DENY_OFFLINE: &str = "{\"fields\":{\"level\":\"ERROR\",\"message\":\"failed to fetch crates: error: failed to download `anstyle-wincon v3.0.12`\\n\\nCaused by:\\n  attempting to make an HTTP request, but --offline was specified\\n\",\"timestamp\":\"2026-12-28T12:45:01.884399Z\"},\"type\":\"log\"}\n{\"fields\":{\"level\":\"ERROR\",\"message\":\"`cargo metadata` exited with an error: error: failed to download `anstyle-wincon v3.0.12`\\n\\nCaused by:\\n  attempting to make an HTTP request, but --offline was specified\\n\",\"timestamp\":\"2026-12-28T12:45:01.988304Z\"},\"type\":\"log\"}\n";

/// What cargo-shear prints where a crate is not on the machine.
const SHEAR_OFFLINE: &str = "error: failed to download `anstyle-wincon v3.0.12`\n\nCaused by:\n  attempting to make an HTTP request, but --offline was specified\n";

/// What cargo prints where the lockfile holds another checksum of a crate
/// than its index.
const CHECKSUM: &str = "error: checksum for `windows-link v0.101.0` changed between lock files\n\nthis could be indicative of a few possible errors:\n\n    * the lock file is corrupt\n    * a replacement source in use (e.g., a mirror) returned a different checksum\n    * the source itself may be corrupt in one way or another\n\nunable to verify that `windows-link v0.101.0` is the same as when the lockfile was generated\n";

/// What pnpm prints offline where its store lacks a package.
const PNPM_NO_TARBALL: &str = "Error: ERR_PNPM_NO_OFFLINE_TARBALL\n\n  × installing dependencies\n  ╰─▶ Failed to fetch tarball for tinyexec@1.5.1 from https://registry.npmjs.org/tinyexec/-/tinyexec-1.5.1.tgz in offline mode: snapshot not present in local store\n  help: Drop `--offline` (or `offline=true` in pnpm-workspace.yaml) or run an online install first to populate the store.\n";

/// What pnpm prints offline where it keeps no word of a package.
const PNPM_NO_META: &str = "Error: ERR_PNPM_META_FETCH_FAIL\n\n  × installing dependencies\n  ╰─▶ ERR_PNPM_NO_OFFLINE_META: Failed to resolve @oxlint/binding-darwin-arm64 in package mirror /home/x/.cache/pnpm/v12/metadata-full/https%3A+registry.npmjs.org/@oxlint/binding-darwin-arm64.jsonl\n";

/// What pnpm prints where the registry refuses the connection, once it has
/// tried again as often as it does by default.
const PNPM_REFUSED: &str = "Error: ERR_PNPM_META_FETCH_FAIL\n\n  × installing dependencies\n  ╰─▶ ERR_PNPM_RESOLVING_NPM_RESOLVER_NETWORK_ERROR: Failed to fetch metadata from http://127.0.0.1:9/@typescript%2Ftypescript-darwin-x64: error sending request: client error (Connect): tcp connect error: Connection refused (os error 61)\n";

/// What pnpm prints where the registry answers that it holds no such package.
const PNPM_NO_PACKAGE: &str = "Error: ERR_PNPM_META_FETCH_FAIL\n\n  × installing dependencies\n  ╰─▶ ERR_PNPM_RESOLVING_NPM_RESOLVER_NETWORK_ERROR: Failed to fetch metadata from https://registry.npmjs.org/no-such-package: HTTP status client error (404 Not Found)\n";

/// What `reuse` prints of a `REUSE.toml` whose `precedence` holds uv's words of
/// a network turned off.
const REUSE_QUOTES_OFFLINE: &str = "Usage: reuse lint [OPTIONS]\nTry 'reuse lint --help' for help.\n\nError: 'REUSE.toml' could not be parsed. We received the following error message: The value of 'precedence' must be one of ('aggregate', 'closest', 'override') (got 'Packages were unavailable because the network was disabled')\n";

/// What `reuse` prints of a `REUSE.toml` whose `precedence` holds uv's words of
/// a connection refused.
const REUSE_QUOTES_REFUSED: &str = "Usage: reuse lint [OPTIONS]\nTry 'reuse lint --help' for help.\n\nError: 'REUSE.toml' could not be parsed. We received the following error message: The value of 'precedence' must be one of ('aggregate', 'closest', 'override') (got 'error: Failed to fetch, cause: client error (Connect)')\n";

/// What `cargo shear` prints on standard error of a manifest with a bad line,
/// whose comment holds cargo's words of a crate that is not on the machine.
const SHEAR_QUOTES: &str = "error: invalid type: integer `7`, expected a string or workspace\n --> Cargo.toml:4:11\n  |\n4 | edition = 7 # attempting to make an HTTP request, but --offline was specified\n  |           ^\n";

/// What cargo-deny prints of the same manifest.
const DENY_QUOTES: &str = "{\"fields\":{\"level\":\"ERROR\",\"message\":\"failed to fetch crates: error: invalid type: integer `7`, expected a string or workspace\\n --> Cargo.toml:4:11\\n  |\\n4 | edition = 7 # attempting to make an HTTP request, but --offline was specified\\n  |           ^\\n\",\"timestamp\":\"2026-12-28T14:13:25.680737Z\"},\"type\":\"log\"}\n{\"fields\":{\"level\":\"ERROR\",\"message\":\"`cargo metadata` exited with an error: error: invalid type: integer `7`, expected a string or workspace\\n --> Cargo.toml:4:11\\n  |\\n4 | edition = 7 # attempting to make an HTTP request, but --offline was specified\\n  |           ^\\n\",\"timestamp\":\"2026-12-28T14:13:25.746152Z\"},\"type\":\"log\"}\n";

/// The licence stage's command line.
const REUSE: &str = "uvx --from reuse[charset-normalizer]==6.3.0 reuse --root . lint --lines";

/// What the licence stage asks uv where uv resolved no version, in the
/// conditions of the first run: no switch of its own makes uv work offline.
const ASKED: &str = "uvx --from reuse==6.3.0 reuse --version";

/// The line of the licence stage where uv was told to work offline.
const REUSE_LINE: &str = "stage `reuse` could not reach its far side: `uvx --from reuse==6.3.0 reuse --version` says \"hint: Packages were unavailable because the network was disabled\". Nothing it checks was judged. — fix: Run `cargo xtask verify --fast` again with the network.";

/// A program that ends with `code`, having printed on standard error.
fn stopped(code: i32, printed: &str) -> Answer {
    Answer::Exits(code, String::new(), printed.to_owned())
}

/// The clean machine, on which `command` ends with `code`, having printed on
/// standard error.
fn ending(command: &str, code: i32, printed: &str) -> Fake {
    Fake::clean().answering(command, stopped(code, printed))
}

/// The clean machine, on which uv resolves no version of `reuse`, and says
/// `asked` where it is asked for the package without its extra.
fn unresolved(asked: &str) -> Fake {
    Fake::clean()
        .answering(REUSE, stopped(1, UV_UNRESOLVED))
        .answering(ASKED, stopped(1, asked))
}

/// The lines of `err` that say a stage could not reach its far side.
fn unreached(err: &[String]) -> Vec<&str> {
    err.iter()
        .map(String::as_str)
        .filter(|line| line.starts_with("stage `"))
        .collect()
}

/// How the lints end on `machine`: the exit, the name of each failed tool,
/// and each line that says a stage could not reach its far side.
fn ended(machine: &Fake) -> (Exit, Vec<String>, Vec<String>) {
    let run = run("verify --fast", machine);
    let named = |line: &str| {
        let (name, _) = line.strip_prefix("tool `")?.split_once("` failed: ")?;
        Some(name.to_owned())
    };
    (
        run.exit,
        tool_lines(&run.err).into_iter().filter_map(named).collect(),
        unreached(&run.err).into_iter().map(str::to_owned).collect(),
    )
}

/// The end of the lints whose one failed tool is `tool`, with no far side out
/// of reach.
fn failed(tool: &str) -> (Exit, Vec<String>, Vec<String>) {
    (Exit::ToolFailed, vec![tool.to_owned()], Vec::new())
}

/// A stage that could not reach its far side says so by its name, and the run exits 3.
///
/// Scenario: outside git, where every lint runs and finds nothing but one
/// that cannot reach what it downloads from, a machine for each: `reuse`
/// told to work offline with nothing kept, and with the index refusing the
/// connection, at uv's one try and once it has tried again; `deny` and `shear`, which cargo gives no crate of another
/// platform; and `site`, whose store lacks a package, whose cache lacks the
/// word of one, and whose registry refuses the connection.
///
/// Expected behavior:
/// - each run exits 3, prints nothing on standard output, and names no
///   failed tool;
/// - its one line for a stage, whole, names the stage, the command, what the
///   program says, and the command to run again: with the network, or for
///   cargo's two once `cargo fetch --locked` has run;
/// - the stage's note counts no finding and no failed tool, and ends by
///   saying that it could not reach its far side.
#[test]
fn a_stage_that_could_not_reach_its_far_side_says_so_by_its_name_and_the_run_exits_three() {
    let again = "Run `cargo xtask verify --fast` again with the network.";
    let fetched =
        "Run `cargo fetch --locked` with the network, then `cargo xtask verify --fast` again.";
    let install = "pnpm install --frozen-lockfile --prefer-offline";
    let offline = "\"attempting to make an HTTP request, but --offline was specified\"";
    let disabled = "\"hint: Packages were unavailable because the network was disabled\"";
    let cases = [
        ("reuse", ASKED, unresolved(UV_OFFLINE), disabled, again),
        (
            "reuse",
            REUSE,
            ending(REUSE, 2, UV_REFUSED),
            "\"error: Failed to fetch\" and \"cause: client error (Connect)\"",
            again,
        ),
        (
            "reuse",
            REUSE,
            ending(REUSE, 2, UV_RETRIED),
            "\"cause: Failed to fetch\" and \"cause: client error (Connect)\"",
            again,
        ),
        (
            "deny",
            "cargo deny --offline --format json --config deny.toml check licenses bans sources",
            ending("cargo deny", 1, DENY_OFFLINE),
            offline,
            fetched,
        ),
        (
            "shear",
            "cargo shear --offline --format json --locked",
            ending("cargo shear", 2, SHEAR_OFFLINE),
            offline,
            fetched,
        ),
        (
            "site",
            install,
            ending(install, 1, PNPM_NO_TARBALL),
            "\"ERR_PNPM_NO_OFFLINE_TARBALL\"",
            again,
        ),
        (
            "site",
            install,
            ending(install, 1, PNPM_NO_META),
            "\"ERR_PNPM_NO_OFFLINE_META\"",
            again,
        ),
        (
            "site",
            install,
            ending(install, 1, PNPM_REFUSED),
            "\"ERR_PNPM_RESOLVING_NPM_RESOLVER_NETWORK_ERROR\" and \"client error (Connect)\"",
            again,
        ),
    ];
    for (stage, command, machine, says, fix) in cases {
        let run = run("verify --fast", &machine);

        assert_eq!(run.exit, Exit::Unanswered, "{stage}: {:#?}", run.err);
        assert_eq!(run.exit.code(), 3);
        assert_eq!(run.out, Vec::<String>::new());
        assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
        assert_eq!(
            unreached(&run.err),
            [format!(
                "stage `{stage}` could not reach its far side: `{command}` says {says}. Nothing it checks was judged. — fix: {fix}"
            )]
        );
        let note = (run.err.iter())
            .find(|line| line.starts_with(&format!("note: `{stage}` ran ")))
            .map_or("", String::as_str);
        assert!(
            note.contains("with 0 finding(s) and 0 failed tool(s).")
                && note.ends_with(" It could not reach its far side."),
            "{note}"
        );
    }
}

/// A failed tool outranks a stage not reached, a finding outranks both, and each is printed.
///
/// Scenario: outside git, `reuse` cannot reach the index; on the first
/// machine `pnpm` is not on `PATH`, and on the second `rustfmt` would write
/// `crates/a.rs` otherwise and `pnpm` is missing too.
///
/// Expected behavior:
/// - the first run exits 2 and the second 1;
/// - each prints the one line of `reuse`, whole, and the one failed tool,
///   `pnpm`;
/// - the first prints no finding, and the second one, at `crates/a.rs`.
#[test]
fn a_failed_tool_outranks_a_stage_not_reached_and_a_finding_outranks_both() {
    let failed = || unresolved(UV_OFFLINE).answering("pnpm", Answer::Missing);
    let found = failed().answering("cargo fmt", exits(1, "Diff in /r/crates/a.rs:3:\n"));

    let (failed, found) = (
        run("verify --fast", &failed()),
        run("verify --fast", &found),
    );

    assert_eq!((failed.exit.code(), found.exit.code()), (2, 1));
    for run in [&failed, &found] {
        assert_eq!(unreached(&run.err), [REUSE_LINE]);
        let tools = tool_lines(&run.err);
        assert_eq!(tools.len(), 1, "{tools:?}");
        assert!(tools[0].starts_with("tool `pnpm` failed: "), "{tools:?}");
    }
    assert_eq!(failed.out, Vec::<String>::new());
    assert_eq!(found.out.len(), 1, "{:?}", found.out);
    assert!(
        found.out[0].starts_with("[rustfmt] crates/a.rs:3: "),
        "{:?}",
        found.out
    );
}

/// What only looks like a far side out of reach is a failed tool.
///
/// Scenario: outside git, a machine for each: `reuse`, of which uv resolves
/// no version, with its extra or without; `reuse` again, where uv fails to
/// fetch and does not say that no connection was made, which is what it prints
/// at a refused one less that line, in each of its two forms; `site`, whose registry answers that it
/// holds no such package; `shear`, to which cargo says that the lockfile
/// holds another checksum of a crate; and `site` again, whose own build ends
/// with code 1 and prints uv's words of a network turned off.
///
/// Expected behavior:
/// - each run exits 2, and names one failed tool: `reuse` three times, `pnpm`,
///   `cargo-shear` and `docusaurus`;
/// - none says that a stage could not reach its far side.
#[test]
fn what_only_looks_like_a_far_side_out_of_reach_is_a_failed_tool() {
    let connected = |printed: &str| printed.replace("  cause: client error (Connect)\n", "");
    let (once, retried) = (connected(UV_REFUSED), connected(UV_RETRIED));
    let cases = [
        ("reuse", unresolved(UV_NO_VERSION)),
        ("reuse", ending(REUSE, 2, &once)),
        ("reuse", ending(REUSE, 2, &retried)),
        ("pnpm", ending("pnpm install", 1, PNPM_NO_PACKAGE)),
        ("cargo-shear", ending("cargo shear", 2, CHECKSUM)),
        ("docusaurus", ending("pnpm run build", 1, UV_OFFLINE)),
    ];
    assert_ne!(once, UV_REFUSED);
    assert_ne!(retried, UV_RETRIED);
    for (tool, machine) in cases {
        assert_eq!(ended(&machine), failed(tool));
    }
}

/// `reuse` that quotes uv's words from a file of the change is a failed tool.
///
/// Scenario: outside git, `reuse` stops at a `REUSE.toml` whose `precedence`
/// holds uv's words, once those of a network turned off and once those of a
/// connection refused, and quotes the value.
///
/// Expected behavior:
/// - each run exits 2, and names one failed tool, `reuse`;
/// - neither says that a stage could not reach its far side.
#[test]
fn reuse_that_quotes_uv_s_words_from_a_file_of_the_change_is_a_failed_tool() {
    for quoted in [REUSE_QUOTES_OFFLINE, REUSE_QUOTES_REFUSED] {
        assert_eq!(ended(&ending(REUSE, 2, quoted)), failed("reuse"));
    }
}

/// `shear` or `deny` that quotes cargo's words from a manifest is a failed tool.
///
/// Scenario: outside git, a manifest holds a bad line whose comment holds
/// cargo's words of a crate that is not on the machine; `shear` quotes the
/// line on standard error, and `deny` in the message of its own log.
///
/// Expected behavior:
/// - each run exits 2, and names one failed tool, `cargo-shear` or
///   `cargo-deny`;
/// - neither says that a stage could not reach its far side.
#[test]
fn shear_or_deny_that_quotes_cargo_s_words_from_a_manifest_is_a_failed_tool() {
    let shear = ending("cargo shear", 2, SHEAR_QUOTES);
    let deny = ending("cargo deny", 1, DENY_QUOTES);

    assert_eq!(ended(&shear), failed("cargo-shear"));
    assert_eq!(ended(&deny), failed("cargo-deny"));
}

/// A version that does not exist, asked for with the network up, is a failed tool.
///
/// Scenario: outside git, uv resolves no version of the package that the
/// licence stage runs; asked for it without its extra, it says what it says
/// with the network up, that there is no such version.
///
/// Expected behavior:
/// - uv is asked once for the package without its extra, in the folder of the
///   first run, by the command that tells it nothing of working offline,
///   whole, since uv told so would say that its network was off whatever the
///   reason;
/// - the run exits 2, and its one failed tool is `reuse`;
/// - it prints no line of a stage that could not reach its far side.
#[test]
fn a_version_that_does_not_exist_with_the_network_up_is_a_failed_tool() {
    let machine = unresolved(UV_NO_VERSION);

    let run = run("verify --fast", &machine);

    assert_eq!(
        machine.lines("reuse --version"),
        ["uvx --from reuse==6.3.0 reuse --version"]
    );
    assert_eq!(machine.folders("reuse --version"), machine.folders(REUSE));
    assert_eq!(run.exit, Exit::ToolFailed);
    let tools = tool_lines(&run.err);
    assert_eq!(tools.len(), 1, "{tools:?}");
    assert!(tools[0].starts_with("tool `reuse` failed: "), "{tools:?}");
    assert_eq!(unreached(&run.err), Vec::<&str>::new());
}

/// uv is asked again only where it resolved no version, and is always told to print no colour.
///
/// Scenario: outside git, in a session that asks for colour, a machine on
/// which uv resolves no version of `reuse`, and one on which the index refuses
/// the connection each time uv tries.
///
/// Expected behavior:
/// - on the first, uv is asked twice, for the package with its extra and then
///   without, and on the second once, with it;
/// - each finds `NO_COLOR` set to `1`, under which uv puts no colour inside
///   the words that are read.
#[test]
fn uv_is_asked_again_only_where_it_resolved_no_version_and_always_without_colour() {
    let machines = [
        (unresolved(UV_OFFLINE), vec![REUSE, ASKED]),
        (ending(REUSE, 2, UV_RETRIED), vec![REUSE]),
    ];
    for (machine, asked) in machines {
        let machine = machine.with_var("FORCE_COLOR", "1");

        run("verify --fast", &machine);

        assert_eq!(machine.lines("uvx"), asked);
        assert_eq!(
            machine.found("uvx", "NO_COLOR"),
            vec![Some("1".to_owned()); asked.len()]
        );
    }
}
