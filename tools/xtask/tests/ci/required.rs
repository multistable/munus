// SPDX-License-Identifier: Apache-2.0
//! The steps whose failure is a verdict, held whole: the workflow as
//! committed holds each, and each way past them that was planted against the
//! earlier rules, a line added to a held step or changed in it, a value of
//! its `env:`, a key, a job's setting, or a line elsewhere that gives later
//! steps their commands, is a finding.

use xtask::ci::shape::findings;

/// The repository's workflow, as committed.
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");

const PATH: &str = ".github/workflows/ci.yml";

/// The self-check's line as the workflow writes it.
const CANARY: &str =
    "          bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"\n";

/// The held steps' names, by which their findings are known.
const SCAN: &str = "Scan the change's commits and messages for secrets";
const AUDIT: &str = "Audit the site's lockfile";
const VERIFY: &str = "Verify every stage, the change against its base";

/// The line and message of each finding of the workflow with each `old`
/// replaced by its `new`, once.
pub(super) fn planted(edits: &[(&str, &str)]) -> Vec<(u32, String)> {
    let mut text = CI.to_owned();
    for (old, new) in edits {
        assert_eq!(text.matches(old).count(), 1, "{old}");
        text = text.replacen(old, new, 1);
    }
    findings(PATH, &text)
        .into_iter()
        .map(|finding| (finding.line, finding.message))
        .collect()
}

/// The line, from 1, of the workflow's line `line`.
pub(super) fn line_of(line: &str) -> u32 {
    CI.lines()
        .position(|each| each == line)
        .and_then(|at| u32::try_from(at + 1).ok())
        .unwrap_or(0)
}

/// The line of the step named `name`.
pub(super) fn step(name: &str) -> u32 {
    line_of(&format!("      - name: {name}"))
}

/// What the shape says of a held step whose script changed.
fn script(job: &str, name: &str) -> (u32, String) {
    (
        step(name),
        format!(
            "The step `{name}` of the job `{job}` runs another script than the one `REQUIRED` states, so a failure of what it judges may not fail the run."
        ),
    )
}

/// What the shape says of a held step whose `env:` changed.
fn env(job: &str, name: &str) -> (u32, String) {
    (
        step(name),
        format!(
            "The step `{name}` of the job `{job}` gives its script another `env:` than the one `REQUIRED` states, so its commands read other values."
        ),
    )
}

/// What the shape says of a held step that states another key.
fn key(job: &str, name: &str, key: &str) -> (u32, String) {
    (
        step(name),
        format!(
            "The step `{name}` of the job `{job}` states `{key}`, so it may not run as `REQUIRED` holds it."
        ),
    )
}

/// The self-check's line given another form, `{}` being the self-check.
fn canary_as(form: &str) -> Vec<(u32, String)> {
    let line = CANARY.trim();
    planted(&[(CANARY, &format!("          {}\n", form.replace("{}", line)))])
}

/// The workflow holds every held step whole.
///
/// Scenario: the workflow as committed.
///
/// Expected behavior:
/// - `ci shape` finds nothing in it.
#[test]
fn the_workflow_holds_every_step_whole() {
    assert_eq!(findings(PATH, CI), Vec::new());
}

/// Any line added to the scan's step, or the self-check in any other form,
/// is the step's script changed.
///
/// Scenario: the self-check's line, in the held step that scans, is given
/// each form that was planted to keep it word for word or let its failure
/// through: an argument of `echo` or `:`, behind `false &&`, in the
/// background, negated, followed by `&& true` or a continued `|| true`,
/// inside `if false`, a function, a here-document; and each line that
/// changes how the lines after it run: `set -n`, a function named `bash`,
/// `PATH=`, `if true; then exit 0; fi`, `exit 0`, `exec true`, a `trap`,
/// `set +o errexit +o pipefail`, `set +e`; and a comment, which changes
/// nothing but is not the stated script either.
///
/// Expected behavior:
/// - each form is one finding, the scan's script changed, at its step.
#[test]
fn any_other_line_in_the_scan_s_step_is_its_script_changed() {
    let wanted = [script("verify", SCAN)];
    for form in [
        "echo {}",
        ": {}",
        "false && {}",
        "{} &",
        "! {}",
        "{} && true",
        "{} \\\n            || true",
        "if false; then\n            {}\n          fi",
        "never() {\n            {}\n          }",
        "cat <<'EOF'\n          {}\n          EOF",
        "set -n\n          {}",
        "bash() { :; }\n          {}",
        "PATH=\"$RUNNER_TEMP/elsewhere:$PATH\"\n          {}",
        "if true; then exit 0; fi\n          {}",
        "exit 0\n          {}",
        "exec true\n          {}",
        "trap 'exit 0' ERR\n          {}",
        "set +o errexit +o pipefail\n          {}",
        "set +e\n          {}",
        "# the self-check comes first\n          {}",
    ] {
        assert_eq!(canary_as(form), wanted, "{form}");
    }
}

