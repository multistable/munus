// SPDX-License-Identifier: Apache-2.0
//! The guards on perch's key and on what perch answers: no key starts no
//! perch; the key and the endpoint reach perch only by inheritance, and the
//! key by no line the tool prints; perch starts with a home of its own and
//! without the variables that choose its model, its account or another key;
//! another version is a failed tool; and perch's exit 1, or an answer
//! without the fields read, is never clean.

use xtask::finding::Exit;

use super::{KEY, Machine, PERCH, checked, holding, run, tree};

/// The variables perch must start without, named by the test and not taken
/// from the tool, so that one taken out of the tool's list is found, and one
/// put in it is too: `PERCH_BASE_URL` is not among them, since it names the
/// API's endpoint that the workflow gives.
const REMOVED: [&str; 8] = [
    "PERCH_MODEL_ID",
    "PERCH_MAX_QUESTIONS",
    "PERCH_MAX_OPTIONS",
    "PERCH_CONTEXT_LENGTH",
    "PERCH_ORGANIZATION",
    "PERCH_REPOSITORY",
    "OPENAI_API_KEY",
    "TYPESAFE_API_KEY",
];

/// With no key the rules' and the cases' form is checked, and no perch starts.
///
/// Scenario: a machine with no `PERCH_API_KEY`, the rule `why` with a breach
/// and a hold, each in its form.
///
/// Expected behavior:
/// - `cargo xtask semantic` exits 2;
/// - it prints one line, `why`'s cases counted and not judged;
/// - its standard error holds the one tool line that says no key is set,
///   whole;
/// - it starts no perch and no git.
#[test]
fn with_no_key_the_form_is_checked_and_no_perch_starts() {
    let machine = holding(&tree());

    let run = run("semantic", &machine);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        run.out,
        ["why: 2 cases, 1 breaches and 1 that hold, not judged."]
    );
    assert_eq!(
        run.err,
        [
            "tool `perch` failed: `PERCH_API_KEY` is not set, so perch was not started and nothing was judged; only the workflow `semantic` on GitHub holds the key. — fix: Push the change and read the job `semantic` of its pull request, which judges the change and each rule it touches; here the tool checks the rules' and the cases' form alone."
        ]
    );
    assert!(
        machine
            .ran()
            .iter()
            .all(|invocation| invocation.program == "cargo"),
        "{:?}",
        machine.ran()
    );
}

/// The key reaches perch by inheritance alone, and no line the tool prints holds it.
///
/// Scenario: a machine whose `PERCH_API_KEY` is a sentinel, the rule `why`
/// and its cases; perch echoes the sentinel in what it spends for each case,
/// and its scan of the change since `abc` ends with exit 1 and the sentinel
/// in its last words.
///
/// Expected behavior:
/// - the measuring run and the change's run each print no line that holds
///   the sentinel, on either stream;
/// - no program the tool starts is given the sentinel in its command line or
///   in a variable it sets;
/// - every perch starts with `HOME` set to the tier's own folder under the
///   build folder, and no other variable set, so that `PERCH_BASE_URL`, the
///   endpoint, reaches it by inheritance as the key does;
/// - every perch starts without each of the eight variables that would
///   choose its model, its account or another key, or change what it asks,
///   named here one by one, and with no other removed.
#[test]
fn the_key_reaches_perch_by_inheritance_and_no_line_the_tool_prints() {
    let spent = format!("1 request  1k tokens in / 10 out  $0.0001 {KEY}");
    let machine = holding(&tree())
        .keyed()
        .answering("diff --name-status", (0, "M\0tools/a.rs\0", ""))
        .answering("ls-files", (0, "", ""))
        .answering(
            "scan --since",
            (1, "", &format!("perch: the key {KEY} was refused")),
        )
        .answering("tools/a.rs::", (3, &checked(1, Some(0.9)), &spent));

    let runs = [
        run("semantic", &machine),
        run("semantic --base abc", &machine),
    ];

    for run in &runs {
        for line in run.out.iter().chain(&run.err) {
            assert!(!line.contains(KEY), "{line}");
        }
    }
    let ran = machine.ran();
    for invocation in &ran {
        assert!(
            !invocation.args.iter().any(|arg| arg.contains(KEY)),
            "{invocation:?}"
        );
        assert!(
            !invocation.env.iter().any(|(_, value)| value.contains(KEY)),
            "{invocation:?}"
        );
    }
    let started: Vec<_> = ran
        .iter()
        .filter(|invocation| invocation.args.first().map(String::as_str) == Some(PERCH))
        .collect();
    assert_eq!(started.len(), 3, "{started:?}");
    for invocation in started {
        assert_eq!(invocation.program, "node");
        assert_eq!(
            invocation.env,
            [(
                "HOME".to_owned(),
                "/r/target/xtask/semantic/home".to_owned()
            )]
        );
        assert_eq!(invocation.unset, REMOVED);
    }
}

