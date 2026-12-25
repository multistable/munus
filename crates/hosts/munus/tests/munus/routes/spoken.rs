// SPDX-License-Identifier: Apache-2.0
//! Each route through the client answers as the machine does in process; nothing there reaches
//! the client as an answer; and a hidden thing, another registration's door among them, is
//! answered as a missing one, byte for byte.

use std::collections::BTreeMap;

use client::Class;
use machine::Speak;
use wire::{
    AgentSeat, Fact, FactKind, MadeAs, Open, Pull, Read, Reason, Seen, Signal, Signalled, Text,
    Thing,
};

use super::served::{World, act, dev};

/// Ana's send to `agent/bo`, which opens `task-1`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;
/// Bo's take of `task-1`.
const TAKE: &str =
    r#"{"id":"b2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;

/// What `future` gives, on a runtime of its own.
fn answered<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

/// The read of `thing` made as `agent/<who>`.
fn read(who: &str, thing: Thing) -> Read {
    Read::new(
        MadeAs::Seat(Text::new(&format!("agent/{who}")).unwrap()),
        thing,
    )
}

/// The text `text`.
fn text(text: &str) -> Text {
    Text::new(text).unwrap()
}

/// An act, a signal and a read through the client answer what the machine answers in process,
/// and nothing there reaches the client as an answer.
///
/// Scenario: a space served over HTTP, where the owner declared `agent` and ana and bo registered.
/// Through the client: ana sends bo `status?`; bo takes `task-1` and pulls it in the turn `u1`;
/// and bo reads `task-1`, his seat, and `task-9`, which names nothing. Then the machine is asked
/// each again in process: the send and the take as retries, the pull again in its turn, and each
/// read.
///
/// Expected behavior:
/// - the send's receipt names `task-1`, opened as a task;
/// - the pull shows `task-1`, with ana's message saying `status?`;
/// - each answer through the client is the machine's in process: a retry's receipt, the pull's
///   showing made again, and what each read sees;
/// - `task-9` reaches the client as nothing seen, `{"nothing":{}}`, not as a failure.
#[test]
fn each_route_through_the_client_answers_as_the_machine_does_in_process() {
    let world = World::new("routes-each", &["ana", "bo"]);
    let (ana, bo) = (world.client("ana"), world.client("bo"));
    let pull = Signal::Pull(Pull::new(
        AgentSeat::new(text("agent/bo")),
        text("u1"),
        vec![text("task-1")],
    ));
    let reads = [
        read("bo", Thing::Task(text("task-1"))),
        read("bo", Thing::Seat(text("agent/bo"))),
        read("bo", Thing::Task(text("task-9"))),
    ];

    let sent = ana.act(&dev(), &act(SEND)).unwrap();
    let taken = bo.act(&dev(), &act(TAKE)).unwrap();
    let pulled = bo.signal(&dev(), &pull).unwrap();
    let seen = reads.clone().map(|read| bo.read(&dev(), &read).unwrap());

    let machine = &*world.machine;
    let (ana_text, bo_text) = (text("ana"), text("bo"));
    let again = [
        answered(Speak::act(machine, &ana_text, &BTreeMap::new(), &act(SEND))),
        answered(Speak::act(machine, &bo_text, &BTreeMap::new(), &act(TAKE))),
    ];
    let heard_again = answered(Speak::heard(machine, &bo_text, &pull));
    let in_process = reads.map(|read| answered(Speak::viewed(machine, &bo_text, &read)).unwrap());

    assert_eq!(sent.opened, [Fact::new(FactKind::Task, text("task-1"))]);
    let Signalled::Pull(showing) = &pulled else {
        panic!("a pull answered {pulled:?}");
    };
    let shown = serde_json::to_value(&showing.shown).unwrap();
    assert_eq!(shown[0]["task"], "task-1");
    assert_eq!(shown[0]["message"]["author"], "agent/ana");
    assert_eq!(shown[0]["message"]["text"], "status?");
    assert_eq!(
        again,
        [
            Ok(machine::Acted::Receipt(sent)),
            Ok(machine::Acted::Receipt(taken))
        ]
    );
    assert_eq!(heard_again, Ok(machine::Heard::Kept(pulled)));
    assert_eq!(seen, in_process);
    assert_eq!(
        serde_json::to_string(&seen[2]).unwrap(),
        r#"{"nothing":{}}"#
    );
    assert!(matches!(seen[2], Seen::Nothing(_)));
}

