// SPDX-License-Identifier: Apache-2.0
//! Each rule judged over its labelled cases, and a change judged by every
//! rule, with a fake perch that answers as perch's documents state.

use xtask::args::semantic::judge;
use xtask::changed::Base;
use xtask::context::Context;
use xtask::finding::Exit;

use super::{Machine, PERCH, checked, holding, rule, run, tree};

/// What perch's scan prints for one break of `why` at line 3 of `tools/a.rs`.
const SCANNED: &str = r#"{"run":{"methods":1},"issues":[{"id":"1","rule":"why","path":"tools/a.rs","line":3,"name":"f","broken":0.91,"lint":{"rule":"why","broken":0.91}}],"usage":{"jev-latest":{"requests":2,"input":10,"output":2,"billedNanos":200000}}}"#;

/// The folder each case of `why` is laid out in, up to its hash.
const CASES: &str = "/r/target/xtask/semantic/cases/why/";

/// Each rule is judged over its cases, and a case judged wrong is a note at the case.
///
/// Scenario: a machine with the key, the rule `why` with a breach `bad` and
/// a hold `good`; perch's check lists a break of `why` in both, 90% and 80%
/// sure, so it judges the hold wrong.
///
/// Expected behavior:
/// - `cargo xtask semantic` exits 0;
/// - it prints one line: `why`, 1 of 2 cases judged right, 1 of 1 breaches
///   found, 0 of 1 that hold passed;
/// - its standard error holds the note at the hold, whole, and no tool line;
/// - perch's two checks ask `why` of each unit, each in the case's own
///   folder, with its results under that folder;
/// - each folder holds the case's file and the rule's file, and is
///   committed by git.
#[test]
fn each_rule_is_judged_over_its_cases_and_a_wrong_case_is_a_note_at_the_case() {
    let machine = holding(&tree())
        .keyed()
        .answering("tools/a.rs::bad", (3, &checked(1, Some(0.9)), ""))
        .answering("tools/a.rs::good", (3, &checked(1, Some(0.8)), ""));

    let run = run("semantic", &machine);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(
        run.out,
        ["why: 1 of 2 cases judged right; 1 of 1 breaches found, 0 of 1 that hold passed."]
    );
    assert_eq!(
        run.err,
        [
            "note: [why] .perch/cases/why/good.toml:1: The case is labelled a hold, and perch judged a break of it, 80% sure. — fix: Read the case beside the rule in `.perch/rules/why.yaml`: reword the rule, or the case's label where it is wrong, and judge the rule again; its measured result goes to its owner before it gates."
        ]
    );
    let perch = machine.perch();
    assert_eq!(perch.len(), 2, "{perch:?}");
    for (line, unit) in perch.iter().zip(["bad", "good"]) {
        let folder = line
            .strip_prefix(&format!(
                "check tools/a.rs::{unit} --rules why --json --out {CASES}{unit}-"
            ))
            .and_then(|rest| rest.strip_suffix("/.out"))
            .unwrap_or_else(|| panic!("{line}"));
        let folder = format!("{CASES}{unit}-{folder}");
        let read = |path: &str| {
            xtask::system::System::read(&machine, std::path::Path::new(&format!("{folder}/{path}")))
        };
        assert_eq!(read("tools/a.rs"), Ok(format!("fn {unit}() {{}}\n")));
        assert_eq!(read(".perch/rules/why.yaml"), Ok(rule("why", "false")));
        let committed = machine.ran().iter().any(|invocation| {
            invocation.program == "git"
                && invocation.args.contains(&"commit".to_owned())
                && invocation.cwd == std::path::Path::new(&folder)
        });
        assert!(committed, "{folder}");
    }
}

/// A case of which perch asked the rule nothing is a finding, and never a hold.
///
/// Scenario: a machine with the key, the rule `why` with its breach and its
/// hold; perch's check finds the breach, and of the hold says it asked no
/// rule.
///
/// Expected behavior:
/// - `cargo xtask semantic` exits 1;
/// - it prints the line of `why`, the hold left out of its counts, and the
///   `[semantic]` finding at the hold, whole.
#[test]
fn a_case_perch_asked_nothing_is_a_finding_and_never_a_hold() {
    let machine = holding(&tree())
        .keyed()
        .answering("tools/a.rs::bad", (3, &checked(1, Some(0.9)), ""))
        .answering("tools/a.rs::good", (0, &checked(0, None), ""));

    let run = run("semantic", &machine);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "why: 1 of 1 cases judged right; 1 of 1 breaches found, 0 of 0 that hold passed.",
            "[semantic] .perch/cases/why/good.toml:1: Perch asked the rule `why` nothing of the unit `tools/a.rs::good`, so the case judges nothing. — fix: Give the case a unit that the rule's `where` and `each` cover, in `.perch/rules/why.yaml`.",
        ]
    );
}

