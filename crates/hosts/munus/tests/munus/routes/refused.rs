// SPDX-License-Identifier: Apache-2.0
//! Each refusal reaches the client as its problem, of the status its line says, and as its class:
//! the plane's, an act not built, an act on a fact that does not exist as the reason it owes, a
//! seat not written `<role>/<key>` in a read, a wait or a signal, a space not served and a token
//! not the server's.

use client::{Class, Client};
use wire::{Open, Problem, Reason, Refusal, Text};

use super::served::{World, act, dev};

/// Ana's send to `agent/bo`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;

/// The problem a call refused with, which says its line's status.
fn problem<T: std::fmt::Debug>(called: Result<T, client::Failure>) -> Problem {
    let failure = called.unwrap_err();
    let Class::Refused(problem) = failure.class() else {
        panic!("a refusal was expected: {failure:?}");
    };
    assert!(failure.retry().is_none(), "{failure:?}");
    (**problem).clone()
}

/// Each refusal reaches the client as the server's problem, decided, with no retry handed back.
///
/// Scenario: a space served over HTTP where ana and bo registered and ana sent bo `status?` under
/// `a1`. Through the client, ana sends another act under `a1`; an act that names a capacity; and
/// her send to a space the server does not serve.
///
/// Expected behavior:
/// - the act under `a1` is refused 409 `id_conflict`, naming `task-1` as recorded;
/// - the act in a capacity is refused 501, the problem `not_built` whose `stop` is the machine's
///   words and nothing more;
/// - the send to another space is refused 404 `unknown_space`;
/// - none hands back a retry: each is decided.
#[test]
fn each_refusal_reaches_the_client_as_its_problem() {
    let world = World::new("routes-refused", &["ana", "bo"]);
    let ana = world.client("ana");
    ana.act(&dev(), &act(SEND)).unwrap();
    let other = SEND.replace("status?", "other?");
    let in_a_capacity = SEND.replace(r#""a1""#, r#""a3""#).replace(
        r#","declared""#,
        r#","capacity":{"seat":"agent/bo"},"declared""#,
    );

    let conflict = problem(ana.act(&dev(), &act(&other)));
    let capacity = problem(ana.act(&dev(), &act(&in_a_capacity)));
    let elsewhere = problem(ana.act(&Text::new("elsewhere").unwrap(), &act(SEND)));

    assert_eq!(
        (conflict.status(), conflict.refusal().reason()),
        (409, &Open::Known(Reason::IdConflict))
    );
    assert_eq!(conflict.refusal().details()["recorded"], "task-1");
    let stop = Text::new("the machine reads no act from the wire that names a capacity").unwrap();
    assert_eq!(
        capacity,
        Problem::new(Refusal::not_built(&stop), 501, None).unwrap()
    );
    assert_eq!(
        (elsewhere.status(), elsewhere.refusal().reason()),
        (404, &Open::Known(Reason::UnknownSpace))
    );
}

