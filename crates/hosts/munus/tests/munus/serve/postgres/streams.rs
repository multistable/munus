// SPDX-License-Identifier: Apache-2.0
//! A server on Postgres with its A2A edge: a stream and a subscription of one task tell each step
//! its server makes, alike, on the store's own spelling of the task's notes and its reads of each
//! message's entry; and a step through one of two servers on the store reaches the streams on
//! both, the other's at its follower's next read of the ledger.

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

/// A step made through one of two servers on one store reaches the streams of both, nothing lost
/// or repeated: the other server's follower reads the shared ledger at its next read, which a step
/// of its own makes at once, where its interval would make it within ten seconds.
///
/// Scenario: an empty schema, migrated; two servers of development on it, started together; the
/// owner declares `agent` and `a2a` and bo registers, through the first; ana sends bo a message as
/// a stream over JSON-RPC to the first, and subscribes to its task over HTTP+JSON on the second;
/// bo takes the task and reports on it through the second, and then `d1` registers through the
/// first; bo answers it through the second, and then `d2` registers through the first.
///
/// Expected behavior:
/// - each stream tells working, then completed, once each, and ends;
/// - the two tell the same statuses.
#[test]
fn a_step_through_one_server_reaches_the_streams_on_both() {
    let database = Database::tests();
    let schema = named("a2a_streams_two");
    emptied(&database, &schema);
    let (folder, data) = folders("a2a-streams-two");
    let url = database.address(&database.user, "");
    settings(&folder, &data, (&url, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let servers = [(); 2].map(|()| Running::start_in(&folder, &["--config", "munus.toml"]));
    for rule in [RULE, GUESTS] {
        servers[0].client("owner").act(&dev(), &act(rule)).unwrap();
    }
    servers[0]
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    let edges = servers.each_ref().map(at);

    let opening = rpc(
        "SendStreamingMessage",
        &message("m-two", "what is 10+1?", None),
    );
    let mut sent = Listening::open(&edges[0], "ana", (BO, &opening));
    let task = sent.first(1)[0]["task"]["id"].as_str().unwrap().to_owned();
    let path = format!("{BO}/tasks/{task}:subscribe");
    let mut subscribed = Listening::open(&edges[1], "ana", (&path, &json!({})));
    subscribed.first(1);
    let mut made_each = Vec::new();
    for (steps, nudge) in [(&["take", "report"][..], "d1"), (&["answer"][..], "d2")] {
        for word in steps {
            let content = (*word == "answer").then_some("eleven");
            let line = bo_s(&format!("{word}-two"), word, &task, &[], content);
            made_each.push(made(&servers[1], "bo", &line));
        }
        let first_s = servers[0].client(nudge).act(&dev(), &registration(nudge));
        made_each.push(first_s.is_ok());
    }
    let (sent, subscribed) = (statuses(&sent.all()), statuses(&subscribed.all()));

    assert_eq!(made_each, [true; 5]);
    let states: Vec<_> = sent.iter().map(|status| status["state"].clone()).collect();
    assert_eq!(states, ["TASK_STATE_WORKING", "TASK_STATE_COMPLETED"]);
    assert_eq!(subscribed, sent);
}
