// SPDX-License-Identifier: Apache-2.0
//! The role a caller of A2A's acts under, through the built program: in an open space a caller's
//! first message declares the role of its address, for its principal alone, as a session's start
//! does; and where the space is closed, or its principal has declared a role, the message is refused
//! 403, saying whether the role is not declared or does not admit it.

use std::path::PathBuf;

use super::sends::{at, posted, sending};
use crate::serve::running::{Running, act, dev};

/// The path a message to the agent bo is posted to, over HTTP+JSON.
const TO_BO: &str = "/a2a/dev/agent/bo/message:send";

/// What a caller of A2A's is answered.
#[derive(Debug, PartialEq, Eq)]
enum Answered {
    /// 200: munus took its message, whose task waits.
    Taken,
    /// 403: the role it acts under is not declared, and it may not declare it.
    NotDeclared,
    /// 403: the role it acts under is another principal's, and does not admit it.
    NotAdmitted,
}

/// A server that keeps nothing, its settings as `variables` give them.
fn started(variables: &[(&str, &str)]) -> Running {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    Running::start_with(&folder, &["--port", "0"], variables)
}

/// `who` starts at the role `role`, as a session does: a take of `<role>/<who>` in its own name.
fn start(running: &Running, who: &str, role: &str) {
    let line = format!(
        r#"{{"id":"start-{who}","act":"take","as":{{"seat":"{role}/{who}"}},"declared":["{role}/{who}"]}}"#
    );
    running.client(who).act(&dev(), &act(&line)).unwrap();
}

/// What `who`'s message to bo, under the id `id`, is answered.
fn called(running: &Running, who: &str, id: &str) -> Answered {
    let (status, answer) = posted(&at(running), who, (TO_BO, &sending(id, "hi")));
    let said = answer["error"]["message"].as_str().unwrap_or_default();
    if status == 200 && answer["task"]["status"]["state"] == "TASK_STATE_SUBMITTED" {
        Answered::Taken
    } else if status == 403 && said.contains("which this caller acts under, is not declared") {
        Answered::NotDeclared
    } else if status == 403 && said.contains("which this caller acts under, does not admit it") {
        Answered::NotAdmitted
    } else {
        panic!("{who}: {status} {answer}")
    }
}

/// The first caller of an open space is taken, and the role its message declared is its own:
/// another caller at the same role is refused.
///
/// Scenario: a server whose settings declare nothing, where bo starts at `agent`; guest, whom the
/// settings give no address, so that it acts as `a2a/guest`, sends bo a message; then cy, who acts
/// as `a2a/cy`, does.
///
/// Expected behavior:
/// - guest's message is taken, its task waiting;
/// - cy's is refused 403, as the role `a2a` does not admit it.
#[test]
fn the_first_caller_of_an_open_space_is_taken_and_its_role_admits_it_alone() {
    let running = started(&[]);
    start(&running, "bo", "agent");

    let answered = [("guest", "m1"), ("cy", "m2")].map(|(who, id)| called(&running, who, id));

    assert_eq!(answered, [Answered::Taken, Answered::NotAdmitted]);
}

/// Two callers that the settings give addresses of two roles are each taken, and a third at the
/// role of one of them is refused.
///
/// Scenario: a server whose settings give `ext1` the address `desk/one`, `ext2` `shop/two` and
/// `ext3` `shop/three`, and declare no role, where bo starts at `agent`; each sends bo a message, in
/// that order.
///
/// Expected behavior:
/// - the messages of `ext1` and `ext2` are taken, each task waiting;
/// - that of `ext3` is refused 403, as the role `shop`, which `ext2` declared, does not admit it.
#[test]
fn two_callers_at_two_roles_are_taken_and_a_third_at_another_s_role_is_refused() {
    let callers = r#"{"ext1":"desk/one","ext2":"shop/two","ext3":"shop/three"}"#;
    let running = started(&[("MUNUS_A2A_CALLERS", callers)]);
    start(&running, "bo", "agent");

    let answered =
        [("ext1", "m1"), ("ext2", "m2"), ("ext3", "m3")].map(|(who, id)| called(&running, who, id));

    assert_eq!(
        answered,
        [Answered::Taken, Answered::Taken, Answered::NotAdmitted]
    );
}

/// A principal that has declared a role declares no second by a message over A2A.
///
/// Scenario: a server whose settings declare nothing, where bo starts at `agent` and ana at
/// `planner`; ana, who acts over A2A as `a2a/ana`, sends bo a message.
///
/// Expected behavior:
/// - it is refused 403, as the role `a2a` is not declared.
#[test]
fn a_caller_that_has_declared_a_role_is_refused_at_a_new_one() {
    let running = started(&[]);
    start(&running, "bo", "agent");
    start(&running, "ana", "planner");

    assert_eq!(called(&running, "ana", "m1"), Answered::NotDeclared);
}

/// Where the settings declare a role, a caller's first message declares none.
///
/// Scenario: a server whose settings declare `agent` alone, open to any principal, where bo starts
/// at it; guest, who acts as `a2a/guest`, sends bo a message.
///
/// Expected behavior:
/// - it is refused 403, as the role `a2a` is not declared.
#[test]
fn the_first_caller_is_refused_where_the_settings_declare_a_role_and_not_its_own() {
    let roles =
        r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"}]"#;
    let running = started(&[("MUNUS_CHARTER_ROLES", roles)]);
    start(&running, "bo", "agent");

    assert_eq!(called(&running, "guest", "m1"), Answered::NotDeclared);
}