/// A break in a change of a rule that does not gate is a warning on its line, and the run exits 0.
///
/// Scenario: a machine with the key, the rule `why` and its cases; the
/// change since `abc` touches `tools/a.rs` alone, and perch's scan lists one
/// break of `why` there, at line 3, 91% sure, with its usage.
///
/// Expected behavior:
/// - `cargo xtask semantic --base abc --format github` exits 0 and prints
///   no line on standard output;
/// - its standard error holds the `::warning` at `tools/a.rs` line 3, its
///   `%` escaped as GitHub's commands ask, and the note of what perch judged
///   and what it billed, whole;
/// - perch runs once, a scan of the rules alone since `abc`, its results
///   under the build folder, and no case is judged.
#[test]
fn a_change_s_break_of_a_rule_that_does_not_gate_is_a_warning_and_exits_zero() {
    let machine = holding(&tree())
        .keyed()
        .answering("diff --name-status", (0, "M\0tools/a.rs\0", ""))
        .answering("ls-files", (0, "", ""))
        .answering(PERCH, (0, SCANNED, ""));

    let run = run("semantic --base abc --format github", &machine);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        run.err,
        [
            "::warning file=tools/a.rs,line=3,title=why::Perch judges that `f` breaks the rule `why`, 91%25 sure. — fix: Read the rule in `.perch/rules/`, and mend the code; where it holds, say why on the pull request, so that it can become a labelled case.",
            "note: perch judged the change since `abc`: 1 break(s); 2 request(s) of `jev-latest`, $0.0002.",
        ]
    );
    assert_eq!(
        machine.perch(),
        ["scan --since abc --filter type=lint --json --out /r/target/xtask/semantic/change"]
    );
}

/// A change to a rule's cases judges that rule over them after the change.
///
/// Scenario: a machine with the key, the rule `why` and its cases; the
/// change since `abc` touches the case `bad` alone, so perch's scan finds
/// nothing changed that a rule asks of; its checks find the breach and pass
/// the hold.
///
/// Expected behavior:
/// - `cargo xtask semantic --base abc` exits 0;
/// - it prints the line of `why`, 2 of 2 cases judged right;
/// - its standard error holds the note that perch read no unit;
/// - perch runs three times: the scan, then a check of each case.
#[test]
fn a_change_to_a_rule_s_cases_judges_that_rule_over_them() {
    let machine = holding(&tree())
        .keyed()
        .answering(
            "diff --name-status",
            (0, "M\0.perch/cases/why/bad.toml\0", ""),
        )
        .answering("ls-files", (0, "", ""))
        .answering("tools/a.rs::bad", (3, &checked(1, Some(0.9)), ""))
        .answering("tools/a.rs::good", (0, &checked(1, None), ""))
        .answering("scan --since", (0, "Nothing changed since abc.\n", ""));

    let run = run("semantic --base abc", &machine);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(
        run.out,
        ["why: 2 of 2 cases judged right; 1 of 1 breaches found, 1 of 1 that hold passed."]
    );
    assert_eq!(
        run.err,
        ["note: perch read no unit: nothing that a rule asks of changed since `abc`."]
    );
    let perch = machine.perch();
    assert_eq!(perch.len(), 3, "{perch:?}");
    assert!(perch[0].starts_with("scan --since abc"), "{perch:?}");
    assert!(
        perch[1].starts_with("check tools/a.rs::bad --rules why"),
        "{perch:?}"
    );
    assert!(
        perch[2].starts_with("check tools/a.rs::good --rules why"),
        "{perch:?}"
    );
}

/// A break of a rule its owner approved to gate is a finding, and nothing else is.
///
/// Scenario: the tier judged with `why` named among the rules that gate, on
/// a machine with the key where `why` states `gate: true`, and perch's scan
/// of the change since `abc` lists one break of it; the same, judged with no
/// rule approved, where `why` states `gate: false`.
///
/// Expected behavior:
/// - with `why` approved, the break is one finding at `tools/a.rs` line 3,
///   no note at a place, and the exit is 1;
/// - with none approved, the break is a note at its place, no finding, and
///   the exit is 0.
#[test]
fn a_break_of_a_rule_approved_to_gate_is_a_finding_and_nothing_else_is() {
    let context =
        Context::from_metadata(super::METADATA, "cargo").unwrap_or_else(|why| panic!("{why}"));
    let machine = |gate: &str| {
        Machine::new(&[])
            .with_file(".perch/rules/why.yaml", &rule("why", gate))
            .with_file(".perch/cases/why/bad.toml", &super::case("breach", "bad"))
            .with_file(".perch/cases/why/good.toml", &super::case("holds", "good"))
            .keyed()
            .answering("diff --name-status", (0, "M\0tools/a.rs\0", ""))
            .answering("ls-files", (0, "", ""))
            .answering(PERCH, (0, SCANNED, ""))
    };
    let base = Base::Given("abc".to_owned());

    let gated = judge(&context, &machine("true"), &[], &base, &["why"]);
    let reported = judge(&context, &machine("false"), &[], &base, &[]);

    let places = |findings: &[xtask::finding::Finding]| -> Vec<String> {
        findings
            .iter()
            .map(|found| format!("[{}] {}:{}", found.lint, found.path, found.line))
            .collect()
    };
    assert_eq!(places(&gated.outcome.findings), ["[why] tools/a.rs:3"]);
    assert!(gated.advice.is_empty(), "{:?}", gated.advice);
    assert_eq!(gated.exit(), Exit::Findings);
    assert_eq!(places(&reported.advice), ["[why] tools/a.rs:3"]);
    assert!(
        reported.outcome.findings.is_empty(),
        "{:?}",
        reported.outcome.findings
    );
    assert_eq!(reported.exit(), Exit::Clean);
}

