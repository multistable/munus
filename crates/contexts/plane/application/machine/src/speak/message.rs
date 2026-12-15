// SPDX-License-Identifier: Apache-2.0
//! What is seen of a message a pull shows, in the wire's words: the seat it was said as, its kind,
//! and what it says.

use kernel::shape::envelope::Kind;
use kernel::shape::ledger::Id;
use kernel::shape::parties::Author;
use kernel::shape::saying::Message;
use kernel::shape::seats::Seat;
use wire::{Content, MessageSeen, Text};

use crate::machine::Failed;

/// Returns what is seen of `message`: the seat it was said as, and its kind, where it has one.
pub(super) fn message_of(message: &Message) -> Result<MessageSeen, Failed> {
    let Author::Principal { seat, .. } = &message.envelope.source.author else {
        return Err(Failed::NotBuilt(format!(
            "the message `{}` was said as no seat, which the wire's message seen does not carry",
            message.id.0
        )));
    };
    let mut seen = MessageSeen::new(text(&spelled(seat))?);
    let Kind::Message(kind) = &message.envelope.kind else {
        return Err(Failed::Fault(format!(
            "the message `{}` is of the kind {:?}",
            message.id.0, message.envelope.kind
        )));
    };
    seen.kind = kind.as_ref().map(|kind| text(&kind.0)).transpose()?;
    Ok(seen)
}

/// Returns what the message `id` says, as the wire's `text`, from the bytes `content` the store
/// keeps with the act that made it: the content the act carried, as the JSON library wrote it,
/// read back by the wire's reader of a content; none where its reader reads it below the grade of
/// content, and none where the act carried no content, which the store keeps as no bytes.
///
/// # Errors
///
/// Not built, where the bytes are not a JSON text the wire's content reads, such as bytes an act
/// made other than through the wire carried.
pub(super) fn said(id: &Id, content: Option<&[u8]>) -> Result<Option<Content>, Failed> {
    match content {
        None | Some([]) => Ok(None),
        Some(bytes) => serde_json::from_slice(bytes).map(Some).map_err(|error| {
            Failed::NotBuilt(format!(
                "the content kept with the message `{}` is no JSON text the wire carries: {error}",
                id.0
            ))
        }),
    }
}

/// Returns a seat written as the wire writes it, `<role>/<key>`.
pub(super) fn spelled(seat: &Seat) -> String {
    format!("{}/{}", seat.role.0, seat.point.0)
}

/// Returns `value` as the wire's text.
pub(super) fn text(value: &str) -> Result<Text, Failed> {
    Text::new(value).map_err(|error| Failed::Fault(format!("a text `{value}`: {error}")))
}
