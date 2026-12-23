// SPDX-License-Identifier: Apache-2.0
//! The operator's read of a space's health on the built program: the owner is answered it, with
//! the program's release and the lines its log has dropped; any other principal is refused.

use serde_json::Value;

use super::super::running::{RULE, Running, act, dev, registration};
use super::answered;

/// Returns `running`'s answer to a read of `dev`'s health, with its token, as `who`: its status
/// line and its body.
fn health(running: &Running, who: &str) -> (String, String) {
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let head = format!(
        "GET /v1/spaces/dev/health HTTP/1.1\r\nhost: 127.0.0.1:PORT\r\nauthorization: Bearer {token}\r\nmunus-principal: {who}\r\nconnection: close\r\n\r\n"
    );
    let answer = answered(running, &head, b"");
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    (
        head.lines().next().unwrap_or_default().to_owned(),
        body.to_owned(),
    )
}

/// The space's owner reads its health, with the program's release and no line dropped; ana, who
/// holds a seat of it, is refused `not_holder`.
///
/// Scenario: the built program in memory with `--clock held`, where the owner declared `agent` and
/// ana registered. The owner reads `dev`'s health; then ana does (§8.3, §12).
///
/// Expected behavior:
/// - the owner is answered 200, its `version` the program's release, its `dropped` `0`, nothing
///   waiting, no door, nothing set aside, and a sentence on what callers chose;
/// - ana is answered 409, the problem `not_holder`.
#[test]
fn the_owner_reads_the_space_s_health_and_another_principal_is_refused() {
    let running = Running::start(&["--port", "0", "--clock", "held"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running
        .client("ana")
        .act(&dev(), &registration("ana"))
        .unwrap();

    let (owner, shown) = health(&running, "owner");
    let (ana, refused) = health(&running, "ana");

    assert_eq!(owner, "HTTP/1.1 200 OK", "{shown}");
    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(
        (
            &shown["version"],
            &shown["dropped"],
            &shown["waiting"],
            &shown["doors"]["unreached"],
            &shown["set_aside"]["tasks"]
        ),
        (
            &Value::from(env!("CARGO_PKG_VERSION")),
            &Value::from("0"),
            &Value::Null,
            &Value::Array(Vec::new()),
            &Value::Array(Vec::new())
        )
    );
    assert!(shown["untrusted"].is_string(), "{shown}");
    assert_eq!(ana, "HTTP/1.1 409 Conflict", "{refused}");
    let refused: Value = serde_json::from_str(&refused).unwrap();
    assert_eq!(refused["reason"], "not_holder", "{refused}");
}
