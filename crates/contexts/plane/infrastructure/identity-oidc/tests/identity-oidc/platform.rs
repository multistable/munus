// SPDX-License-Identifier: Apache-2.0
//! The tokens a platform mints for the plane, against a fixture issuer of its shape: a person's, an
//! operator's and a run's are each named under the issuer's prefix, a run's asserting its run; an
//! agent's that asserts no run, one of another organisation, and claims of the wrong type are
//! refused, each naming its check.

use identity::{Check, Unidentified};
use serde_json::json;

use crate::fixture::{Adapter, Fixture, in_run, principal};

/// Returns the refusal naming `check`.
const fn refused(check: Check) -> Result<identity::Identified, Unidentified> {
    Err(Unidentified::Refused(check))
}

/// The agent the run tokens below are minted for.
const AGENT: &str = "agent:acme/desk/researcher";

/// A person's token and an operator's name their subject under the prefix and assert nothing; a
/// run's names its agent and asserts its run, so two runs of one agent are one principal with two
/// runs.
///
/// Scenario: an adapter over the platform's issuer, set to the organisation `acme`, asked with its
/// tokens in `acme` for the person `user:u-1`, the operator `operator:7`, and the agent `agent:
/// acme/desk/researcher` in the run `run-42`, then in `run-43`.
///
/// Expected behavior:
/// - the person is `cs:user:u-1` and the operator `cs:operator:7`, nothing asserted for either;
/// - the agent is `cs:agent:acme/desk/researcher` each time, with `run` asserted as `run-42`, then
///   as `run-43`.
#[test]
fn a_person_an_operator_and_a_run_are_named_under_the_prefix_and_a_run_asserts_its_run() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);

    let named = [
        adapter.identify(&platform.token("user:u-1")),
        adapter.identify(&platform.token("operator:7")),
        adapter.identify(&platform.run_token(AGENT, "run-42")),
        adapter.identify(&platform.run_token(AGENT, "run-43")),
    ];

    assert_eq!(
        named,
        [
            Ok(principal("cs:user:u-1")),
            Ok(principal("cs:operator:7")),
            Ok(in_run("cs:agent:acme/desk/researcher", "run-42")),
            Ok(in_run("cs:agent:acme/desk/researcher", "run-43")),
        ]
    );
}

/// An agent's token must assert the run it acts in: one that asserts none is refused, whatever
/// else holds, and stating its principal does not mend it.
///
/// Scenario: the platform's issuer mints a token for the agent `agent:acme/desk/researcher` in
/// `acme` with no `run`; the adapter is asked with it alone, then stating the agent's principal.
///
/// Expected behavior:
/// - each is refused, `run`.
#[test]
fn an_agent_s_token_that_asserts_no_run_is_refused() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let token = platform.token(AGENT);

    let answers = [
        adapter.identify(&token),
        adapter.presented(
            &[&format!("Bearer {token}")],
            &["cs:agent:acme/desk/researcher"],
        ),
    ];

    assert_eq!(answers, [refused(Check::Run), refused(Check::Run)]);
}

/// A token is taken only in the organisation its issuer is set to: one naming another, or none,
/// is refused, a run's as a person's; an issuer set to none takes a token that names none.
///
/// Scenario: the platform's issuer, set to `acme`, mints a person's token naming `other`, an
/// operator's naming no `org`, and a run's naming `other`; an EKS cluster's issuer, set to no
/// organisation, mints a token naming none.
///
/// Expected behavior:
/// - each of the platform's three is refused, `org`;
/// - the cluster's is taken, as `eks:system:serviceaccount:runtime:registrar`.
#[test]
fn a_token_of_another_organisation_or_none_is_refused() {
    let (platform, cluster) = (Fixture::platform(), Fixture::cluster());
    let adapter = Adapter::over(&[&platform, &cluster]);
    let other = |claims: &mut serde_json::Value| claims["org"] = json!("other");

    let answers = [
        adapter.identify(&platform.changed("user:u-1", other)),
        adapter.identify(&platform.changed("operator:7", |claims| {
            claims.as_object_mut().unwrap().remove("org");
        })),
        adapter.identify(&platform.changed(AGENT, |claims| {
            other(claims);
            claims["run"] = json!("run-42");
        })),
        adapter.identify(&cluster.token("system:serviceaccount:runtime:registrar")),
    ];

    assert_eq!(
        answers,
        [
            refused(Check::Org),
            refused(Check::Org),
            refused(Check::Org),
            Ok(principal("eks:system:serviceaccount:runtime:registrar")),
        ]
    );
}

/// An `org`, a `principal_kind` or a `run` that is no text, or an empty one, is a malformed
/// claim, refused before the organisation is read.
///
/// Scenario: the platform's issuer mints, for the agent `agent:acme/desk/researcher`, tokens whose
/// `run` is empty, whose `run` is the number 42, whose `org` is the number 7, and whose
/// `principal_kind` is a list.
///
/// Expected behavior:
/// - each is refused, `claims`.
#[test]
fn an_org_a_kind_or_a_run_that_is_no_text_is_refused_as_claims() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let changes: [(&str, serde_json::Value); 4] = [
        ("run", json!("")),
        ("run", json!(42)),
        ("org", json!(7)),
        ("principal_kind", json!(["agent"])),
    ];

    let answers = changes.map(|(claim, value)| {
        adapter.identify(&platform.changed(AGENT, |claims| {
            claims["run"] = json!("run-42");
            claims[claim] = value;
        }))
    });

    assert_eq!(answers, [const { refused(Check::Claims) }; 4]);
}