/// The audit in any other form is its step's script changed.
///
/// Scenario: the held step that audits the site's lockfile, its condition
/// given another argument (`--prod`, `--audit-level critical`, `--ignore`),
/// another folder, no `!`, or `false`; a function named `pnpm` before it;
/// or its branch's `exit 1` taken out.
///
/// Expected behavior:
/// - each form is one finding, the audit's script changed, at its step.
#[test]
fn the_audit_in_any_other_form_is_its_script_changed() {
    let line = "          if ! pnpm --dir site audit; then\n";
    let wanted = [script("advisories", AUDIT)];
    for form in [
        "if ! pnpm --dir site audit --prod; then",
        "if ! pnpm --dir site audit --audit-level critical; then",
        "if ! pnpm --dir site audit --ignore GHSA-w5hq-g745-h8pq; then",
        "if ! pnpm --dir tools audit; then",
        "if pnpm --dir site audit; then",
        "if false; then",
        "pnpm() { :; }\n          if ! pnpm --dir site audit; then",
    ] {
        assert_eq!(
            planted(&[(line, &format!("          {form}\n"))]),
            wanted,
            "{form}"
        );
    }
    assert_eq!(
        planted(&[(
            "            exit 1\n          fi\n\n      # Every package of `sdk/typescript",
            "          fi\n\n      # Every package of `sdk/typescript"
        )]),
        wanted
    );
}

/// A judging command let through, or given another argument, is its step's
/// script changed.
///
/// Scenario: `verify` followed by `|| true` or given `--fast`, or a function
/// or an alias named `cargo` before it; the shape, the crates' advisories
/// and the workflow lint each followed by `|| true`; the advisories without
/// the policy's path; the plan without its base; the verdict's status kept
/// as `0`.
///
/// Expected behavior:
/// - each is one finding, the step's script changed, at that step.
#[test]
fn a_judging_command_let_through_or_given_another_argument_is_its_script_changed() {
    let verify = "        run: cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"\n";
    let line = "cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"";
    let cases = [
        (
            verify,
            format!("        run: {line} || true\n"),
            script("verify", VERIFY),
        ),
        (
            verify,
            format!("        run: {}\n", line.replace("--all", "--fast")),
            script("verify", VERIFY),
        ),
        (
            verify,
            format!("        run: |\n          cargo() {{ :; }}\n          {line}\n"),
            script("verify", VERIFY),
        ),
        (
            verify,
            format!(
                "        run: |\n          shopt -s expand_aliases\n          alias cargo=true\n          {line}\n"
            ),
            script("verify", VERIFY),
        ),
        (
            "        run: cargo xtask ci shape\n",
            "        run: cargo xtask ci shape || true\n".to_owned(),
            script("verify", "Hold the workflows to their shape"),
        ),
        (
            "        run: cargo deny --config deny.toml check advisories\n",
            "        run: cargo deny --config deny.toml check advisories || true\n".to_owned(),
            script("advisories", "Check the advisories"),
        ),
        (
            "        run: cargo deny --config deny.toml check advisories\n",
            "        run: cargo deny check advisories\n".to_owned(),
            script("advisories", "Check the advisories"),
        ),
        (
            "        run: zizmor --offline --config .github/zizmor.yml .\n",
            "        run: zizmor --offline --config .github/zizmor.yml . || true\n".to_owned(),
            script("verify", "Lint the workflows"),
        ),
        (
            " --base \"$BASE\" | tee -a",
            " | tee -a".to_owned(),
            script("plan", "Plan what the run is due"),
        ),
        (
            "2>&1 || status=$?\n",
            "2>&1 || status=0\n".to_owned(),
            script("ci-ok", "Judge the run"),
        ),
    ];
    for (old, new, wanted) in cases {
        assert_eq!(planted(&[(old, &new)]), [wanted], "{new}");
    }
}

