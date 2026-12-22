// SPDX-License-Identifier: Apache-2.0
//! The shape of the workflows, judged on each file's parsed document: the
//! repository's own workflow and actions pass, and each way of weakening the
//! gate, planted in a copy of the workflow, is a finding, in each of YAML's
//! spellings that a reading of lines would miss.

use xtask::ci::shape::{across, findings};

/// The repository's workflow and action, as committed.
pub(super) const CI: &str = include_str!("../../../../.github/workflows/ci.yml");
const RELEASE_TOOL: &str = include_str!("../../../../.github/actions/release-tool/action.yml");

pub(super) const PATH: &str = ".github/workflows/ci.yml";

/// The messages of the findings of the workflow with `old` replaced by
/// `new`, once.
pub(super) fn planted(old: &str, new: &str) -> Vec<String> {
    assert_eq!(CI.matches(old).count(), 1, "{old}");
    findings(PATH, &CI.replacen(old, new, 1))
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

/// Whether one of `found` holds `words`.
pub(super) fn holds(found: &[String], words: &str) -> bool {
    found.iter().any(|message| message.contains(words))
}

/// The step of the job `verify` that runs `verify`, by its first lines.
const VERIFY_STEP: &str =
    "      - name: Verify every stage, the change against its base\n        id: verify\n";

/// The repository's workflow and action hold their shape.
///
/// Scenario: `.github/workflows/ci.yml` and the action
/// `.github/actions/release-tool/action.yml`, as committed.
///
/// Expected behavior:
/// - the workflow gives no finding;
/// - the action gives no finding;
/// - the workflow alone holds one job `ci-ok`, and gives no finding across the
///   workflows.
#[test]
fn the_repository_s_workflow_and_action_hold_their_shape() {
    assert_eq!(findings(PATH, CI), Vec::new());
    assert_eq!(
        findings(".github/actions/release-tool/action.yml", RELEASE_TOOL),
        Vec::new()
    );
    assert_eq!(across(&[(PATH.to_owned(), CI.to_owned())]), Vec::new());
}

/// A `ci-ok` that does not run `if: always()`, or does not need every job, is
/// found.
///
/// Scenario: the repository's workflow with the `if: always()` of `ci-ok` taken
/// out; in another copy, `verify` taken out of its `needs`; and in a third,
/// `kept` taken out of them.
///
/// Expected behavior:
/// - the first gives one finding, that `ci-ok` does not run `if: always()`;
/// - the second gives one finding, that `ci-ok` does not need `verify`;
/// - the third gives one finding, that `ci-ok` does not need `kept`.
#[test]
fn ci_ok_that_does_not_run_always_or_does_not_need_every_job_is_found() {
    let skipped = planted(
        "    needs: [plan, verify, advisories, rules, walk, kept, a2a-kit]\n    if: ${{ always() }}\n",
        "    needs: [plan, verify, advisories, rules, walk, kept, a2a-kit]\n",
    );
    let unneeded = planted(
        "    needs: [plan, verify, advisories, rules, walk, kept, a2a-kit]\n",
        "    needs: [plan, advisories, rules, walk, kept, a2a-kit]\n",
    );
    let unkept = planted(
        "    needs: [plan, verify, advisories, rules, walk, kept, a2a-kit]\n",
        "    needs: [plan, verify, advisories, rules, walk, a2a-kit]\n",
    );

    assert_eq!(skipped.len(), 1);
    assert!(
        holds(&skipped, "The job `ci-ok` does not run `if: always()`"),
        "{skipped:?}"
    );
    assert_eq!(unneeded.len(), 1);
    assert!(
        holds(&unneeded, "The job `ci-ok` does not need `verify`"),
        "{unneeded:?}"
    );
    assert_eq!(unkept.len(), 1);
    assert!(
        holds(&unkept, "The job `ci-ok` does not need `kept`"),
        "{unkept:?}"
    );
}

/// A step of `ci-ok` on another condition is found.
///
/// Scenario: the repository's workflow, with the step that judges the run given
/// `if: ${{ false }}`.
///
/// Expected behavior:
/// - it gives one finding, that a step of `ci-ok` runs only on that condition.
#[test]
fn a_step_of_ci_ok_on_another_condition_is_found() {
    let judged = planted(
        "      - name: Judge the run\n",
        "      - name: Judge the run\n        if: ${{ false }}\n",
    );

    assert_eq!(judged.len(), 1);
    assert!(
        holds(&judged, "A step of `ci-ok` runs only `if: ${{ false }}`"),
        "{judged:?}"
    );
}

/// A job without a timeout, or without permissions, is found.
///
/// Scenario: the repository's workflow with the `timeout-minutes` of the job
/// `rules` taken out; and in another copy, its `permissions`.
///
/// Expected behavior:
/// - the first gives one finding, that the job `rules` states no
///   `timeout-minutes`;
/// - the second gives one finding, that it states no `permissions`.
#[test]
fn a_job_without_a_timeout_or_permissions_is_found() {
    let timeout = planted(
        "    # One request to the API.\n    timeout-minutes: 5\n",
        "    # One request to the API.\n",
    );
    let permissions = planted(
        "    timeout-minutes: 5\n    permissions:\n      contents: read\n",
        "    timeout-minutes: 5\n",
    );

    assert_eq!(timeout.len(), 1);
    assert!(
        holds(&timeout, "The job `rules` states no `timeout-minutes`"),
        "{timeout:?}"
    );
    assert_eq!(permissions.len(), 1);
    assert!(
        holds(&permissions, "The job `rules` states no `permissions`"),
        "{permissions:?}"
    );
}

/// An action not pinned by its commit, and a checkout that keeps its
/// credentials, are found.
///
/// Scenario: the repository's workflow with its first setup of Node used at
/// the tag `v7`; and in another copy, a checkout's `persist-credentials: false` taken
/// out.
///
/// Expected behavior:
/// - the first gives one finding, that `actions/setup-node@v7` is not pinned by
///   a full commit hash;
/// - the second gives one finding, that the checkout keeps its credentials on
///   disk.
#[test]
fn an_unpinned_action_and_a_checkout_that_keeps_its_credentials_are_found() {
    let unpinned = planted(
        "        id: node\n        uses: actions/setup-node@949feb2413d6458794dcd2491c4babbbce0c15c1 # v7.1.0",
        "        id: node\n        uses: actions/setup-node@v7",
    );
    let credentials = planted(
        "          sparse-checkout: .github/workflows\n          persist-credentials: false\n",
        "          sparse-checkout: .github/workflows\n",
    );

    assert_eq!(unpinned.len(), 1);
    assert!(
        holds(
            &unpinned,
            "`actions/setup-node@v7` is not pinned by a full commit hash"
        ),
        "{unpinned:?}"
    );
    assert_eq!(credentials.len(), 1);
    assert!(
        holds(&credentials, "The checkout keeps its credentials on disk"),
        "{credentials:?}"
    );
}

/// A step written in flow style is judged as any other.
///
/// Scenario: the repository's workflow with a step in flow style that uses a
/// checkout at a tag and lets its failure through.
///
/// Expected behavior:
/// - it gives three findings;
/// - one says the checkout is not pinned by a full commit hash;
/// - one says the checkout keeps its credentials on disk;
/// - one says `continue-on-error` lets a failed step or job read as passed.
#[test]
fn a_flow_style_step_is_judged_as_any_other() {
    let flowed = planted(
        "      - name: Check the advisories\n",
        "      - {uses: actions/checkout@v7, continue-on-error: true}\n      - name: Check the advisories\n",
    );

    assert_eq!(flowed.len(), 3, "{flowed:?}");
    assert!(holds(
        &flowed,
        "`actions/checkout@v7` is not pinned by a full commit hash"
    ));
    assert!(holds(&flowed, "The checkout keeps its credentials on disk"));
    assert!(holds(
        &flowed,
        "`continue-on-error` lets a failed step or job read as passed"
    ));
}

/// A stranger's trigger, and a filter of the events, are found, with `on`
/// quoted or not.
///
/// Scenario: four copies of the repository's workflow: one that runs on
/// `pull_request_target`; the same with the key `on` in quotes; one whose push
/// is filtered by `paths`; and one whose pull request states other `types`.
///
/// Expected behavior:
/// - each copy gives one finding;
/// - the two of `pull_request_target` name it;
/// - the filter says that `push` is filtered by `paths`;
/// - the other types say that `pull_request` does not state its four types.
#[test]
fn a_stranger_s_trigger_and_a_filter_of_the_events_are_found_quoted_or_not() {
    let target = planted(
        "on:\n  # `edited` too: a pull request whose base changes is judged again, against\n  # its new base.\n  pull_request:\n    types: [opened, synchronize, reopened, edited]\n",
        "on:\n  pull_request_target:\n",
    );
    let quoted = planted(
        "on:\n  # `edited` too: a pull request whose base changes is judged again, against\n  # its new base.\n  pull_request:\n    types: [opened, synchronize, reopened, edited]\n",
        "\"on\":\n  pull_request_target:\n",
    );
    let paths = planted(
        "  push:\n    branches: [main]\n",
        "  push:\n    branches: [main]\n    paths: [\"crates/**\"]\n",
    );
    let types = planted(
        "    types: [opened, synchronize, reopened, edited]\n",
        "    types: [labeled]\n",
    );

    assert!(
        target.len() == 1 && holds(&target, "`pull_request_target`"),
        "{target:?}"
    );
    assert!(
        quoted.len() == 1 && holds(&quoted, "`pull_request_target`"),
        "{quoted:?}"
    );
    assert!(
        paths.len() == 1 && holds(&paths, "`push` is filtered by `paths`"),
        "{paths:?}"
    );
    assert!(
        types.len() == 1
            && holds(
                &types,
                "`pull_request` does not state `types: [opened, synchronize, reopened, edited]`"
            ),
        "{types:?}"
    );
}

/// A failure let through is found, with its key quoted or not.
///
/// Scenario: the repository's workflow with a step given
/// `continue-on-error: true`; and in another copy, the step that runs `verify`
/// given the same key in quotes.
///
/// Expected behavior:
/// - each copy gives one finding, that names `continue-on-error`.
#[test]
fn a_failure_let_through_is_found_quoted_or_not() {
    let plain = planted(
        "      - name: Check the advisories\n",
        "      - name: Check the advisories\n        continue-on-error: true\n",
    );
    let quoted = planted(
        VERIFY_STEP,
        &format!("{VERIFY_STEP}        \"continue-on-error\": true\n"),
    );

    assert!(
        plain.len() == 1 && holds(&plain, "`continue-on-error`"),
        "{plain:?}"
    );
    assert!(
        quoted.len() == 1 && holds(&quoted, "`continue-on-error`"),
        "{quoted:?}"
    );
}

/// An expression in a script, no top permissions, and any other shell are
/// each found.
///
/// Scenario: a copy of the workflow with an expression written into a
/// script of a step that no rule holds whole, with its top `permissions`
/// opened, with its default shell loosened, and with a step given a shell
/// of its own.
///
/// Expected behavior:
/// - the expression is one finding;
/// - the opened permissions are one finding;
/// - the loosened default shell is two findings, for the step and for the
///   default;
/// - the step's own shell is one finding.
#[test]
fn an_expression_in_a_script_no_top_permissions_and_any_other_shell_are_found() {
    let injected = planted(
        "          rm -rf target/xtask target/nextest target/package target/doc",
        "          rm -rf \"${{ github.workspace }}/target/xtask\"",
    );
    let open = planted("permissions: {}\n", "permissions: read-all\n");
    let lax = planted(
        "    shell: bash --noprofile --norc -euo pipefail {0}\n",
        "    shell: bash\n",
    );
    let step = planted(
        VERIFY_STEP,
        &format!("{VERIFY_STEP}        shell: bash {{0}}\n"),
    );

    assert!(
        injected.len() == 1 && holds(&injected, "An expression is written inside a `run` script"),
        "{injected:?}"
    );
    assert!(
        open.len() == 1 && holds(&open, "`permissions: {}`"),
        "{open:?}"
    );
    assert!(
        lax.len() == 2
            && holds(&lax, "A script runs under `bash`, not")
            && holds(&lax, "do not run under"),
        "{lax:?}"
    );
    assert!(
        step.len() == 1 && holds(&step, "A script runs under `bash {0}`, not"),
        "{step:?}"
    );
}

/// A job of the workflow of `ci-ok` that states a name, and a second job
/// `ci-ok`, are found.
///
/// Scenario: the repository's workflow with a job `fake` added, named `ci-ok`;
/// and the workflow as committed beside another workflow that holds a job
/// `ci-ok` of its own.
///
/// Expected behavior:
/// - the first gives a finding that the job `fake` states a `name`;
/// - the two workflows together give one finding;
/// - it is
///   ``2 job(s) across the workflows have the id `ci-ok`, and the required check must be reported by exactly one.``.
#[test]
fn a_job_that_states_a_name_and_a_second_ci_ok_are_found() {
    let fake = "  fake:\n    name: ci-ok\n    runs-on: ubuntu-24.04\n    timeout-minutes: 1\n    permissions: {}\n    steps:\n      - run: echo green\n";
    let named = findings(PATH, &format!("{CI}{fake}"));
    let other = "name: other\non:\n  pull_request:\n    types: [opened, synchronize, reopened, edited]\npermissions: {}\ndefaults:\n  run:\n    shell: bash --noprofile --norc -euo pipefail {0}\njobs:\n  ci-ok:\n    if: ${{ always() }}\n    runs-on: ubuntu-24.04\n    timeout-minutes: 1\n    permissions: {}\n    steps:\n      - run: echo green\n";
    let twice = across(&[
        (PATH.to_owned(), CI.to_owned()),
        (".github/workflows/other.yml".to_owned(), other.to_owned()),
    ]);

    assert!(
        named.iter().any(|finding| finding
            .message
            .starts_with("The job `fake` states a `name`")),
        "{named:?}"
    );
    assert_eq!(twice.len(), 1);
    assert_eq!(
        twice[0].message,
        "2 job(s) across the workflows have the id `ci-ok`, and the required check must be reported by exactly one."
    );
}

/// A file that is not one YAML document, or holds a key twice, is found.
///
/// Scenario: the repository's workflow with its top `permissions` given twice.
///
/// Expected behavior:
/// - it gives one finding, that the file is not one YAML document that
///   `ci shape` can read.
#[test]
fn a_file_that_is_not_one_yaml_document_or_holds_a_key_twice_is_found() {
    let twice = planted("permissions: {}\n", "permissions: {}\npermissions: {}\n");

    assert_eq!(twice.len(), 1);
    assert!(
        holds(&twice, "is not one YAML document that `ci shape` can read"),
        "{twice:?}"
    );
}

/// An action whose script runs under another shell, or under none, is found.
///
/// Scenario: the repository's action with its script's shell loosened to
/// `bash`; and in another copy, with no shell.
///
/// Expected behavior:
/// - the first gives one finding, that a script runs under `bash` and not the
///   one shell;
/// - the second gives one finding, that a script of the action does not run
///   under the one shell.
#[test]
fn an_action_whose_script_runs_under_another_shell_or_none_is_found() {
    let lax = RELEASE_TOOL.replacen(
        "      shell: bash --noprofile --norc -euo pipefail {0}\n",
        "      shell: bash\n",
        1,
    );
    let bare = RELEASE_TOOL.replacen(
        "      shell: bash --noprofile --norc -euo pipefail {0}\n",
        "",
        1,
    );

    let lax = findings(".github/actions/release-tool/action.yml", &lax);
    let bare = findings(".github/actions/release-tool/action.yml", &bare);

    assert_eq!(lax.len(), 1);
    assert!(lax[0].message.contains("A script runs under `bash`, not"));
    assert_eq!(bare.len(), 1);
    assert!(
        bare[0]
            .message
            .contains("A script of the action does not run under")
    );
}

/// A pull request that does not start a run on each kind of activity is found.
///
/// Scenario: the repository's workflow with the `types` of its pull request
/// taken out; and in another copy, without `edited`.
///
/// Expected behavior:
/// - each copy gives one finding, that `pull_request` does not state its four
///   types.
#[test]
fn a_pull_request_that_does_not_run_on_each_kind_of_activity_is_found() {
    let defaults = planted("    types: [opened, synchronize, reopened, edited]\n", "");
    let unedited = planted(
        "    types: [opened, synchronize, reopened, edited]\n",
        "    types: [opened, synchronize, reopened]\n",
    );

    for found in [&defaults, &unedited] {
        assert!(
            found.len() == 1
                && holds(
                    found,
                    "`pull_request` does not state `types: [opened, synchronize, reopened, edited]`"
                ),
            "{found:?}"
        );
    }
}

/// The steps of the job `rules` that fetch the tool, by their first lines,
/// which the job `ci-ok` writes after a checkout.
const RULES_FETCH: &str = "    steps:\n      - name: Fetch the tool that plan built, by its id\n        uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2\n        with:\n          artifact-ids: ${{ needs.plan.outputs.artifact }}\n";

/// A tool fetched by name, run unchecked or run with a token is found.
///
/// Scenario: in the job `rules`, the fetch of the tool is planted by name;
/// in another copy, the step that checks the tool's hash is cut out; in a
/// third, a token is planted in the step that runs the rules.
///
/// Expected behavior:
/// - the fetch by name is one finding;
/// - the cut check is two findings: the tool run before a check, and the
///   held step that checks it gone;
/// - the token is two findings: the held step's `env:` changed, and the
///   tool run with a token.
#[test]
fn a_tool_fetched_by_name_run_unchecked_or_run_with_a_token_is_found() {
    let by_name = planted(
        RULES_FETCH,
        &RULES_FETCH.replace(
            "artifact-ids: ${{ needs.plan.outputs.artifact }}",
            "name: xtask",
        ),
    );
    let check = "      - name: Check the tool against the hash that plan took\n";
    let next = "      # The token reads the API here";
    let cut = CI.split_once(check).and_then(|(head, rest)| {
        rest.split_once(next)
            .map(|(_, tail)| format!("{head}{next}{tail}"))
    });
    let unchecked: Vec<String> = findings(PATH, cut.as_deref().unwrap_or_default())
        .into_iter()
        .map(|finding| finding.message)
        .collect();
    let tokened = planted(
        "      - name: Hold the rules of main to what the repository expects\n        run:",
        "      - name: Hold the rules of main to what the repository expects\n        env:\n          GH_TOKEN: ${{ github.token }}\n        run:",
    );

    assert!(
        by_name.len() == 1
            && holds(
                &by_name,
                "The job `rules` fetches the run's artefacts by name"
            ),
        "{by_name:?}"
    );
    assert!(
        unchecked.len() == 2
            && holds(
                &unchecked,
                "The job `rules` runs what it fetched before a step checks it"
            )
            && holds(
                &unchecked,
                "The job `rules` does not run the step `Check the tool against the hash that plan took` as `REQUIRED` states it"
            ),
        "{unchecked:?}"
    );
    assert!(
        tokened.len() == 2
            && holds(
                &tokened,
                "A step of `rules` runs what it fetched with a token"
            )
            && holds(
                &tokened,
                "The step `Hold the rules of main to what the repository expects` of the job `rules` gives its script another `env:`"
            ),
        "{tokened:?}"
    );
}

/// The line and the message of each finding of the workflow with `old`
/// replaced by `new`, once.
fn planted_at(old: &str, new: &str) -> Vec<(u32, String)> {
    assert_eq!(CI.matches(old).count(), 1, "{old}");
    findings(PATH, &CI.replacen(old, new, 1))
        .into_iter()
        .map(|finding| (finding.line, finding.message))
        .collect()
}

/// The line, from 1, of the last line of the workflow that is `line`.
fn last_line_of(line: &str) -> u32 {
    CI.lines()
        .enumerate()
        .filter(|(_, each)| *each == line)
        .last()
        .and_then(|(at, _)| u32::try_from(at + 1).ok())
        .unwrap_or(0)
}

/// The fetch of `ci-ok`, the second job that fetches the tool, by the lines
/// before it that only `ci-ok` holds.
const CI_OK_FETCH: &str = "          sparse-checkout: .github/workflows\n          persist-credentials: false\n\n      - name: Fetch the tool that plan built, by its id\n        uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2\n        with:\n          artifact-ids: ${{ needs.plan.outputs.artifact }}\n";

/// A finding about a step that fetches the tool is at that step's line.
///
/// Scenario: in the job `ci-ok`, the second job that fetches the tool `plan`
/// built, the fetch is planted by name, and a token is planted in the
/// `env:` of the step that runs the verdict.
///
/// Expected behavior:
/// - the fetch by name is one finding, at the fetch's own step;
/// - the token is two findings at the verdict's step: the held step's
///   `env:` changed, and the tool run with a token.
#[test]
fn a_finding_about_a_step_that_fetches_the_tool_is_at_that_step_s_line() {
    let by_name = planted_at(
        CI_OK_FETCH,
        &CI_OK_FETCH.replace(
            "artifact-ids: ${{ needs.plan.outputs.artifact }}",
            "name: xtask",
        ),
    );
    let tokened = planted_at(
        "          DUE: ${{ needs.plan.outputs.due }}\n        run: |\n          status=0\n",
        "          DUE: ${{ needs.plan.outputs.due }}\n          GH_TOKEN: ${{ github.token }}\n        run: |\n          status=0\n",
    );

    assert_eq!(
        by_name,
        [(
            last_line_of("      - name: Fetch the tool that plan built, by its id"),
            "The job `ci-ok` fetches the run's artefacts by name, which code that the run executed could have written.".to_owned()
        )]
    );
    assert_eq!(
        tokened,
        [
            (
                last_line_of("      - name: Judge the run"),
                "The step `Judge the run` of the job `ci-ok` gives its script another `env:` than the one `REQUIRED` states, so its commands read other values.".to_owned()
            ),
            (
                last_line_of("      - name: Judge the run"),
                "A step of `ci-ok` runs what it fetched with a token in its environment.".to_owned()
            ),
        ]
    );
}
