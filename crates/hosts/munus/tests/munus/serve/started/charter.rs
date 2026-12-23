// SPDX-License-Identifier: Apache-2.0
//! A start with a charter, the roles `MUNUS_CHARTER_ROLES` declares, through the built program:
//! each role made to stand before the server listens, told to the log after its ready line, and
//! found standing at a restart, which names the roles the charter leaves out; a `rule` of each
//! chartered role refused `chartered` while it serves, after the plane's own refusal, and a take
//! of a role no one declared refused `undeclared`; a store whose role no `rule` can make stand
//! refused `charter_refused`; a start refused at its port that made its charter stand first; and a
//! charter naming principals, which admits them alone.

use std::path::{Path, PathBuf};

use client::{Class, Failure};
use serde_json::{Value, json};
use wire::{Open, Reason, Receipt};

use super::super::missing;
use super::super::running::{RULE, Running, act, dev, registration};

/// The charter: `agent`, matched exactly, its seats its keys, and `runner`, matched by prefix with
/// no scope, each open to any principal.
const ROLES: &str = r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"},{"name":"runner","match":"prefix","lease":"none","scope":"none","eligible":"any"}]"#;

/// The charter of `agent` alone.
const AGENT: &str =
    r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"}]"#;

/// The owner's `rule` of `review`, a role no charter here names.
const REVIEW: &str = r#"{"id":"o2","act":"rule","as":"owner","declared":["review",["eligible","any"],["lease","none"],["match","prefix"],["scope","key"]]}"#;

/// Starts `munus serve` at `port`, its store in the data directory `data` where one is given and
/// in memory otherwise, its charter `roles`.
fn started(port: &str, data: Option<&Path>, roles: &str) -> Running {
    let mut words = vec!["--port", port];
    if let Some(data) = data {
        words.extend(["--data", data.to_str().unwrap()]);
    }
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    Running::start_with(&folder, &words, &[("MUNUS_CHARTER_ROLES", roles)])
}

