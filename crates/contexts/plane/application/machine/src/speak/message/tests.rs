// SPDX-License-Identifier: Apache-2.0
//! What each grade of reader is given of a message in the wire's words.

use kernel::shape::ledger::{Digest, Name, Space};
use kernel::shape::machine::Grade;
use kernel::shape::parties::{Party, Selection};
use kernel::shape::seats::Seat;

use super::{Viewed, message_seen};
use crate::machine::Failed;
use crate::project::Told;
use crate::project::tests::message_at;

/// What is seen of a message read at `grade`, its bytes `content`, said in the conversation its
/// author names `trip`, as the line the wire writes.
fn seen(grade: Grade, content: Option<&[u8]>) -> Result<Option<String>, Failed> {
    let told = content.map(|content| Told {
        content: content.to_vec(),
        context: Some(Name("trip".to_owned())),
    });
    let seen = message_seen(&message_at(grade), told.as_ref(), Viewed::Read)?;
    Ok(seen.map(|seen| serde_json::to_string(&seen).unwrap()))
}

/// A reader at the grade of content is given a message whole, one at the grade of the envelope all but
/// what it says and the name of its conversation, and one at the grade of existence none of it.
///
/// Scenario: ana's message to bo, about nothing, said at 0 by the act `ask`, its audience stamped at
/// each of the three grades in turn, each with the bytes the store keeps of what it says, `"4"`, at
/// hand, and the name ana gave the conversation, `trip` (§8.3); then at the grade of content with no bytes, as an act with no content leaves, and
/// with bytes that are no JSON. What varies is the grade and the bytes.
///
/// Expected behavior:
/// - at the grade of content, the message says its author, its text, its context, its id, its act,
///   who said it, whom it is to, its thread and its time;
/// - at the grade of the envelope, the same but for its text and its context;
/// - at the grade of existence, nothing: neither who said it, nor whom it is to, nor what it is
///   about, nor its thread, nor its time;
/// - with no bytes it has its context and no text, and with bytes that are no JSON it stops as not built.
#[test]
fn each_grade_of_reader_is_given_what_its_grade_reads_of_a_message() {
    let said = Some(br#""4""#.as_slice());

    let content = seen(Grade::Content, said);
    let envelope = seen(Grade::Envelope, said);
    let existence = seen(Grade::Existence, said);
    let nothing_said = seen(Grade::Content, Some(b""));
    let no_json = seen(Grade::Content, Some(b"{"));

    let after = r#""id":"message-1","act":"ask","principal":"ana","to":"agent/bo","thread":"message-1","at":"0"}"#;
    let line = |text: &str| Ok(Some(format!(r#"{{"author":"agent/ana",{text}{after}"#)));
    assert_eq!(content, line(r#""text":"4","context":"trip","#));
    assert_eq!(envelope, line(""));
    assert_eq!(existence, Ok(None));
    assert_eq!(nothing_said, line(r#""context":"trip","#));
    assert!(
        matches!(&no_json, Err(Failed::NotBuilt(what)) if what.starts_with("the content kept with the message `message-1` is no JSON text")),
        "{no_json:?}"
    );
}

/// A message to a selection is seen with the selection's digest and count, and with its seats, in
/// their order, by a read of the message alone; a turn that shows it gives no seat.
///
/// Scenario: ana's message, read at the grade of the envelope, made to the selection of `agent/cy`,
/// `agent/bo` and `agent/dee`, in that order, whose digest the ledger holds; seen by a read of it,
/// then in a turn that shows it, then with a digest that is not one the wire writes. What varies is
/// how it is seen.
///
/// Expected behavior:
/// - neither way gives `to`, which names one seat alone;
/// - a read gives `selection` with the digest, the count `3` and the three seats in their order;
/// - a turn gives `selection` with the digest and the count, and no seat;
/// - a digest the wire does not write stops as not built, naming it.
#[test]
fn a_message_to_a_selection_gives_its_seats_to_a_read_and_its_digest_and_count_to_a_turn() {
    let digest = format!("sha256:{}", "0".repeat(64));
    let seat = |point: &str| Seat {
        space: Space(Name("work".to_owned())),
        role: Name("agent".to_owned()),
        point: Name(point.to_owned()),
    };
    let to_selection = |digest: &str| {
        let mut message = message_at(Grade::Envelope);
        message.to = Party::Selection(Selection {
            seats: vec![seat("cy"), seat("bo"), seat("dee")],
            digest: Digest(digest.to_owned()),
        });
        message
    };
    let line = |viewed: Viewed| {
        message_seen(&to_selection(&digest), None, viewed)
            .map(|seen| seen.map(|seen| serde_json::to_string(&seen).unwrap()))
    };

    let read = line(Viewed::Read);
    let turn = line(Viewed::Turn);
    let unwritten = message_seen(&to_selection("selection:agent/cy"), None, Viewed::Read);

    let seen = |selection: &str| {
        Ok(Some(format!(
            r#"{{"author":"agent/ana","id":"message-1","act":"ask","principal":"ana","selection":{{"digest":"{digest}","count":"3"{selection}}},"thread":"message-1","at":"0"}}"#
        )))
    };
    assert_eq!(read, seen(r#","to":["agent/cy","agent/bo","agent/dee"]"#));
    assert_eq!(turn, seen(""));
    assert!(
        matches!(&unwritten, Err(Failed::NotBuilt(what)) if what.contains("`selection:agent/cy`")),
        "{unwritten:?}"
    );
}
