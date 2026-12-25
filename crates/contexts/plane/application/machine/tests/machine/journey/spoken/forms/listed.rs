// SPDX-License-Identifier: Apache-2.0
//! A send's list: only a `send` reads an array first in `declared` as the seats of a selection, in
//! their order; a send to one seat reads as it did before a list could be stated, and every other
//! act reads an array first as a pair, as it always did (§4.7).

use kernel::acts::{Releasing, Stated};
use kernel::saying::parent::Said as Turned;
use kernel::saying::send::Addressed;
use kernel::shape::ledger::Id;
use munus_machine::{Case, Failed, Refuses, Worded};

use super::{Came, expected, read};
use crate::journey::spoken::send;
use crate::space::{agent, answer};

/// bo's send of `hi` to `to`, as the kernel states it for the act `line`, with the deadline
/// `deadline` and the turn `turn`.
pub(super) fn sent(
    to: Addressed,
    line: &str,
    deadline: Option<u64>,
    turn: Option<Turned>,
) -> Stated {
    let mut stated = send(agent("ana"), line, deadline);
    if let Stated::Send(send) = &mut stated {
        send.to = to;
        send.turn = turn;
    }
    stated
}

/// What bo's act `line` is read as, beside the kernel's act `stated` made as bo's seat under the
/// line's id and digest.
pub(super) fn by_bo(line: &str, stated: Stated) -> (Came, Came) {
    (
        read("bo", line),
        Ok(expected("bo", Some(agent("bo")), line, stated)),
    )
}

/// A send to one seat reads exactly as it did before a list could be stated in its place.
///
/// Scenario: bo's sends of `hi`, each made as `{"seat":"agent/bo"}`: to `agent/ana` alone; to
/// `agent/ana` with the deadline `90` and under `turn: none` (§4.7).
///
/// Expected behavior:
/// - each is read as the kernel's send to the one seat `agent/ana`, the second with its deadline
///   and its turn, under the line's id and digest.
#[test]
fn a_send_to_one_seat_reads_exactly_as_it_did_before_a_list_could_be_stated() {
    let alone = r#"{"id":"l1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana"],"content":"hi"}"#;
    let paired = r#"{"id":"l2","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana",["deadline","90"],["turn","none"]],"content":"hi"}"#;
    let ana = || Addressed::Seat(agent("ana"));

    let (read, expected): (Vec<_>, Vec<_>) = [
        by_bo(alone, sent(ana(), alone, None, None)),
        by_bo(paired, sent(ana(), paired, Some(90), Some(Turned::None))),
    ]
    .into_iter()
    .unzip();

    assert_eq!(read, expected);
}

/// A send's list of two seats is read as a selection of the two, in their order, and never as a
/// pair, whatever its texts.
///
/// Scenario: bo's sends of `hi`, each made as `{"seat":"agent/bo"}`: to the list `agent/cy`,
/// `agent/ana`; to the same list under `turn: none`; and to the list `deadline`, `90`, which as a
/// pair would be a deadline (§4.7).
///
/// Expected behavior:
/// - the first is read as the kernel's send to the selection of `agent/cy` then `agent/ana`;
/// - the second as the same, under `turn: none`;
/// - the third stops as a refusal worded `malformed`, in the case of a form, `deadline` being no seat
///   written `<role>/<key>`: it is read as a list of seats, not as a deadline.
#[test]
fn a_list_of_two_seats_is_read_as_a_selection_and_never_as_a_pair() {
    let listed = r#"{"id":"l3","act":"send","as":{"seat":"agent/bo"},"declared":[["agent/cy","agent/ana"]],"content":"hi"}"#;
    let turned = r#"{"id":"l4","act":"send","as":{"seat":"agent/bo"},"declared":[["agent/cy","agent/ana"],["turn","none"]],"content":"hi"}"#;
    let paired = r#"{"id":"l5","act":"send","as":{"seat":"agent/bo"},"declared":[["deadline","90"]],"content":"hi"}"#;
    let both = || Addressed::Selection(vec![agent("cy"), agent("ana")]);

    let (read, expected): (Vec<_>, Vec<_>) = [
        by_bo(listed, sent(both(), listed, None, None)),
        by_bo(turned, sent(both(), turned, None, Some(Turned::None))),
    ]
    .into_iter()
    .unzip();
    let deadline = self::read("bo", paired);

    assert_eq!(read, expected);
    assert_eq!(
        deadline,
        Err(Failed::Refuses(Refuses {
            case: Case::Form,
            words: "a seat in `declared` is written `<role>/<key>`, which `deadline` is not"
                .to_owned(),
            worded: Worded::Malformed
        }))
    );
}

/// An act other than a send whose first value is an array of two texts reads it as a pair, as it
/// did before a send could state a list.
///
/// Scenario: bo's acts, each made as `{"seat":"agent/bo"}`, each stating first an array of two
/// texts: an `answer` and a `release` of the task `t1`, each `["task","t1"]`; and an `answer` that
/// states `["agent/cy","agent/ana"]`, which a send would read as a list (§4.7).
///
/// Expected behavior:
/// - the answer and the release are read as the kernel's answer and release of `t1`;
/// - the last stops as not built, naming the one form of an `answer`, the pair `task` alone: its
///   array is read as a pair named `agent/cy`, which no answer states.
#[test]
fn an_act_other_than_a_send_reads_an_array_of_two_texts_first_as_a_pair() {
    let answered = r#"{"id":"l6","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","t1"]],"content":"yes"}"#;
    let released =
        r#"{"id":"l7","act":"release","as":{"seat":"agent/bo"},"declared":[["task","t1"]]}"#;
    let seats = r#"{"id":"l8","act":"answer","as":{"seat":"agent/bo"},"declared":[["agent/cy","agent/ana"]],"content":"yes"}"#;
    let task = Stated::Release(Releasing::Task(Id("t1".to_owned())));

    let (read, expected): (Vec<_>, Vec<_>) = [by_bo(answered, answer("t1")), by_bo(released, task)]
        .into_iter()
        .unzip();
    let listed = self::read("bo", seats);

    assert_eq!(read, expected);
    assert_eq!(
        listed,
        Err(Failed::NotBuilt(
            "the machine reads a `answer` that states the pair `task` alone, each value before the pairs and the pairs in the order of their names; it reads no other form".to_owned()
        ))
    );
}
