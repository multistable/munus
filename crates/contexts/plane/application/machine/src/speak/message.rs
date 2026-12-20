// SPDX-License-Identifier: Apache-2.0
//! A message as the wire carries what is seen of it (`wire::MessageSeen`), one way for a read of it
//! and for a pull that shows it: what its envelope holds, for a reader at the grade of the envelope
//! or of content, and what it says, with the name its author gave its conversation, for a reader at
//! the grade of content alone. A reader at the
//! grade of existence is given none of it, the principal that said it, whom it is to, what it is
//! about, its thread and its time among what it is not given (§8.3). A message to a selection is
//! seen with the selection's digest and count, and with its seats on a read of the message alone:
//! a turn that shows it to each of a thousand seats does not give each the thousand (§4.7).

use kernel::project;
use kernel::shape::envelope::Kind;
use kernel::shape::ledger::Id;
use kernel::shape::machine::Grade;
use kernel::shape::parties::{Author, Party};
use kernel::shape::saying::Message;
use kernel::shape::seats::Seat;
use wire::{Content, MessageSeen, Natural, SelectionSeen, Text};

use crate::machine::Failed;
use crate::project::Told;

/// How a message is seen: by a read of it, which gives the seats of the selection it is to, or in
/// a turn that shows it, which gives the selection's digest and count alone (§4.7, §13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Viewed {
    /// A read that names the message, alone or with the task it is of.
    Read,
    /// A turn that shows it to the seat it is to.
    Turn,
}

/// Returns what is seen of `message`, which the projection shows its reader, where `told` is the
/// bytes the store keeps of what it says and the name of its conversation; none where its reader reads it at the grade of existence.
/// What it says is the content its act carried, as the JSON library wrote it, read back by the
/// wire's reader of a content; it and the name are none where its reader reads it below the grade of
/// content, and it is none
/// where the act carried no content, which the store keeps as no bytes. The seats of the selection
/// it is to are given where it is `viewed` by a read.
///
/// # Errors
///
/// Not built, for a message said as no seat, where the bytes are not a JSON text the wire's
/// content reads, such as bytes an act made other than through the wire carried, and where the
/// digest of its selection is not one the wire writes; a fault, for a message of another fact's
/// kind.
pub(super) fn message_seen(
    message: &Message,
    told: Option<&Told>,
    viewed: Viewed,
) -> Result<Option<MessageSeen>, Failed> {
    let told = match project::grade(message) {
        Grade::Content => told,
        Grade::Envelope => None,
        Grade::Existence => return Ok(None),
    };
    let Author::Principal {
        principal, seat, ..
    } = &message.envelope.source.author
    else {
        return Err(Failed::NotBuilt(format!(
            "the message `{}` was said as no seat, which the wire's message seen does not carry",
            message.id.0
        )));
    };
    let Kind::Message(kind) = &message.envelope.kind else {
        return Err(Failed::Fault(format!(
            "the message `{}` is of the kind {:?}",
            message.id.0, message.envelope.kind
        )));
    };
    let mut seen = MessageSeen::new(text(&spelled(seat))?);
    seen.kind = kind.as_ref().map(|kind| text(&kind.0)).transpose()?;
    seen.text = said(&message.id, told.map(|told| told.content.as_slice()))?;
    seen.context = (told.and_then(|told| told.context.as_ref()))
        .map(|context| text(&context.0))
        .transpose()?;
    seen.id = Some(text(&message.id.0)?);
    seen.act = Some(text(&message.envelope.source.act.0)?);
    seen.principal = Some(text(&principal.0.0)?);
    seen.to = seat_of(Some(&message.to))?;
    seen.selection = selection_of(&message.to, viewed)?;
    seen.about = (message.envelope.about.as_ref())
        .map(|about| text(&about.fact.0))
        .transpose()?;
    seen.thread = Some(text(&message.thread.0)?);
    seen.at = Some(Natural::from(message.envelope.lifetime.started.0));
    Ok(Some(seen))
}

/// Returns what the message `id` says, as the wire's `text`, from its bytes `content`.
fn said(id: &Id, content: Option<&[u8]>) -> Result<Option<Content>, Failed> {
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

/// Returns the seat `party` is, as the wire's text; none where it is no one seat, or no party.
pub(super) fn seat_of(party: Option<&Party>) -> Result<Option<Text>, Failed> {
    match party {
        Some(Party::Seat(seat)) => text(&spelled(seat)).map(Some),
        Some(Party::Selection(_) | Party::Scope(_) | Party::Plane(_)) | None => Ok(None),
    }
}

/// Returns what is seen of the selection `party` is, where it is one: its digest and how many seats
/// it holds, and, seen by a read, each seat in its order.
///
/// # Errors
///
/// Not built, where the digest the ledger holds is not one the wire writes.
fn selection_of(party: &Party, viewed: Viewed) -> Result<Option<SelectionSeen>, Failed> {
    let Party::Selection(selection) = party else {
        return Ok(None);
    };
    let digest = wire::Digest::new(&selection.digest.0).map_err(|_| {
        Failed::NotBuilt(format!(
            "the digest `{}` of a selection, which is not one the wire writes",
            selection.digest.0
        ))
    })?;
    let count = u64::try_from(selection.seats.len()).unwrap_or(u64::MAX);
    let mut seen = SelectionSeen::new(digest, Natural::from(count));
    if viewed == Viewed::Read {
        let seats: Result<Vec<Text>, Failed> = (selection.seats.iter())
            .map(|seat| text(&spelled(seat)))
            .collect();
        seen.to = Some(seats?);
    }
    Ok(Some(seen))
}

/// Returns a seat written as the wire writes it, `<role>/<key>`.
pub(super) fn spelled(seat: &Seat) -> String {
    format!("{}/{}", seat.role.0, seat.point.0)
}

/// Returns `value` as the wire's text.
pub(super) fn text(value: &str) -> Result<Text, Failed> {
    Text::new(value).map_err(|error| Failed::Fault(format!("a text `{value}`: {error}")))
}

#[cfg(test)]
mod tests;