/// A runtime with two turns open at its seat sends there over the API: naming one, or none, it is
/// answered a receipt, and saying nothing, the plane's refusal, never as an act not built.
///
/// Scenario: a space served over HTTP, where ana sent bo two messages, opening `task-1` and
/// `task-2`, and bo took both. Through the client: bo pulls `task-1` in the turn `u1` and `task-2`
/// in the turn `u2`, attending neither; then sends to `agent/ana` naming `u1`, naming `u2`, saying
/// `turn: none`, and saying nothing of his turn (§10).
///
/// Expected behavior:
/// - the first three are each answered a receipt, which opens a task: `task-3`, `task-4` and
///   `task-5`;
/// - the last is refused 409 `turn_unnamed`.
#[test]
fn a_send_among_two_open_turns_is_answered_by_what_it_says_of_its_turn() {
    let world = World::new("routes-two-turns", &["ana", "bo"]);
    let (ana, bo) = (world.client("ana"), world.client("bo"));
    for (n, turn) in [("1", "u1"), ("2", "u2")] {
        let sent = SEND.replace("a1", &format!("a{n}"));
        let sent = sent.replace("status?", &format!("status {n}?"));
        ana.act(&dev(), &act(&sent)).unwrap();
        let taken = TAKE.replace("b2", &format!("t{n}"));
        let taken = taken.replace("task-1", &format!("task-{n}"));
        bo.act(&dev(), &act(&taken)).unwrap();
        let pull = Pull::new(
            AgentSeat::new(text("agent/bo")),
            text(turn),
            vec![text(&format!("task-{n}"))],
        );
        bo.signal(&dev(), &Signal::Pull(pull)).unwrap();
    }
    let send = |id: &str, turn: &str| {
        let line = format!(
            r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/bo"}},"declared":["agent/ana"{turn}],"content":"{id}"}}"#
        );
        bo.act(&dev(), &act(&line))
    };

    let landed = [
        send("s1", r#",["turn","u1"]"#),
        send("s2", r#",["turn","u2"]"#),
        send("s3", r#",["turn","none"]"#),
    ]
    .map(|sent| sent.map(|receipt| receipt.opened).unwrap());
    let unnamed = send("s4", "").unwrap_err();

    assert_eq!(
        landed,
        ["task-3", "task-4", "task-5"].map(|task| vec![Fact::new(FactKind::Task, text(task))])
    );
    let Class::Refused(problem) = unnamed.class() else {
        panic!("a refusal was expected: {unnamed:?}");
    };
    assert_eq!(
        (problem.status(), problem.refusal().reason()),
        (409, &Open::Known(Reason::TurnUnnamed))
    );
}

/// A read of what its reader may not see is answered as one of what does not exist, byte for
/// byte: the same status, the same headers and the same body.
///
/// Scenario: a space served over HTTP where ana sent bo `status?`, opening `task-1`, and cy holds
/// `agent/cy`. Cy reads, as `agent/cy`, byte for byte: `task-1` beside `task-9`, which names
/// nothing; bo's seat beside `agent/zed`, which nobody holds; and bo's head beside `agent/zed`'s.
///
/// Expected behavior:
/// - in each pair, the two answers are the same bytes;
/// - each is answered 200, `{"nothing":{}}`.
#[test]
fn a_hidden_thing_is_answered_as_a_missing_one_byte_for_byte() {
    let world = World::new("routes-hidden", &["ana", "bo", "cy"]);
    world.client("ana").act(&dev(), &act(SEND)).unwrap();
    let as_cy = |of: &str| format!(r#"{{"as":{{"seat":"agent/cy"}},"of":{of}}}"#);
    let pairs = [
        (r#"{"task":"task-1"}"#, r#"{"task":"task-9"}"#),
        (r#"{"seat":"agent/bo"}"#, r#"{"seat":"agent/zed"}"#),
        (r#"{"head":"agent/bo"}"#, r#"{"head":"agent/zed"}"#),
    ];

    let answers = pairs.map(|(hidden, missing)| {
        let [hidden, missing] =
            [hidden, missing].map(|of| world.sent(&world.post("cy", "reads", &as_cy(of))));
        (hidden, missing)
    });

    for (hidden, missing) in &answers {
        assert_eq!(
            String::from_utf8_lossy(hidden),
            String::from_utf8_lossy(missing)
        );
        let answer = String::from_utf8_lossy(hidden);
        assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
        assert!(answer.ends_with("\r\n\r\n{\"nothing\":{}}"), "{answer}");
    }
}

/// A card given over the API is read over it by anyone the server lets in, and an address with none
/// is answered as nothing, the same bytes whoever may hold it.
///
/// Scenario: a space served over HTTP, where bo and cy registered and bo gives his card, with a
/// name and a skill. Zoe, who holds no seat, reads as `agent/zoe`: the card of `agent/bo`, through
/// the client; then, byte for byte, the card of `agent/cy`, who gave none, beside the one of
/// `agent/zed`, which nobody holds (§12).
///
/// Expected behavior:
/// - the card is answered as it stands, naming bo's registration, and is read whole, without it;
/// - the two others are answered 200, `{"nothing":{}}`, in the same bytes.
#[test]
fn a_card_is_read_over_the_api_by_anyone_it_lets_in() {
    let world = World::new("routes-cards", &["bo", "cy"]);
    let card = r#"{"card":{"registration":"hold-1","name":"Sums","skills":[{"id":"sums","summary":"Adds."}]}}"#;
    let card: Signal = serde_json::from_str(card).unwrap();

    let kept = world.client("bo").signal(&dev(), &card).unwrap();
    let seen = world
        .client("zoe")
        .read(&dev(), &read("zoe", Thing::Card(text("agent/bo"))))
        .unwrap();
    let none = ["agent/cy", "agent/zed"].map(|seat| {
        let read = format!(r#"{{"as":{{"seat":"agent/zoe"}},"of":{{"card":"{seat}"}}}}"#);
        String::from_utf8(world.sent(&world.post("zoe", "reads", &read))).unwrap()
    });

    assert_eq!(
        serde_json::to_string(&kept).unwrap(),
        r#"{"card":{"registration":"hold-1","name":"Sums","skills":[{"id":"sums","summary":"Adds."}]}}"#
    );
    assert_eq!(
        serde_json::to_string(&seen).unwrap(),
        r#"{"card":{"name":"Sums","skills":[{"id":"sums","summary":"Adds."}]}}"#
    );
    assert!(none[0].starts_with("HTTP/1.1 200 OK\r\n"), "{}", none[0]);
    assert!(none[0].ends_with("\r\n\r\n{\"nothing\":{}}"), "{}", none[0]);
    assert_eq!(none[0], none[1]);
}

/// Only a door's registrant reads it: another registration's read of it is answered as nothing,
/// byte for byte the same whether or not a door is there, and the same as the space's owner's.
///
/// Scenario: a space served over HTTP where ana and bo registered, ana at `hold-1`, and ana opens
/// a door on her registration. Ana reads it; then, byte for byte, bo reads, as `agent/bo`, the
/// door of `hold-1` beside that of `hold-404`, which names none; and the owner reads, as `owner`,
/// the door of `hold-1` (§8.3, §8.4).
///
/// Expected behavior:
/// - ana's read shows her door;
/// - bo's two reads and the owner's are the same bytes, answered 200, `{"nothing":{}}`.
#[test]
fn another_registration_s_read_of_a_door_is_answered_as_nothing_byte_for_byte() {
    let world = World::new("routes-doors", &["ana", "bo"]);
    let door = r#"{"door":{"registration":"hold-1","url":"http://door.example/bell"}}"#;
    let opened = String::from_utf8(world.sent(&world.post("ana", "signals", door))).unwrap();
    let read = |who: &str, made_as: &str, of: &str| {
        let body = format!(r#"{{"as":{made_as},"of":{{"door":"{of}"}}}}"#);
        String::from_utf8(world.sent(&world.post(who, "reads", &body))).unwrap()
    };

    let own = read("ana", r#"{"seat":"agent/ana"}"#, "hold-1");
    let theirs = read("bo", r#"{"seat":"agent/bo"}"#, "hold-1");
    let none = read("bo", r#"{"seat":"agent/bo"}"#, "hold-404");
    let owner = read("owner", r#""owner""#, "hold-1");

    assert!(opened.starts_with("HTTP/1.1 200 OK\r\n"), "{opened}");
    assert!(own.contains(r#"{"door":{"#), "{own}");
    assert!(theirs.starts_with("HTTP/1.1 200 OK\r\n"), "{theirs}");
    assert!(theirs.ends_with("\r\n\r\n{\"nothing\":{}}"), "{theirs}");
    assert_eq!(none, theirs);
    assert_eq!(owner, theirs);
}
