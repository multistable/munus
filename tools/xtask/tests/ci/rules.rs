// SPDX-License-Identifier: Apache-2.0
//! The rules of `main`, as GitHub's API answers for them, held to what the
//! repository expects: the rules in full pass, and each one taken out, or the
//! required check reported by any app, is a finding.

use xtask::ci::rules::judge;
use xtask::finding::Exit;

/// The API's answer for a `main` that holds every rule expected.
const HELD: &str = r#"[
  {"type": "deletion", "ruleset_source_type": "Repository", "ruleset_source": "multistable/munus", "ruleset_id": 1},
  {"type": "non_fast_forward", "ruleset_id": 1},
  {"type": "required_linear_history", "ruleset_id": 1},
  {"type": "pull_request", "parameters": {"required_approving_review_count": 0, "require_code_owner_review": true, "dismiss_stale_reviews_on_push": true, "require_last_push_approval": false, "required_review_thread_resolution": true, "allowed_merge_methods": ["squash"]}, "ruleset_id": 1},
  {"type": "required_status_checks", "parameters": {"strict_required_status_checks_policy": true, "do_not_enforce_on_create": false, "required_status_checks": [{"context": "ci-ok", "integration_id": 15368}]}, "ruleset_id": 1}
]"#;

fn heads(text: &str) -> (Exit, Vec<String>) {
    let outcome = judge(text);
    let messages = outcome
        .findings
        .iter()
        .map(|finding| finding.message.clone())
        .collect();
    (outcome.exit(), messages)
}

/// Rules of `main` that hold everything the repository expects pass.
///
/// Scenario: GitHub's answer for the rules of `main`: no deletion, no
/// force-push, a linear history, a pull request with the code owners' review
/// and merges by squash, and the check `ci-ok` required from GitHub Actions'
/// app on a branch up to date.
///
/// Expected behavior:
/// - the judgement is clean, with no finding.
#[test]
fn rules_that_hold_everything_expected_pass() {
    assert_eq!(heads(HELD), (Exit::Clean, Vec::new()));
}

/// A required check that any app may report, or no rule at all, is found.
///
/// Scenario: the same answer with the app of the required check taken out; and
/// an answer that holds no rule.
///
/// Expected behavior:
/// - the first gives the one finding
///   `` `main` does not require the check `ci-ok` from GitHub Actions' app (15368). ``;
/// - the empty answer gives six findings.
#[test]
fn a_required_check_any_app_may_report_or_none_at_all_is_found() {
    let any_app = HELD.replace(r#", "integration_id": 15368"#, "");
    let none = "[]";

    assert_eq!(
        heads(&any_app).1,
        ["`main` does not require the check `ci-ok` from GitHub Actions' app (15368)."]
    );
    assert_eq!(heads(none).1.len(), 6);
}

/// A branch that may merge behind `main`, no code owners' review, or a history
/// that may be rewritten is found.
///
/// Scenario: the same answer, three times with one rule weakened: a branch need
/// not be up to date, the code owners' review is not required, and the rule
/// against force-pushes is taken out.
///
/// Expected behavior:
/// - the first gives the one finding
///   `` `main` does not require a branch to be up to date before it merges. ``;
/// - the second gives the one finding
///   `` `main` does not require the code owners' review. ``;
/// - the third gives the one finding `` `main` may be force-pushed. ``.
#[test]
fn a_branch_behind_main_no_code_owners_or_a_rewritable_history_is_found() {
    let behind = HELD.replace(
        r#""strict_required_status_checks_policy": true"#,
        r#""strict_required_status_checks_policy": false"#,
    );
    let unowned = HELD.replace(
        r#""require_code_owner_review": true"#,
        r#""require_code_owner_review": false"#,
    );
    let forced = HELD.replace(r#"{"type": "non_fast_forward", "ruleset_id": 1},"#, "");

    assert_eq!(
        heads(&behind).1,
        ["`main` does not require a branch to be up to date before it merges."]
    );
    assert_eq!(
        heads(&unowned).1,
        ["`main` does not require the code owners' review."]
    );
    assert_eq!(heads(&forced).1, ["`main` may be force-pushed."]);
}

/// A finding of the rules prints whole, under their id, at the workflow.
///
/// Scenario: the answer for a `main` that holds every rule but the one
/// against force-pushes.
///
/// Expected behavior:
/// - the judgement prints the one line ``[rules] .github/workflows/ci.yml:1:
///   `main` may be force-pushed. — fix: Give the ruleset for `main` the rule
///   this check names; the ruleset is the owner's to change.``.
#[test]
fn a_finding_of_the_rules_prints_under_their_id() {
    let forced = HELD.replace(r#"{"type": "non_fast_forward", "ruleset_id": 1},"#, "");

    let printed: Vec<String> = judge(&forced)
        .findings
        .iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(
        printed,
        [
            "[rules] .github/workflows/ci.yml:1: `main` may be force-pushed. — fix: Give the ruleset for `main` the rule this check names; the ruleset is the owner's to change."
        ]
    );
}

/// An answer that is not the list of rules is a tool failure.
///
/// Scenario: GitHub's answer of an object that says `Not Found`, and an answer
/// that is not JSON.
///
/// Expected behavior:
/// - each exits as a failed tool.
#[test]
fn an_answer_that_is_not_the_list_of_rules_is_a_failed_tool() {
    assert_eq!(heads(r#"{"message": "Not Found"}"#).0, Exit::ToolFailed);
    assert_eq!(heads("not json").0, Exit::ToolFailed);
}
