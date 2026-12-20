// SPDX-License-Identifier: Apache-2.0
//! Which message a read fills with what it says: one the projection shows at the grade of content,
//! and no other.

use kernel::project::Seen;
use kernel::saying::send::{self, Saying};
use kernel::shape::ledger::{Digest, Id, Name, Space, Time};
use kernel::shape::machine::Grade;
use kernel::shape::parties::{Author, Principal};
use kernel::shape::saying::Message;
use kernel::shape::seats::Seat;

use super::at_content;

/// Returns the seat `agent/<point>` of the space `work`.
pub(crate) fn agent(point: &str) -> Seat {
    Seat {
        space: Space(Name("work".to_owned())),
        role: Name("agent".to_owned()),
        point: Name(point.to_owned()),
    }
}

/// Returns the message ana's send leaves to bo, its audience stamped at the grade given.
pub(crate) fn message_at(grade: Grade) -> Message {
    let (ana, bo) = (agent("ana"), agent("bo"));
    let author = Author::Principal {
        principal: Principal(Name("ana".to_owned())),
        seat: ana.clone(),
        capacity: None,
        chain: Vec::new(),
    };
    let act = Id("ask".to_owned());
    let saying = Saying {
        act: &act,
        author: &author,
        from: &ana,
        to: &bo,
        about: None,
    };
    let id = Id("message-1".to_owned());
    let mut message = send::message(&saying, id, None, Digest("ask's".to_owned()), Time(0));
    message.envelope.audience.grade = grade;
    message
}

/// A message is filled with what it says only where its reader reads it at the grade of content.
///
/// Scenario: a message the projection shows its reader, its audience stamped at each of the three
/// grades in turn (§8.3), and a read that shows no message, the projection's answer for an id that
/// names nothing; what varies is the grade.
///
/// Expected behavior:
/// - the message stamped at the grade of content is filled;
/// - the message stamped at the grade of existence or of the envelope is not;
/// - a read that shows no message is not.
#[test]
fn a_message_is_filled_only_where_its_reader_reads_it_at_the_grade_of_content() {
    let at = |grade| {
        let seen = Seen::Message(message_at(grade));
        at_content(&seen).is_some()
    };

    assert_eq!(
        [
            at(Grade::Content),
            at(Grade::Existence),
            at(Grade::Envelope)
        ],
        [true, false, false]
    );
    assert_eq!(at_content(&Seen::Nothing), None);
}
