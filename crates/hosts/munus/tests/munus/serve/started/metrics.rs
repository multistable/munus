// SPDX-License-Identifier: Apache-2.0
//! The operator's metrics on the built program: the owner, with its credential, is answered the
//! page, whose gauges of the ledger are what the space's health read says at the same time, and
//! whose refusals are the store's counts by reason, with no space, seat, role, task or principal
//! on any line; without the token, and as any other principal, the page is refused.

use serde_json::Value;

use super::super::held::moved;
use super::super::running::{RULE, Running, act, dev, registration};
use super::answered;

/// Returns `running`'s answer to `GET path` with its token, as `who`, or with no `authorization`
/// where `who` is none: its status line, its `content-type` and its body.
fn read(running: &Running, path: &str, who: Option<&str>) -> (String, String, String) {
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let credential = who.map_or_else(String::new, |who| {
        format!("authorization: Bearer {token}\r\nmunus-principal: {who}\r\n")
    });
    let head = format!(
        "GET {path} HTTP/1.1\r\nhost: 127.0.0.1:PORT\r\n{credential}connection: close\r\n\r\n"
    );
    let answer = answered(running, &head, b"");
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let typed = (head.lines())
        .find_map(|line| line.strip_prefix("content-type: "))
        .unwrap_or_default();
    (
        head.lines().next().unwrap_or_default().to_owned(),
        typed.to_owned(),
        body.to_owned(),
    )
}

/// Returns the sample of `page` whose series and labels are `named`, as a number.
fn sample(page: &str, named: &str) -> Option<u64> {
    (page.lines())
        .find_map(|line| line.strip_prefix(&format!("{named} ")))
        .and_then(|value| value.parse().ok())
}

/// Returns the number the health read `shown` writes at `pointer`, a natural written as text.
fn natural(shown: &Value, pointer: &str) -> u64 {
    shown
        .pointer(pointer)
        .and_then(Value::as_str)
        .and_then(|text| text.parse().ok())
        .unwrap_or_else(|| panic!("{pointer} of {shown}"))
}

/// The owner is answered the page, its gauges of the ledger what the health read says at the same
/// time and its refusals the store's counts by reason; no line names the space, a seat, a role, a
/// task or a principal.
///
/// Scenario: the built program in memory with `--clock held`, where the owner declared
/// `agent` and ana registered. Ana sends a task to `agent/bo`, which nobody holds; then twice to a
/// role nobody declared, and once again under her first act's id with other words. The clock moves
/// 400 on; the owner reads `/metrics`, then the space's health (§8.3, §12).
///
/// Expected behavior:
/// - the page is answered 200, in the text form collectors read;
/// - its waiting age is the health's time less the task's opening, 400, and its time to deadline
///   the task's deadline less its opening; nothing is overdue for the courier and no door is
///   unreached, as the health read says; no line was dropped;
/// - the refusals are `id_conflict` 1 and `undeclared` 2;
/// - no sample names `dev`, `agent`, `ana`, `bo`, `nobody` or the task's id, and the one label is
///   `reason`.
#[test]
fn the_owner_is_answered_the_health_read_s_facts_and_the_refusals_by_reason() {
    let running = Running::start(&["--port", "0", "--clock", "held"]);
    let start = moved(&running, 0).1.unwrap();
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    let ana = running.client("ana");
    ana.act(&dev(), &registration("ana")).unwrap();
    let send = |id: &str, to: &str, says: &str| {
        let line = format!(
            r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["{to}"],"content":"{says}"}}"#
        );
        drop(ana.act(&dev(), &act(&line)));
    };
    send("a1", "agent/bo", "status");
    send("a2", "nobody/x", "status");
    send("a3", "nobody/y", "status");
    send("a1", "agent/bo", "other");
    moved(&running, start + 400);

    let (status, typed, page) = read(&running, "/metrics", Some("owner"));
    let (_, _, shown) = read(&running, "/v1/spaces/dev/health", Some("owner"));

    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(
        (status.as_str(), typed.as_str()),
        (
            "HTTP/1.1 200 OK",
            "text/plain; version=0.0.4; charset=utf-8"
        ),
        "{page}"
    );
    let (at, opened) = (
        natural(&shown, "/at"),
        natural(&shown, "/waiting/opened_at"),
    );
    let deadline = natural(&shown, "/waiting/deadline");
    assert_eq!(
        [
            "munus_waiting_oldest_seconds",
            "munus_waiting_oldest_deadline_seconds",
            "munus_courier_overdue_oldest_seconds",
            "munus_doors_unreached",
            "munus_log_dropped_total",
        ]
        .map(|named| sample(&page, named)),
        [400, deadline - opened, 0, 0, 0].map(Some),
        "{page}"
    );
    assert_eq!(
        (at - opened, &shown["courier"]["oldest_due"]),
        (400, &Value::Null)
    );
    assert_eq!(
        [
            r#"munus_refusals_total{reason="id_conflict"}"#,
            r#"munus_refusals_total{reason="undeclared"}"#,
        ]
        .map(|named| sample(&page, named)),
        [Some(1), Some(2)],
        "{page}"
    );
    let task = shown["waiting"]["id"].as_str().unwrap();
    let samples: Vec<&str> = page.lines().filter(|line| !line.starts_with('#')).collect();
    for word in ["dev", "agent", "ana", "bo", "nobody", task] {
        let named: Vec<&&str> = samples.iter().filter(|line| line.contains(word)).collect();
        assert_eq!(named, Vec::<&&str>::new(), "{word}");
    }
    let labels: Vec<&str> = (samples.iter())
        .filter_map(|line| line.split_once('{').map(|(_, rest)| rest))
        .filter_map(|rest| rest.split_once('=').map(|(label, _)| label))
        .collect();
    assert_eq!(labels, ["reason", "reason"], "{page}");
}

/// Without the token, the page is refused as every call is; as a principal that is not the
/// space's owner, it is refused `not_holder`; neither carries a series.
///
/// Scenario: the built program in memory, where the owner declared `agent` and ana registered;
/// `/metrics` is read with no `authorization`, then as ana (§8.3, §12).
///
/// Expected behavior:
/// - the first is answered 401, the problem `unauthenticated`;
/// - the second 409, the problem `not_holder`;
/// - each as a problem, holding no `munus_`.
#[test]
fn without_the_token_or_as_another_principal_the_page_is_refused() {
    let running = Running::start(&["--port", "0"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running
        .client("ana")
        .act(&dev(), &registration("ana"))
        .unwrap();

    let refused = [None, Some("ana")].map(|who| read(&running, "/metrics", who));

    let said = refused.map(|(status, typed, body)| {
        let problem: Value = serde_json::from_str(&body).unwrap();
        (
            status,
            typed,
            problem["reason"].clone(),
            body.contains("munus_"),
        )
    });
    assert_eq!(
        said,
        [
            ("HTTP/1.1 401 Unauthorized", "unauthenticated"),
            ("HTTP/1.1 409 Conflict", "not_holder"),
        ]
        .map(|(status, reason)| (
            status.to_owned(),
            "application/problem+json".to_owned(),
            Value::from(reason),
            false
        ))
    );
}
