// SPDX-License-Identifier: Apache-2.0
//! What a call is made as: the session's own seat where its caller states nothing, what the
//! caller states where it does, and nothing, never the owner, where neither is given.

use wire::{Act, ActName, AgentSeat, Cursor, MadeAs, Receipt, Signal, Text};

use crate::given::{SIGNALLED, bo, client, space, written};
use crate::scripted::{Scripted, Step};

/// The act `a2`, an attend made as `made_as`.
fn attend(made_as: MadeAs) -> Act {
    Act::new(Text::new("a2").unwrap(), ActName::Attend, made_as)
}

/// An answer of 200 with the receipt of the act `a2` made as `made_as`.
fn recorded(made_as: MadeAs) -> Step {
    Step::Answer(200, written(&Receipt::new(&attend(made_as)).unwrap()))
}

/// An act whose caller states nothing is made as the session's own seat.
///
/// Scenario: a client seated at `agent/bo`, and a scripted server that answers with the act's
/// receipt; the act `a2` is made as what the client fills in where nothing is stated, and sent.
///
/// Expected behavior:
/// - what the client fills in is the seat `agent/bo`;
/// - the server heard the act made as `{"seat":"agent/bo"}`.
#[test]
fn an_act_whose_caller_states_nothing_is_made_as_the_session_s_own_seat() {
    let server = Scripted::start(vec![recorded(MadeAs::Seat(bo().seat))]);
    let client = client(server.address()).seated(bo());

    let made_as = client.made_as(None);
    let _sent = client.act(&space(), &attend(made_as.clone().unwrap()));

    assert_eq!(made_as, Some(MadeAs::Seat(bo().seat)));
    assert_eq!(
        server.heard().body,
        r#"{"id":"a2","act":"attend","as":{"seat":"agent/bo"},"declared":[]}"#
    );
}

/// An act whose caller states what it is made as is made so, whatever the session's seat.
///
/// Scenario: a client seated at `agent/bo`, and a scripted server that answers each act with its
/// receipt; the act `a2` is made as the owner, stated, then as the seat `agent/cy`, stated, and
/// each is sent.
///
/// Expected behavior:
/// - the server heard the first act made as `"owner"`;
/// - it heard the second made as `{"seat":"agent/cy"}`.
#[test]
fn an_act_whose_caller_states_what_it_is_made_as_is_made_so_whatever_the_session_s_seat() {
    let cy = MadeAs::Seat(Text::new("agent/cy").unwrap());
    let server = Scripted::start(vec![recorded(MadeAs::Owner), recorded(cy.clone())]);
    let client = client(server.address()).seated(bo());

    let _owner = client.act(
        &space(),
        &attend(client.made_as(Some(MadeAs::Owner)).unwrap()),
    );
    let _cy = client.act(&space(), &attend(client.made_as(Some(cy)).unwrap()));

    assert_eq!(
        server.heard().body,
        r#"{"id":"a2","act":"attend","as":"owner","declared":[]}"#
    );
    assert_eq!(
        server.heard().body,
        r#"{"id":"a2","act":"attend","as":{"seat":"agent/cy"},"declared":[]}"#
    );
}

/// A client seated nowhere fills in nothing, and never the owner.
///
/// Scenario: a client seated nowhere; what an act and what a signal are made as, where the
/// caller states nothing, then where it states the owner and the seat `agent/cy`.
///
/// Expected behavior:
/// - with nothing stated, an act is made as nothing, and a signal as nothing;
/// - with the owner stated, an act is made as the owner;
/// - with `agent/cy` stated, a signal is made as `agent/cy`.
#[test]
fn a_client_seated_nowhere_fills_in_nothing_and_never_the_owner() {
    let nobody = crate::scripted::nobody();
    let client = client(nobody.address());
    let cy = AgentSeat::new(Text::new("agent/cy").unwrap());

    let filled = (client.made_as(None), client.signalled_as(None));
    let stated = (
        client.made_as(Some(MadeAs::Owner)),
        client.signalled_as(Some(cy.clone())),
    );

    assert_eq!(filled, (None, None));
    assert_eq!(stated, (Some(MadeAs::Owner), Some(cy)));
}

/// A signal whose caller states nothing is made as the session's own seat, and one that states a seat as that seat.
///
/// Scenario: a client seated at `agent/bo`, and a scripted server that answers 200 with a pull's
/// answer; a cursor on the task `t1` made as what the client fills in where nothing is stated,
/// then one made as `agent/cy`, stated, each sent.
///
/// Expected behavior:
/// - the server heard the first cursor made as `{"seat":"agent/bo"}`;
/// - it heard the second made as `{"seat":"agent/cy"}`.
#[test]
fn a_signal_whose_caller_states_nothing_is_made_as_the_session_s_own_seat() {
    let server = Scripted::start(vec![Step::Answer(200, SIGNALLED.to_owned())]);
    let client = client(server.address()).seated(bo());
    let cursor = |made_as| Signal::Cursor(Cursor::new(made_as, Text::new("t1").unwrap()));
    let cy = AgentSeat::new(Text::new("agent/cy").unwrap());

    let _filled = client.signal(&space(), &cursor(client.signalled_as(None).unwrap()));
    let _stated = client.signal(&space(), &cursor(client.signalled_as(Some(cy)).unwrap()));

    assert_eq!(
        server.heard().body,
        r#"{"cursor":{"as":{"seat":"agent/bo"},"task":"t1"}}"#
    );
    assert_eq!(
        server.heard().body,
        r#"{"cursor":{"as":{"seat":"agent/cy"},"task":"t1"}}"#
    );
}
