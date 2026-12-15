// SPDX-License-Identifier: Apache-2.0
//! What each grade of reader is given of a message in the wire's words.

use kernel::shape::machine::Grade;

use super::message_seen;
use crate::machine::Failed;
use crate::project::tests::message_at;

/// What is seen of a message read at `grade`, its bytes `content`, as the line the wire writes.
fn seen(grade: Grade, content: Option<&[u8]>) -> Result<Option<String>, Failed> {
    let seen = message_seen(&message_at(grade), content)?;
    Ok(seen.map(|seen| serde_json::to_string(&seen).unwrap()))
}

/// A reader at the grade of content is given a message whole, one at the grade of the envelope all but
/// what it says, and one at the grade of existence none of it.
///
/// Scenario: ana's message to bo, about nothing, said at 0 by the act `ask`, its audience stamped at
/// each of the three grades in turn, each with the bytes the store keeps of what it says, `"4"`, at
/// hand (§8.3); then at the grade of content with no bytes, as an act with no content leaves, and
/// with bytes that are no JSON. What varies is the grade and the bytes.
///
/// Expected behavior:
/// - at the grade of content, the message says its author, its text, its id, its act, who said it,
///   whom it is to, its thread and its time;
/// - at the grade of the envelope, the same but for its text;
/// - at the grade of existence, nothing: neither who said it, nor whom it is to, nor what it is
///   about, nor its thread, nor its time;
/// - with no bytes it has no text, and with bytes that are no JSON it stops as not built.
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
    assert_eq!(content, line(r#""text":"4","#));
    assert_eq!(envelope, line(""));
    assert_eq!(existence, Ok(None));
    assert_eq!(nothing_said, envelope);
    assert!(
        matches!(&no_json, Err(Failed::NotBuilt(what)) if what.starts_with("the content kept with the message `message-1` is no JSON text")),
        "{no_json:?}"
    );
}