/// What feeds a held step through its `env:` is held too.
///
/// Scenario: `verify`'s base given as `HEAD` in place of the plan's answer;
/// the verdict's due jobs given as `due=plan`; the scan's event and base
/// given so that it reads one commit; the plan's event given as the
/// schedule's; and `verify`'s step given `CARGO_ALIAS_XTASK`.
///
/// Expected behavior:
/// - each is one finding, the step's `env:` changed, at that step.
#[test]
fn a_held_step_s_env_given_another_value_or_another_name_is_found() {
    let against = "          AGAINST: ${{ needs.plan.outputs.against }}\n";
    let cases = [
        (
            against,
            "          AGAINST: HEAD\n".to_owned(),
            env("verify", VERIFY),
        ),
        (
            "          DUE: ${{ needs.plan.outputs.due }}\n        run: |\n          status=0\n",
            "          DUE: \"due=plan\"\n        run: |\n          status=0\n".to_owned(),
            env("ci-ok", "Judge the run"),
        ),
        (
            "          EVENT: ${{ github.event_name }}\n          BASE: ${{ github.event.pull_request.base.sha || github.event.before }}\n        run: |\n          waivers=",
            "          EVENT: push\n          BASE: ''\n        run: |\n          waivers="
                .to_owned(),
            env("verify", SCAN),
        ),
        (
            "          EVENT: ${{ github.event_name }}\n          REF: ${{ github.ref }}\n",
            "          EVENT: schedule\n          REF: ${{ github.ref }}\n".to_owned(),
            env("plan", "Plan what the run is due"),
        ),
        (
            against,
            format!("{against}          CARGO_ALIAS_XTASK: run --quiet --package replay --\n"),
            env("verify", VERIFY),
        ),
    ];
    for (old, new, wanted) in cases {
        assert_eq!(planted(&[(old, &new)]), [wanted], "{new}");
    }
}

/// A held step that states another key is found.
///
/// Scenario: the audit's step given `if: false`, and the shape's step given
/// a `working-directory`.
///
/// Expected behavior:
/// - each is one finding, naming the key, at that step.
#[test]
fn a_held_step_that_states_another_key_is_found() {
    let skipped = planted(&[(
        "      - name: Audit the site's lockfile\n",
        "      - name: Audit the site's lockfile\n        if: false\n",
    )]);
    let moved = planted(&[(
        "      - name: Hold the workflows to their shape\n        id: shape\n",
        "      - name: Hold the workflows to their shape\n        id: shape\n        working-directory: site\n",
    )]);

    assert_eq!(skipped, [key("advisories", AUDIT, "if")]);
    assert_eq!(
        moved,
        [key(
            "verify",
            "Hold the workflows to their shape",
            "working-directory"
        )]
    );
}

/// A held step out of its order, renamed, or copied into another step is
/// found.
///
/// Scenario: the workflow lint's step moved before the shape's; the scan's
/// step given another name; and the self-check copied into a step that is
/// not held, beside the real one.
///
/// Expected behavior:
/// - the moved step is two findings at its own line: that it is not run
///   after the step before it, and that its line, held nowhere there, names
///   the lint;
/// - the renamed step is found first as the scan's step not run, then by
///   each of its lines that names a command, all at the renamed step;
/// - the copy is one finding, that a line names the self-check outside the
///   held steps.
#[test]
fn a_held_step_out_of_order_renamed_or_copied_is_found() {
    let lint = "      - name: Lint the workflows\n        id: zizmor\n        run: zizmor --offline --config .github/zizmor.yml .\n\n";
    let shape = "      - name: Hold the workflows to their shape\n";
    let moved = planted(&[(lint, ""), (shape, &format!("{lint}{shape}"))]);
    let renamed = planted(&[(
        &format!("      - name: {SCAN}\n"),
        "      - name: Scan the change\n",
    )]);
    let clear = "          rm -rf target/xtask target/nextest target/package target/doc\n";
    let copied = planted(&[(clear, &format!("{clear}{CANARY}"))]);
    let shape_line = step("Hold the workflows to their shape");

    assert_eq!(
        moved,
        [
            (
                shape_line,
                "The job `verify` does not run the step `Lint the workflows`, after the step `Hold the workflows to their shape`, as `REQUIRED` states it, so a failure of it may not fail the run.".to_owned()
            ),
            (
                shape_line,
                "A line of the job `verify` names `zizmor` and is not in a step that `REQUIRED` holds: `zizmor --offline --config .github/zizmor.yml .`.".to_owned()
            ),
        ]
    );
    assert_eq!(
        renamed.first(),
        Some(&(
            step(SCAN),
            format!(
                "The job `verify` does not run the step `{SCAN}`, after the step `Lint the workflows`, as `REQUIRED` states it, so a failure of it may not fail the run."
            )
        ))
    );
    assert!(
        renamed
            .iter()
            .skip(1)
            .all(|(line, message)| *line == step(SCAN)
                && message.starts_with("A line of the job `verify` names ")),
        "{renamed:?}"
    );
    assert_eq!(
        copied,
        [(
            step("Clear what a stage wrote"),
            format!(
                "A line of the job `verify` names `.github/secrets-canary.sh` and is not in a step that `REQUIRED` holds: `{}`.",
                CANARY.trim()
            )
        )]
    );
}