/// A break that perch lists of another rule is not counted for the case's rule.
///
/// Scenario: a machine with the key, the rule `why` with its breach `bad`
/// and its hold `good`; perch's check of `bad` lists a break of the rule
/// `other` alone, 95% sure, and its check of `good` lists none.
///
/// Expected behavior:
/// - `cargo xtask semantic` exits 0;
/// - it prints `why`'s line, 1 of 2 cases judged right, 0 of 1 breaches
///   found, 1 of 1 that hold passed;
/// - its standard error holds the note at the breach, that perch judged it
///   to hold, whole.
#[test]
fn a_break_perch_lists_of_another_rule_is_not_counted_for_the_case_s_rule() {
    let other = r#"{"path":"tools/a.rs","name":"bad","line":1,"checked":1,"broken":[{"rule":"other","said":"Another.","broken":0.95,"floor":0.7}],"issues":null,"note":null,"clean":false}"#;
    let machine = holding(&tree())
        .keyed()
        .answering("tools/a.rs::bad", (3, other, ""))
        .answering("tools/a.rs::good", (0, &checked(1, None), ""));

    let run = run("semantic", &machine);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(
        run.out,
        ["why: 1 of 2 cases judged right; 0 of 1 breaches found, 1 of 1 that hold passed."]
    );
    assert_eq!(
        run.err,
        [
            "note: [why] .perch/cases/why/bad.toml:1: The case is labelled a breach, and perch judged that it holds. — fix: Read the case beside the rule in `.perch/rules/why.yaml`: reword the rule, or the case's label where it is wrong, and judge the rule again; its measured result goes to its owner before it gates."
        ]
    );
}

/// A finding outranks a far side that did not answer in one run.
///
/// Scenario: a machine with the key, the rule `why` with a breach and no
/// hold, which is a finding of its form; the change since `abc` touches
/// `tools/a.rs`, and perch's scan of it ends with exit 1.
///
/// Expected behavior:
/// - `cargo xtask semantic --base abc` exits 1, the finding's exit, not 3;
/// - it prints the `[semantic]` finding of the missing hold on standard
///   output;
/// - its standard error holds the one line that says perch's far side
///   did not answer, with perch's last words.
#[test]
fn a_finding_outranks_a_far_side_that_did_not_answer() {
    let machine = Machine::new(&[])
        .with_file(".perch/rules/why.yaml", &rule("why", "false"))
        .with_file(".perch/cases/why/bad.toml", &super::case("breach", "bad"))
        .keyed()
        .answering("diff --name-status", (0, "M\0tools/a.rs\0", ""))
        .answering("ls-files", (0, "", ""))
        .answering("scan --since", (1, "", "perch: no answer"));

    let run = run("semantic --base abc", &machine);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.exit.code(), 1);
    assert_eq!(run.out.len(), 1, "{:?}", run.out);
    assert!(
        run.out[0].starts_with(
            "[semantic] .perch/rules/why.yaml:1: The rule `why` holds no case that is a hold"
        ),
        "{:?}",
        run.out
    );
    assert_eq!(
        run.err,
        [
            "check `perch` could not reach its far side: Perch's far side did not answer, or perch could not run (exit 1): perch: no answer. — fix: Read the job's log for perch's own words, and run the workflow again; nothing it did not answer was judged."
        ]
    );
}

/// A failed tool outranks a far side that did not answer in one run.
///
/// Scenario: a machine with the key and the rule `why` with a breach and a
/// hold; perch answers the breach with a text that holds none of the fields
/// read, and ends with exit 1 at the hold.
///
/// Expected behavior:
/// - `cargo xtask semantic` exits 2, the failed tool's exit, not 3;
/// - its standard error holds, in order, the line of the failed tool and
///   the one that says perch's far side did not answer, each by how it opens.
#[test]
fn a_failed_tool_outranks_a_far_side_that_did_not_answer() {
    let machine = holding(&tree())
        .keyed()
        .answering("tools/a.rs::bad", (0, "no fields", ""))
        .answering("tools/a.rs::good", (1, "", "perch: no answer"));

    let run = run("semantic", &machine);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.exit.code(), 2);
    assert_eq!(run.err.len(), 2, "{:?}", run.err);
    assert!(
        run.err[1].starts_with(
            "check `perch` could not reach its far side: Perch's far side did not answer, or perch could not run (exit 1): perch: no answer."
        ),
        "{:?}",
        run.err
    );
    assert!(
        run.err[0].starts_with(
            "tool `perch` failed: Perch's answer holds no `checked` and `broken`, so it is read as no answer and never as clean."
        ),
        "{:?}",
        run.err
    );
}
