// SPDX-License-Identifier: Apache-2.0
//! A caller's seat, as a send needs it: taken where the caller attends none, once, under an id of
//! the request; never where it shows anything, the act made again as it is; and what a caller whose
//! role is not declared is told.

use std::sync::Arc;

use machine::Development;
use serde_json::{Value, json};
use wire::Refusal;

use crate::edge::{BO, Edge, TOKEN, development};
use crate::scripted::{receipt, refused};
use crate::sends::{GUEST, acts, asked, asking, error, sending};

/// A caller that attends no seat has its seat taken at its first act, once, and the act made again;
/// a seat that shows anything is never taken, the act made again as it is; and one request sent to
/// two edges takes under one id.
///
/// Scenario: a machine that refuses the send `m1` `not_holder` once, then lands it, and shows the
/// guest nothing of its seat; the guest sends `m1` to two edges over that one machine. Then a
/// machine that shows the guest its seat and refuses `m1` `not_holder` each time.
///
/// Expected behavior:
/// - each edge reads the seat, takes `a2a/guest` as that seat, and sends `m1` again: the acts are
///   the send, the take and the send, twice, and both takes are under one id, `take:` and 64
///   hexadecimal digits;
/// - the guest's sends are answered the task;
/// - over the second machine, the send is made twice, then refused 403's class, `NOT_HOLDER`, and
///   nothing is taken.
#[test]
fn a_caller_s_seat_is_taken_once_where_it_attends_none() {
    let not_holder = refused(Refusal::not_holder());
    let landed = receipt("m1", &[("message", "m1"), ("task", "task-1")]);
    let machine = Arc::new(
        asked(0)
            .acting(
                "m1",
                vec![
                    not_holder.clone(),
                    landed,
                    not_holder.clone(),
                    receipt("m1", &[("message", "m1"), ("task", "task-1")]),
                ],
            )
            .acting("take", vec![receipt("take", &[("hold", "hold-1")])]),
    );
    let identity =
        || Arc::new(Development::new(TOKEN).unstated("guest")) as Arc<dyn machine::Identity>;
    let edges = [0, 1].map(|_| Edge::over(Arc::clone(&machine), development(), identity()));
    let seated = asked(0)
        .showing(
            GUEST,
            &json!({ "seat": GUEST }).to_string(),
            r#"{"seat":{"unattended":"0","gated":"0","waiting":[],"held":[]}}"#,
        )
        .acting("m1", vec![not_holder]);
    let attended = Edge::start(seated, development());

    let answers = edges
        .each_ref()
        .map(|edge| edge.rpc(BO, "SendMessage", &asking(&json!({}))).send());
    let kept = error(&attended.rpc(BO, "SendMessage", &asking(&json!({}))).send());

    let words: Vec<Value> = acts(&edges[0])
        .iter()
        .map(|act| act["act"].clone())
        .collect();
    assert_eq!(
        words,
        ["send", "take", "send", "send", "take", "send"].map(|word| json!(word))
    );
    let takes: Vec<Value> = (acts(&edges[0]).into_iter())
        .filter(|act| act["act"] == "take")
        .collect();
    assert_eq!(takes[0], takes[1]);
    let id = takes[0]["id"].as_str().unwrap();
    let digits = id.strip_prefix("take:").unwrap();
    assert!(
        digits.len() == 64 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "{id}"
    );
    assert_eq!(
        (takes[0]["as"].clone(), takes[0]["declared"].clone()),
        (json!({ "seat": GUEST }), json!([GUEST]))
    );
    for answer in answers {
        assert_eq!(answer.json()["result"]["task"]["id"], "task-1");
    }
    assert_eq!(kept, (-32603, json!("NOT_HOLDER")));
    let made: Vec<Value> = acts(&attended)
        .iter()
        .map(|act| act["act"].clone())
        .collect();
    assert_eq!(made, [json!("send"), json!("send")]);
}