/// Returns the lines `running` wrote after its ready line, each read as JSON, once it wrote
/// `count` of them, which it must.
fn told(running: &Running, count: usize) -> Vec<Value> {
    let text = running.out_when(|text| text.lines().count() > count);
    (text.lines().skip(1))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Returns the line of `charter.applied` that says `role` declared, under the id that carries the
/// charter's digest `digest` and the revision 0.
fn declared(role: &str, digest: &Value) -> Value {
    let digits = digest.as_str().unwrap().strip_prefix("sha256:").unwrap();
    json!({
        "event": "charter.applied", "level": "info",
        "role": role,
        "change": "declared",
        "id": format!("charter:{digits}:{role}:0"),
    })
}

/// Returns the line of `charter.extra` that names `role`.
fn extra(role: &str) -> Value {
    json!({ "event": "charter.extra", "level": "info", "role": role })
}

/// Returns the reason and the details of the refusal `answered` came to, panicking where it was
/// no refusal.
fn refused(answered: Result<Receipt, Failure>) -> (u16, Open<Reason>, Value) {
    match answered.map_err(|failure| failure.class().clone()) {
        Err(Class::Refused(problem)) => {
            let refusal = problem.refusal();
            let details = serde_json::to_value(refusal.details()).unwrap();
            (problem.status(), refusal.reason().clone(), details)
        }
        other => panic!("not a refusal: {other:?}"),
    }
}

/// A start makes each role of its charter stand before it listens, and tells the log after its
/// ready line; a restart finds them standing, writes nothing, and names the role the owner
/// declared beside them.
///
/// Scenario: a start on a data directory where nothing is, with the charter of `agent` and
/// `runner`; the owner declares `review` with its own `rule`; the server is stopped by `SIGTERM`
/// and started again on the directory with the same charter.
///
/// Expected behavior:
/// - the first ready line names the charter by its digest, `sha256:` and 64 digits;
/// - the first start's next lines are `charter.applied` of `agent`, then `runner`, each
///   `declared` under `charter:<the digest's digits>:<role>:0`;
/// - the owner's `rule` of `review` lands, and the first start stops, exiting 0;
/// - the restart's ready line names the same digest, and its one line after it is
///   `charter.extra` of `review`: no role was declared or amended.
#[test]
fn a_start_makes_its_charter_stand_before_it_listens_and_a_restart_finds_it_standing() {
    let data = missing("munus-charter-applied");
    let mut first = started("0", Some(&data), ROLES);
    let digest = first.ready().unwrap()["charter"].clone();
    let applied = told(&first, 2);
    let review = first.client("owner").act(&dev(), &act(REVIEW));
    let stopped = first.signalled("TERM");

    let second = started("0", Some(&data), ROLES);
    let again = second.ready().unwrap()["charter"].clone();
    let restarted = told(&second, 1);

    let digits = digest.as_str().unwrap().strip_prefix("sha256:").unwrap();
    assert_eq!(digits.len(), 64, "{digest}");
    assert_eq!(
        applied,
        [declared("agent", &digest), declared("runner", &digest)]
    );
    assert!(review.is_ok(), "{review:?}");
    assert_eq!(stopped.and_then(|status| status.code()), Some(0));
    assert_eq!(again, digest);
    assert_eq!(restarted, [extra("review")]);
}

/// While it serves, the server refuses each `rule` of a role its charter declares, `chartered`,
/// that the plane would admit, and the plane's own refusal comes first; a role the charter
/// declares admits a runtime's take, and a take of a role nobody declared is refused
/// `undeclared`, as a space that holds a role is.
///
/// Scenario: a start in memory with the charter of `agent` and `runner`; the owner makes its
/// `rule` of `agent`, then of `runner`; ana registers at `agent/ana`; ana makes a `rule` of
/// `agent` as `agent/ana`, with no power over it; ana takes `other/ana`, a seat of a role the
/// charter does not name.
///
/// Expected behavior:
/// - the owner's two `rule`s are refused 409 `chartered`, naming `agent`, then `runner`;
/// - ana's registration lands;
/// - ana's `rule` is refused 409 `no_power`, the plane's;
/// - ana's take of `other/ana` is refused 409 `undeclared`.
#[test]
fn a_rule_of_a_chartered_role_is_refused_and_an_undeclared_role_is_never_taken() {
    let running = started("0", None, ROLES);
    let runner =
        r#"{"id":"o3","act":"rule","as":"owner","declared":["runner",["eligible","any"]]}"#;
    let seated = r#"{"id":"a-rule","act":"rule","as":{"seat":"agent/ana"},"declared":["agent",["eligible","any"]]}"#;
    let other =
        r#"{"id":"r-other","act":"take","as":{"seat":"other/ana"},"declared":["other/ana"]}"#;

    let ruled = [RULE, runner].map(|rule| refused(running.client("owner").act(&dev(), &act(rule))));
    let registered = running.client("ana").act(&dev(), &registration("ana"));
    let powerless = refused(running.client("ana").act(&dev(), &act(seated)));
    let undeclared = refused(running.client("ana").act(&dev(), &act(other)));

    let chartered = |role: &str| (409, Open::Known(Reason::Chartered), json!({ "role": role }));
    assert_eq!(ruled, [chartered("agent"), chartered("runner")]);
    assert!(registered.is_ok(), "{registered:?}");
    assert_eq!(
        (powerless.0, powerless.1),
        (409, Open::Known(Reason::NoPower))
    );
    assert_eq!(
        (undeclared.0, undeclared.1),
        (409, Open::Known(Reason::Undeclared))
    );
}

/// A start whose store holds a role that no `rule` can make stand as its charter says is refused
/// `charter_refused`, naming the role, and listens nowhere.
///
/// Scenario: a start on a data directory with no charter, where ana's registration at
/// `agent/ana`, the space's first take, declares `agent` with its seats its keys; the server is
/// stopped by `SIGTERM`, and started again on the directory with a charter that says `agent` has
/// no scope.
///
/// Expected behavior:
/// - the registration lands;
/// - the second start prints one line, the refusal `charter_refused`, its details naming `agent`
///   and a cause that names `scope = "key"`, and exits 1;
/// - its standard error is the one note that it did not start, naming `charter.roles`.
#[test]
fn a_start_whose_role_no_rule_can_make_stand_is_refused_charter_refused() {
    let data = missing("munus-charter-refused");
    let unscoped = AGENT.replace(r#""key""#, r#""none""#);
    let mut first = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    let registered = first.client("ana").act(&dev(), &registration("ana"));
    first.signalled("TERM");

    let mut second = started("0", Some(&data), &unscoped);
    let status = second.ended();
    let printed = second.out_once(|_| false);

    assert!(registered.is_ok(), "{registered:?}");
    assert_eq!(printed.lines().count(), 1, "{printed}");
    let line: Value = serde_json::from_str(&printed).unwrap();
    let details = &line["error"]["details"];
    assert_eq!(
        (&line["error"]["reason"], &details["role"]),
        (&json!("charter_refused"), &json!("agent"))
    );
    assert!(
        details["cause"]
            .as_str()
            .unwrap()
            .contains(r#"`scope = "key"`"#),
        "{details}"
    );
    assert_eq!(status.and_then(|status| status.code()), Some(1));
    assert!(second.err().contains("`charter.roles`"), "{}", second.err());
}

/// A start refused at its port made its charter stand before it bound: the next start on the same
/// directory finds the role standing.
///
/// Scenario: a server in memory at a port the system chose; a start on a data directory where
/// nothing is, at that same port, with the charter of `agent` and `runner`; then a start on the
/// directory at a port the system chooses, with the charter of `agent` alone.
///
/// Expected behavior:
/// - the second start is refused `port_taken`;
/// - the third listens, and its one line after its ready line is `charter.extra` of `runner`:
///   `agent` and `runner` were declared before the second start's bind, and nothing is declared
///   again.
#[test]
fn a_start_refused_at_its_port_made_its_charter_stand_before_it_bound() {
    let data = missing("munus-charter-bound");
    let first = Running::start(&["--port", "0"]);
    let port = first.address().port().to_string();

    let mut second = started(&port, Some(&data), ROLES);
    second.ended();
    let printed = second.out_once(|_| false);
    let third = started("0", Some(&data), AGENT);
    let ready = third.ready();
    let lines = told(&third, 1);

    let line: Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(line["error"]["reason"], "port_taken", "{printed}");
    assert!(ready.is_some(), "{}", third.err());
    assert_eq!(lines, [extra("runner")]);
}

/// A charter naming principals admits them alone: a role it declares for one principal is taken
/// by that one, and refused to another `not_eligible`.
///
/// Scenario: a start in memory whose charter declares `agent`, matched exactly, its seats its
/// keys, eligible to `ana` alone; ana registers at `agent/ana`, then bo at `agent/bo`.
///
/// Expected behavior:
/// - ana's registration lands;
/// - bo's is refused 409 `not_eligible`.
#[test]
fn a_charter_naming_principals_admits_them_alone() {
    let running = started(
        "0",
        None,
        r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":["ana"]}]"#,
    );

    let ana = running.client("ana").act(&dev(), &registration("ana"));
    let bo = refused(running.client("bo").act(&dev(), &registration("bo")));

    assert!(ana.is_ok(), "{ana:?}");
    assert_eq!((bo.0, bo.1), (409, Open::Known(Reason::NotEligible)));
}