/// Perch at another version than its pin is a failed tool, and is not started.
///
/// Scenario: a machine with the key, the rule `why` and its cases, where the
/// installed perch is `0.5.1` and `.perch/package.json` pins `0.5.2`.
///
/// Expected behavior:
/// - `cargo xtask semantic` exits 2 and prints no line on standard output;
/// - its standard error holds the one tool line that names both versions,
///   whole;
/// - it starts no perch.
#[test]
fn perch_at_another_version_than_its_pin_is_a_failed_tool_and_is_not_started() {
    let machine = holding(&tree())
        .with_file(
            ".perch/node_modules/@lakeday/perch/package.json",
            r#"{"version":"0.5.1"}"#,
        )
        .keyed();

    let run = run("semantic", &machine);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        run.err,
        [
            "tool `perch` failed: The perch installed under `.perch/node_modules/@lakeday/perch` is `0.5.1`, and `.perch/package.json` pins `0.5.2`. — fix: Install perch from its lockfile with `pnpm --dir .perch install --frozen-lockfile --ignore-scripts`, as the workflow `semantic` does."
        ]
    );
    assert_eq!(machine.perch(), Vec::<String>::new());
}

/// Perch's exit 1 is its far side unanswered, and the run exits 3.
///
/// Scenario: a machine with the key, the rule `why` and its cases; the
/// change since `abc` touches `tools/a.rs`, and perch's scan ends with exit
/// 1, saying that two batches of requests failed.
///
/// Expected behavior:
/// - `cargo xtask semantic --base abc` ends `Unanswered`, whose process exit
///   is 3, and prints no line on standard output;
/// - its standard error holds the one line that says perch's far side
///   did not answer, with perch's last words, whole;
/// - no case is judged after it.
#[test]
fn perch_s_exit_one_is_its_far_side_unanswered_and_the_run_exits_three() {
    let machine = holding(&tree())
        .keyed()
        .answering("diff --name-status", (0, "M\0tools/a.rs\0", ""))
        .answering("ls-files", (0, "", ""))
        .answering(
            "scan --since",
            (1, "", "perch: two batches of requests failed"),
        );

    let run = run("semantic --base abc", &machine);

    assert_eq!(run.exit, Exit::Unanswered);
    assert_eq!(run.exit.code(), 3);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        run.err,
        [
            "check `perch` could not reach its far side: Perch's far side did not answer, or perch could not run (exit 1): perch: two batches of requests failed. — fix: Read the job's log for perch's own words, and run the workflow again; nothing it did not answer was judged."
        ]
    );
    assert_eq!(machine.perch().len(), 1);
}

/// An answer without the fields the tool reads is a failed tool, never clean.
///
/// Scenario: a machine with the key, the rule `why` and its cases; perch's
/// scan of the change since `abc` exits 0 and prints `{}`; and, apart, on a
/// machine where the change touches the case `bad`, perch's scan finds
/// nothing changed and its checks exit 0 and print `{}`.
///
/// Expected behavior:
/// - the scan's run exits 2, with the one tool line that says the answer
///   holds no `issues`, whole;
/// - the checks' run exits 2, and prints `why`'s line with no case judged,
///   and the tool line that says the answer holds no `checked` and `broken`,
///   once for each case.
#[test]
fn an_answer_without_the_fields_read_is_a_failed_tool_and_never_clean() {
    let touching = |touched: &str| -> Machine {
        holding(&tree())
            .keyed()
            .answering("diff --name-status", (0, touched, ""))
            .answering("ls-files", (0, "", ""))
    };
    let shown = format!("node {PERCH}");
    let scanned = run(
        "semantic --base abc",
        &touching("M\0tools/a.rs\0").answering("scan --since", (0, "{}", "")),
    );
    let checks = run(
        "semantic --base abc",
        &touching("M\0.perch/cases/why/bad.toml\0")
            .answering("scan --since", (0, "Nothing changed since abc.", ""))
            .answering("check tools/a.rs::", (0, "{}", "")),
    );

    assert_eq!(scanned.exit, Exit::ToolFailed);
    assert_eq!(
        scanned.err,
        [format!(
            "tool `perch` failed: Perch's answer holds no `issues`, so it is read as no answer and never as clean. — fix: Run `{shown} scan --since abc --filter type=lint --json --out /r/target/xtask/semantic/change` alone, and read what it prints."
        )]
    );
    assert_eq!(checks.exit, Exit::ToolFailed);
    assert_eq!(
        checks.out,
        ["why: 0 of 0 cases judged right; 0 of 0 breaches found, 0 of 0 that hold passed."]
    );
    let unread: Vec<&String> = checks
        .err
        .iter()
        .filter(|line| line.contains("holds no `checked` and `broken`"))
        .collect();
    assert_eq!(unread.len(), 2, "{:?}", checks.err);
}
