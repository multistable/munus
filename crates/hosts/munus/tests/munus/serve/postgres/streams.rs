// SPDX-License-Identifier: Apache-2.0
//! A server on Postgres with its A2A edge: a stream and a subscription of one task tell each step
//! its server makes, alike, on the store's own spelling of the task's notes and its reads of each
//! message's entry. A step another server of the store makes reaches a stream, as a wait, at its
//! follower's interval, which no test of a few seconds waits for.

use serde_json::json;

use super::super::running::{RULE, Running, act, dev, registration};
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};
use crate::a2a::sends::at;
use crate::a2a::streams::{Listening, bo_s, made, message, rpc, statuses};
use crate::a2a::{BO, GUESTS};

/// A stream and a subscription of one task on a server on Postgres tell each step it makes, alike.
///
/// Scenario: an empty schema, migrated; a server of development on it; the owner declares `agent`
/// and `a2a`, and bo registers; ana sends bo a message as a stream over JSON-RPC, opening a task,
/// and subscribes to it over HTTP+JSON; bo takes it, reports on it, asks her a question, says
/// something plain, and answers it.
///
/// Expected behavior:
/// - each stream tells working, input required twice, the question then bo's plain word, and
///   completed, and ends;
/// - the two tell the same statuses.
#[test]
fn a_stream_on_postgres_tells_each_step_as_a_subscription_does() {
    let database = Database::tests();
    let schema = named("a2a_streams");
    emptied(&database, &schema);
    let (folder, data) = folders("a2a-streams");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let server = Running::start_in(&folder, &["--config", "munus.toml"]);
    for rule in [RULE, GUESTS] {
        server.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    server
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    let edge = at(&server);

    let opening = rpc(
        "SendStreamingMessage",
        &message("m-pg", "what is 10+1?", None),
    );
    let mut sent = Listening::open(&edge, "ana", (BO, &opening));
    let task = sent.first(1)[0]["task"]["id"].as_str().unwrap().to_owned();
    let path = format!("{BO}/tasks/{task}:subscribe");
    let mut subscribed = Listening::open(&edge, "ana", (&path, &json!({})));
    subscribed.first(1);
    let about = |id: &str, reply_by: Option<&str>| {
        let mut declared = vec![json!("a2a/ana"), json!(["about", ["task", task]])];
        declared.extend(reply_by.map(|by| json!(["reply_by", by])));
        json!({ "id": id, "act": "send", "as": { "seat": "agent/bo" }, "declared": declared,
            "content": "which one?" })
    };
    let steps = [
        bo_s("take-pg", "take", &task, &[], None),
        bo_s("report-pg", "report", &task, &[], None),
        about("ask-pg", Some("4102444800")),
        about("say-pg", None),
        bo_s("answer-pg", "answer", &task, &[], Some("eleven")),
    ];
    let made_each: Vec<bool> = steps.iter().map(|line| made(&server, "bo", line)).collect();
    let (sent, subscribed) = (statuses(&sent.all()), statuses(&subscribed.all()));

    assert_eq!(made_each, [true; 5]);
    let told: Vec<_> = (sent.iter())
        .map(|status| {
            (
                status["state"].clone(),
                status["message"]["messageId"].clone(),
            )
        })
        .collect();
    assert_eq!(
        told,
        [
            (json!("TASK_STATE_WORKING"), json!(null)),
            (json!("TASK_STATE_INPUT_REQUIRED"), json!("ask-pg")),
            (json!("TASK_STATE_INPUT_REQUIRED"), json!("say-pg")),
            (json!("TASK_STATE_COMPLETED"), json!(null)),
        ]
    );
    assert_eq!(subscribed, sent);
}
