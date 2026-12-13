// SPDX-License-Identifier: Apache-2.0
//! The plane's token as a platform mints it, against a fixture issuer of its shape: a person's, an
//! operator's and a run's are each named under the issuer's prefix, a run's asserting its run; a
//! kind that is missing, unknown or not its subject's, a run where the kind takes none or none
//! where it takes one, another organisation, and claims of the wrong type are refused, each naming
//! its check; and a workload's issuer, named with no organisation, asserts nothing.

use identity::{Check, Unidentified};
use serde_json::{Value, json};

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
/// Scenario: an adapter over a platform's issuer, set to the organisation `acme`, asked with its
/// tokens in `acme` for the person `user:u-1`, the operator `operator:7`, and the agent `agent:
/// acme/desk/researcher` in the run `run-42`, then in `run-43`.
///
/// Expected behavior:
/// - the person is `pf:user:u-1` and the operator `pf:operator:7`, nothing asserted for either;
/// - the agent is `pf:agent:acme/desk/researcher` each time, with `run` asserted as `run-42`, then
///   as `run-43`.
#[test]
fn a_person_an_operator_and_a_run_are_named_under_the_prefix_and_a_run_asserts_its_run() {
    let minting = Fixture::minting();
    let adapter = Adapter::over(&[&minting]);

    let named = [
        adapter.identify(&minting.token("user:u-1")),
        adapter.identify(&minting.token("operator:7")),
        adapter.identify(&minting.run_token(AGENT, "run-42")),
        adapter.identify(&minting.run_token(AGENT, "run-43")),
    ];

    assert_eq!(
        named,
        [
            Ok(principal("pf:user:u-1")),
            Ok(principal("pf:operator:7")),
            Ok(in_run("pf:agent:acme/desk/researcher", "run-42")),
            Ok(in_run("pf:agent:acme/desk/researcher", "run-43")),
        ]
    );
}

/// A platform's token is read for its kind once, and held to it: a kind that is missing, not
/// `user`, `operator` or `agent`, or not the one its `sub` is written under is a malformed claim,
/// so that no agent is taken for another kind and no run goes uncounted.
///
/// Scenario: the platform's issuer mints tokens for the agent `agent:acme/desk/researcher`, with
/// no run, whose `principal_kind` is missing, `user`, `Agent` and `robot`; one for `user:u-1`
/// whose kind is `agent`, asserting the run `run-42`; one for `u-1`, written under no kind, of the
/// kind `user`; one for `admin:1` of the kind `admin`; and one for `agent:`, of no id, of the kind
/// `agent`, asserting `run-42`.
///
/// Expected behavior:
/// - each is refused, `claims`.
#[test]
fn a_kind_that_is_missing_unknown_or_not_the_subject_s_is_refused_as_claims() {
    let minting = Fixture::minting();
    let adapter = Adapter::over(&[&minting]);
    let of = |sub: &str, kind: Option<&str>, run: Option<&str>| {
        minting.changed(sub, |claims| {
            match kind {
                Some(kind) => claims["principal_kind"] = json!(kind),
                None => drop(claims.as_object_mut().unwrap().remove("principal_kind")),
            }
            if let Some(run) = run {
                claims["run"] = json!(run);
            }
        })
    };
    let tokens = [
        of(AGENT, None, None),
        of(AGENT, Some("user"), None),
        of(AGENT, Some("Agent"), None),
        of(AGENT, Some("robot"), None),
        of("user:u-1", Some("agent"), Some("run-42")),
        of("u-1", Some("user"), None),
        of("admin:1", Some("admin"), None),
        of("agent:", Some("agent"), Some("run-42")),
    ];

    let answers = tokens.map(|token| adapter.identify(&token));

    assert_eq!(answers, [const { refused(Check::Claims) }; 8]);
}

/// An agent's token must assert the run it acts in, and only an agent's may: one that asserts
/// none is refused, whatever else holds, and so is a person's or an operator's that asserts one.
///
/// Scenario: the platform's issuer mints a token for the agent `agent:acme/desk/researcher` with
/// no `run`, asked alone and then stating the agent's principal; and tokens for `user:u-1` and
/// `operator:7`, each asserting the run `run-42`.
///
/// Expected behavior:
/// - each is refused, `run`.
#[test]
fn a_run_is_asserted_by_an_agent_s_token_and_by_no_other() {
    let minting = Fixture::minting();
    let adapter = Adapter::over(&[&minting]);
    let token = minting.token(AGENT);

    let answers = [
        adapter.identify(&token),
        adapter.presented(
            &[&format!("Bearer {token}")],
            &["pf:agent:acme/desk/researcher"],
        ),
        adapter.identify(&minting.run_token("user:u-1", "run-42")),
        adapter.identify(&minting.run_token("operator:7", "run-42")),
    ];

    assert_eq!(answers, [const { refused(Check::Run) }; 4]);
}

/// A token is taken only in the organisation its issuer is set to: one naming another, or none,
/// is refused, a run's as a person's; a workload's issuer, set to none, takes its tokens, and
/// they assert nothing, a run they name included.
///
/// Scenario: the platform's issuer, set to `acme`, mints a person's token naming `other`, an
/// operator's naming no `org`, and a run's naming `other`; an EKS cluster's issuer, set to no
/// organisation, mints a token naming none, and one naming the kind `agent` and the run `run-42`.
///
/// Expected behavior:
/// - each of the platform's three is refused, `org`;
/// - each of the cluster's is taken as `eks:system:serviceaccount:runtime:registrar`, nothing
///   asserted.
#[test]
fn a_token_of_another_organisation_or_none_is_refused_and_a_workload_s_asserts_nothing() {
    let (minting, cluster) = (Fixture::minting(), Fixture::cluster());
    let adapter = Adapter::over(&[&minting, &cluster]);
    let other = |claims: &mut Value| claims["org"] = json!("other");
    let registrar = "system:serviceaccount:runtime:registrar";

    let answers = [
        adapter.identify(&minting.changed("user:u-1", other)),
        adapter.identify(&minting.changed("operator:7", |claims| {
            claims.as_object_mut().unwrap().remove("org");
        })),
        adapter.identify(&minting.changed(AGENT, |claims| {
            other(claims);
            claims["run"] = json!("run-42");
        })),
        adapter.identify(&cluster.token(registrar)),
        adapter.identify(&cluster.changed(registrar, |claims| {
            claims["principal_kind"] = json!("agent");
            claims["run"] = json!("run-42");
        })),
    ];

    let workload = || Ok(principal("eks:system:serviceaccount:runtime:registrar"));
    assert_eq!(
        answers,
        [
            refused(Check::Org),
            refused(Check::Org),
            refused(Check::Org),
            workload(),
            workload(),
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
    let minting = Fixture::minting();
    let adapter = Adapter::over(&[&minting]);
    let changes: [(&str, Value); 4] = [
        ("run", json!("")),
        ("run", json!(42)),
        ("org", json!(7)),
        ("principal_kind", json!(["agent"])),
    ];

    let answers = changes.map(|(claim, value)| {
        adapter.identify(&minting.changed(AGENT, |claims| {
            claims["run"] = json!("run-42");
            claims[claim] = value;
        }))
    });

    assert_eq!(answers, [const { refused(Check::Claims) }; 4]);
}