/// An act refused for want of a seat that another act of the same new caller took meanwhile is
/// made again, and lands: so of a new caller's first messages in flight together, none is refused
/// for the seat the first of them took.
///
/// Scenario: two edges over one machine, which refuses each send's first making `not_holder`,
/// then lands it, and shows the guest its seat, as once another of its messages took it; the guest
/// sends `m1` over JSON-RPC to one edge, and `m2` over HTTP+JSON to the other.
///
/// Expected behavior:
/// - each is answered the task;
/// - each send is made twice, and nothing is taken.
#[test]
fn an_act_refused_before_another_took_its_seat_is_made_again() {
    let landed = |id: &str| receipt(id, &[("message", id), ("task", "task-1")]);
    let machine = Arc::new(
        asked(0)
            .acting("m1", vec![refused(Refusal::not_holder()), landed("m1")])
            .acting("m2", vec![refused(Refusal::not_holder()), landed("m2")])
            .showing(
                GUEST,
                &json!({ "seat": GUEST }).to_string(),
                r#"{"seat":{"unattended":"0","gated":"0","waiting":[],"held":[]}}"#,
            ),
    );
    let identity =
        || Arc::new(Development::new(TOKEN).unstated("guest")) as Arc<dyn machine::Identity>;
    let edges = [0, 1].map(|_| Edge::over(Arc::clone(&machine), development(), identity()));
    let second = sending(
        &json!([{ "text": "and 3+3?" }]),
        &json!({ "messageId": "m2" }),
    );

    let rpc = edges[0].rpc(BO, "SendMessage", &asking(&json!({}))).send();
    let http = (edges[1].call("POST", &format!("{BO}/message:send")))
        .carrying(&second.to_string())
        .send();

    assert_eq!(
        rpc.json()["result"]["task"]["id"],
        "task-1",
        "{}",
        rpc.body()
    );
    assert_eq!(http.json()["task"]["id"], "task-1", "{}", http.body());
    let made: Vec<(Value, Value)> = (acts(&edges[0]).into_iter())
        .map(|act| (act["act"].clone(), act["id"].clone()))
        .collect();
    let sent = |id: &str| (json!("send"), json!(id));
    assert_eq!(made, [sent("m1"), sent("m1"), sent("m2"), sent("m2")]);
}

/// A caller whose seat's role is not declared, or does not admit it, is refused with what declares
/// it: in development, `charter.roles` or the line of `munus rule`; in production, `charter.roles`
/// alone; and its host is told.
///
/// Scenario: a machine that refuses the send `not_holder` and the take `undeclared`, and another
/// that refuses the take `not_eligible`, each in development; then the first in production's words.
///
/// Expected behavior:
/// - each is refused as one the caller may not do, `UNDECLARED`, `NOT_ELIGIBLE`, `UNDECLARED`;
/// - development's messages name `charter.roles` and `munus rule a2a --eligible any --scope key`,
///   then the options that name a server, which with no data directory takes no `--data`;
///   production's names `charter.roles` and no `munus rule`;
/// - the host is told who could not take which seat, and why.
#[test]
fn a_caller_whose_role_is_not_declared_is_told_what_declares_it() {
    let untaken = |why: Refusal| {
        asked(0)
            .acting("m1", vec![refused(Refusal::not_holder())])
            .acting("take", vec![refused(why)])
    };
    let mut production = development();
    production.declares = munus_api_a2a::Declares::Charter;
    let edges = [
        Edge::start(untaken(Refusal::undeclared(&[])), development()),
        Edge::start(untaken(Refusal::not_eligible()), development()),
        Edge::start(untaken(Refusal::undeclared(&[])), production),
    ];

    let answers = edges
        .each_ref()
        .map(|edge| edge.rpc(BO, "SendMessage", &asking(&json!({}))).send());

    let reasons = answers.each_ref().map(|answer| error(answer).1);
    assert_eq!(
        reasons,
        [
            json!("UNDECLARED"),
            json!("NOT_ELIGIBLE"),
            json!("UNDECLARED")
        ]
    );
    let messages = answers.each_ref().map(|answer| {
        answer.json()["error"]["message"]
            .as_str()
            .unwrap()
            .to_owned()
    });
    let rule = "`munus rule a2a --eligible any --scope key` (`--port`, `--data` or `--server`)";
    assert!(
        messages[0].contains("`charter.roles`") && messages[0].contains(rule),
        "{}",
        messages[0]
    );
    assert!(
        messages[1].contains("`eligible`") && messages[1].contains(rule),
        "{}",
        messages[1]
    );
    assert!(
        messages[2].contains("`charter.roles`") && !messages[2].contains("munus rule"),
        "{}",
        messages[2]
    );
    assert_eq!(edges[0].told(), ["untaken guest a2a/guest undeclared"]);
}
