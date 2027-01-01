// SPDX-License-Identifier: Apache-2.0
//! An act kept in a session's file as a lost reply leaves it, for `munus again` to send.

use client::Retry;
use serde_json::{Map, Value, json};
use wire::{Act, ActName, Content, MadeAs, Text};

use super::Place;

/// Keeps in `bo`'s session's file an answer of `task` that was never sent, as a lost reply leaves
/// an act, and returns its id.
pub(super) fn kept_answer(place: &Place, port: &str, task: &str) -> String {
    let id = "00112233445566778899aabbccddeeff";
    let mut act = Act::new(
        Text::new(id).unwrap(),
        ActName::Answer,
        MadeAs::Seat(Text::new("agent/bo").unwrap()),
    );
    act.declared = vec![json!(["task", task])];
    act.content = Some(Content::new(json!("done, again")));
    let says = json!({ "args": { "task": task, "text": "done, again" }, "leaf": "answer" });
    keeps(place, port, "bo", &act, &says.to_string());
    id.to_owned()
}

/// Keeps in `bo`'s session's file a take of `task` that was never sent, made under its start, as a
/// lost answer leaves it, and returns its id.
pub(super) fn kept_take(place: &Place, port: &str, task: &str) -> String {
    let id = "445566778899aabbccddeeff00112233";
    let mut act = Act::new(
        Text::new(id).unwrap(),
        ActName::Take,
        MadeAs::Seat(Text::new("agent/bo").unwrap()),
    );
    act.declared = vec![json!(["task", task])];
    let sessions = cli::session::Sessions::of(&place.path().join("state"));
    act.under = sessions.read("bo").unwrap().unwrap().under(&act.made_as);
    assert!(act.under.is_some(), "a take under its start");
    let args = Map::from_iter([("task".to_owned(), Value::from(task))]);
    keeps(place, port, "bo", &act, &cli::session::says("take", &args));
    id.to_owned()
}

/// Keeps `act`, which says `says`, in the file of `who`'s session, as a lost reply leaves it.
fn keeps(place: &Place, port: &str, who: &str, act: &Act, says: &str) {
    let server = format!("http://127.0.0.1:{port}").parse().unwrap();
    let retry = Retry::of(
        &server,
        Some(&Text::new(who).unwrap()),
        &Text::new("dev").unwrap(),
        act,
    )
    .unwrap();
    let sessions = cli::session::Sessions::of(&place.path().join("state"));
    let mut session = sessions.read(who).unwrap().unwrap();
    session.unsure.push(cli::session::Kept {
        id: act.id.as_str().to_owned(),
        says: says.to_owned(),
        retry,
        start: None,
        again: false,
    });
    sessions.write(&session, &cli::SystemRandom).unwrap();
}

/// Keeps in `ana`'s session's file a send to `agent/bo` that was never sent, as a lost answer
/// leaves an act, and returns its id.
pub(super) fn kept(place: &Place, port: &str) -> String {
    let id = "0123456789abcdef0123456789abcdef";
    let mut act = Act::new(
        Text::new(id).unwrap(),
        ActName::Send,
        MadeAs::Seat(Text::new("agent/ana").unwrap()),
    );
    act.declared = vec![json!("agent/bo")];
    act.content = Some(Content::new(json!("kept")));
    let says = r#"{"args":{"text":"kept","to":"agent/bo"},"leaf":"send"}"#;
    keeps(place, port, "ana", &act, says);
    id.to_owned()
}