/// Each act on a task that does not exist, and each in a form its field does not take or made as
/// `owner` where a seat must make it, reaches the client as the reason the act owes, decided, the
/// same whether or not the id names a task, and the ledger writes none of them.
///
/// Scenario: a space served over HTTP where ana and bo registered. Through the client, on
/// `task-9`, which no task has: bo's take, answer, report, refuse and release, ana's cancel and
/// the owner's cancel as `owner`; bo's send to `ana`, no seat written `<role>/<key>`; and the
/// owner's take of `agent/bo`.
///
/// Expected behavior:
/// - the take is refused 409 `not_holder`; the answer, report, refuse and release 409
///   `not_custodian`; both cancels 409 `not_owed`: each the plane's refusal, no detail, no retry;
/// - the send is refused 400 `malformed`, whose `said` says where to correct the call;
/// - the owner's take is refused 409 `not_holder`;
/// - none of them landed: ana's send to bo then opens `task-1`, the first task.
#[test]
fn each_act_on_a_task_that_does_not_exist_reaches_the_client_as_its_reason() {
    let world = World::new("routes-worded", &["ana", "bo"]);
    let on = |id: &str, word: &str, seat: &str, content: &str| {
        act(&format!(
            r#"{{"id":"{id}","act":"{word}","as":{seat},"declared":[["task","task-9"]]{content}}}"#
        ))
    };
    let bo = r#"{"seat":"agent/bo"}"#;
    let cases = [
        ("bo", on("w1", "take", bo, ""), Refusal::not_holder()),
        (
            "bo",
            on("w2", "answer", bo, r#","content":"done""#),
            Refusal::not_custodian(),
        ),
        (
            "bo",
            on("w3", "report", bo, r#","content":"half""#),
            Refusal::not_custodian(),
        ),
        ("bo", on("w4", "refuse", bo, ""), Refusal::not_custodian()),
        ("bo", on("w5", "release", bo, ""), Refusal::not_custodian()),
        (
            "ana",
            on("w6", "cancel", r#"{"seat":"agent/ana"}"#, ""),
            Refusal::not_owed(),
        ),
        (
            "owner",
            on("w7", "cancel", r#""owner""#, ""),
            Refusal::not_owed(),
        ),
        (
            "owner",
            act(r#"{"id":"w8","act":"take","as":"owner","declared":["agent/bo"]}"#),
            Refusal::not_holder(),
        ),
    ];

    for (who, made, refusal) in cases {
        let refused = problem(world.client(who).act(&dev(), &made));
        assert_eq!(
            refused,
            Problem::new(refusal, 409, None).unwrap(),
            "{made:?}"
        );
        assert!(refused.refusal().details().is_empty(), "{made:?}");
    }
    let unwritten = act(
        r#"{"id":"w9","act":"send","as":{"seat":"agent/bo"},"declared":["ana"],"content":"hi"}"#,
    );
    let said =
        Text::new("a seat in `declared` is written `<role>/<key>`, which `ana` is not").unwrap();
    assert_eq!(
        problem(world.client("bo").act(&dev(), &unwritten)),
        Problem::new(Refusal::malformed(&said), 400, None).unwrap()
    );
    let landed = world.client("ana").act(&dev(), &act(SEND)).unwrap();
    assert_eq!(
        serde_json::to_value(&landed).unwrap()["opened"],
        serde_json::json!([{ "kind": "task", "fact": "task-1" }])
    );
}

/// A seat not written `<role>/<key>` in a read, a wait or a signal is answered 400 `malformed`,
/// its `said` naming the field the call gives it, as an act's is.
///
/// Scenario: a space served over HTTP where bo registered. Bo posts, byte for byte: a read of
/// `task-1` made as `{"seat":"bo"}`; a read of the seat `bo`; a read of the card of `bo`; a wait
/// on `task-1` made as `{"seat":"bo"}`; a pull at `desk`; and a cursor made as `{"seat":"bo"}`.
///
/// Expected behavior:
/// - each is answered 400, its body the problem `malformed` whose `said` names `as`, `of` or `at`
///   and the text given.
#[test]
fn a_seat_not_written_as_one_in_a_read_a_wait_or_a_signal_is_malformed() {
    let world = World::new("routes-unwritten", &["bo"]);
    let cases = [
        (
            "reads",
            r#"{"as":{"seat":"bo"},"of":{"task":"task-1"}}"#,
            "`as`",
            "bo",
        ),
        (
            "reads",
            r#"{"as":{"seat":"agent/bo"},"of":{"seat":"bo"}}"#,
            "`of`",
            "bo",
        ),
        (
            "reads",
            r#"{"as":{"seat":"agent/bo"},"of":{"card":"bo"}}"#,
            "`of`",
            "bo",
        ),
        (
            "waits",
            r#"{"as":{"seat":"bo"},"of":{"task":"task-1"}}"#,
            "`as`",
            "bo",
        ),
        (
            "signals",
            r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"work","tasks":[],"at":"desk"}}"#,
            "`at`",
            "desk",
        ),
        (
            "signals",
            r#"{"cursor":{"as":{"seat":"bo"},"task":"task-1"}}"#,
            "`as`",
            "bo",
        ),
    ];

    for (route, body, at, given) in cases {
        let answer = String::from_utf8(world.sent(&world.post("bo", route, body))).unwrap();
        let said = format!("a seat in {at} is written `<role>/<key>`, which `{given}` is not");
        let problem = Problem::new(Refusal::malformed(&Text::new(&said).unwrap()), 400, None);
        let expected = serde_json::to_string(&problem.unwrap()).unwrap();
        assert!(
            answer.starts_with("HTTP/1.1 400 Bad Request\r\n"),
            "{body}: {answer}"
        );
        assert!(
            answer.ends_with(&format!("\r\n\r\n{expected}")),
            "{body}: {answer}"
        );
    }
}

/// A client whose token is not the server's is not let in, whatever it calls.
///
/// Scenario: a space served over HTTP; a client of ana's with another token sends an act, and
/// reads.
///
/// Expected behavior:
/// - both fail unauthenticated.
#[test]
fn a_client_whose_token_is_not_the_server_s_is_not_let_in() {
    let world = World::new("routes-token", &["ana"]);
    let stranger = Client::new(
        world.address,
        "dev_ffffffffffffffffffffffffffffffff",
        &Text::new("ana").unwrap(),
    )
    .unwrap();
    let read: wire::Read =
        serde_json::from_str(r#"{"as":{"seat":"agent/ana"},"of":{"seat":"agent/ana"}}"#).unwrap();

    let acted = stranger.act(&dev(), &act(SEND)).map(|_| ());
    let seen = stranger.read(&dev(), &read).map(|_| ());

    assert_eq!(
        [acted.unwrap_err().class(), seen.unwrap_err().class()],
        [&Class::Unauthenticated, &Class::Unauthenticated]
    );
}
