// SPDX-License-Identifier: Apache-2.0
//! A2A's extensions (A2A 1.0, §3.2.6, §4.6): what munus knows and A2A's own shapes have no place
//! for, told only to a call that names it. Four, none required, each under an address made of
//! [`BASE`]: `custody`, where a task stands and how it ended; `send`, a send's deadline and wake,
//! and what was decided of the wake; `provenance`, who said each message; `capabilities`, on a
//! card, how its agent is woken.
//!
//! A call names an extension in its `A2A-Extensions` headers, each a list split at commas, by its
//! address byte for byte; any other is ignored, a later version of ours too, and none is used in
//! its place. An answer that used any says which in its own `A2A-Extensions`. A value is put on
//! only from what the call read for its caller anyway, so an extension never shows more than
//! munus's own read shows the same caller.

use std::collections::BTreeMap;

use hyper::http::request::Parts;
use serde_json::{Map, Value};
use wire::{MessageSeen, Natural, TaskSeen, Text, Wake};

use crate::operation::Operation;

mod values;

pub use values::schemas;
use values::{Capabilities, Custody, Decided, Provenance, SendAnswer, SendAsks};

/// The header a call names its extensions in, and an answer those it used (A2A 1.0, §3.2.6).
pub(crate) const HEADER: &str = "a2a-extensions";

/// Returns the base of every extension's address, the one place it is written: an address once
/// released is for ever, and a breaking change takes a new one, its version (§4.6.3).
macro_rules! base {
    () => {
        "https://w3id.org/munus/a2a/"
    };
}

/// The base of every extension's address, which each test of an address holds it to.
#[cfg(test)]
const BASE: &str = base!();

/// Returns the address of the extension `$name`, version 1, under the base.
macro_rules! address {
    ($name:literal) => {
        concat!(base!(), $name, "/v1")
    };
}

/// One of munus's extensions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Extension {
    /// Where a task stands, how it ended and its deadline, on a task and each status it streams.
    Custody,
    /// A send's deadline and wake, read from its request, and the decision on the wake, answered.
    Send,
    /// The seat, and where the read shows it the principal, that said each message.
    Provenance,
    /// On a card, whether its agent may be woken and whether each arrival wakes it.
    Capabilities,
}

impl Extension {
    /// Every extension, in the order a card declares them and an answer names them.
    pub(crate) const ALL: [Self; 4] = [
        Self::Custody,
        Self::Send,
        Self::Provenance,
        Self::Capabilities,
    ];

    /// Returns its address.
    pub(crate) const fn uri(self) -> &'static str {
        match self {
            Self::Custody => address!("custody"),
            Self::Send => address!("send"),
            Self::Provenance => address!("provenance"),
            Self::Capabilities => address!("capabilities"),
        }
    }

    /// Returns what a card says of it.
    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::Custody => {
                "Where a task stands in munus, how it ended and its deadline, at the task's metadata."
            }
            Self::Send => {
                "A send's deadline and a wake asked for, at the request's metadata; what was decided of the wake, at the answer's."
            }
            Self::Provenance => {
                "The seat, and where it is shown the principal, that said each message, at its metadata."
            }
            Self::Capabilities => {
                "Whether this agent may be woken, and whether each arrival wakes it, in its params."
            }
        }
    }
}

/// The extensions a call names that munus has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Named(Vec<Extension>);

impl Named {
    /// Returns those that `head` names, in every `A2A-Extensions` header it carries, each a list
    /// split at commas and trimmed, matched byte for byte; a name that is no text is ignored, and
    /// the others beside it kept.
    pub(crate) fn of(head: &Parts) -> Self {
        let given: Vec<&str> = (head.headers.get_all(HEADER).iter())
            .flat_map(|value| value.as_bytes().split(|byte| *byte == b','))
            .filter_map(|name| std::str::from_utf8(name).ok())
            .map(str::trim)
            .collect();
        Self(
            (Extension::ALL.into_iter())
                .filter(|extension| given.contains(&extension.uri()))
                .collect(),
        )
    }

    /// Returns whether it names `extension`.
    pub(crate) fn has(&self, extension: Extension) -> bool {
        self.0.contains(&extension)
    }

    /// Returns what an answer of `operation` says in its `A2A-Extensions`: those it names that the
    /// operation carries, which it used; none where that is none.
    pub(crate) fn echo(&self, operation: Operation) -> Option<String> {
        let used: Vec<&str> = (self.0.iter())
            .filter(|extension| carried(operation).contains(extension))
            .map(|extension| extension.uri())
            .collect();
        (!used.is_empty()).then(|| used.join(", "))
    }
}

/// Returns the extensions an answer of `operation` may carry, and so those it can say it used:
/// custody and provenance where it answers a task or a message, and send too where it answers a
/// send. A card's capabilities are its own declaration, made whatever the call names.
pub(crate) const fn carried(operation: Operation) -> &'static [Extension] {
    match operation {
        Operation::GetTask
        | Operation::ListTasks
        | Operation::CancelTask
        | Operation::SubscribeToTask => &[Extension::Custody, Extension::Provenance],
        Operation::SendMessage | Operation::SendStreamingMessage => {
            &[Extension::Custody, Extension::Send, Extension::Provenance]
        }
        Operation::GetExtendedAgentCard | Operation::PushNotifications => &[],
    }
}

/// Puts `value` at `extension`'s address in the `metadata` of `on`, an object, over what was there.
fn put(on: &mut Value, extension: Extension, value: Value) {
    let Some(on) = on.as_object_mut() else {
        return;
    };
    let metadata = on
        .entry("metadata")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(metadata) = metadata.as_object_mut() {
        metadata.insert(extension.uri().to_owned(), value);
    }
}

/// Returns the word the wire spells `$value` with, where it is one.
macro_rules! word {
    ($value:expr) => {
        serde_json::to_value($value)
            .ok()
            .and_then(|word| word.as_str().map(str::to_owned))
    };
}

/// Returns `custody/v1` of `task`: its position, how it ended where it has, and its deadline where
/// the read gives one.
pub(crate) fn custody(task: &TaskSeen) -> Value {
    values::json(&Custody {
        position: word!(&task.position).unwrap_or_default(),
        ending: task.ending.as_ref().and_then(|ending| word!(ending)),
        detail: (task.ending.as_ref())
            .and(task.detail.as_ref())
            .and_then(|detail| word!(detail)),
        deadline: task.deadline.as_ref().and_then(instant),
    })
}

/// Returns `at`, in the ledger's seconds, as A2A's types write a time; none where it is past what
/// they hold.
fn instant(at: &Natural) -> Option<String> {
    let at = chrono::DateTime::from_timestamp(i64::try_from(at.get()).ok()?, 0)?;
    serde_json::to_value(at).ok()?.as_str().map(str::to_owned)
}

/// Returns `provenance/v1` of `said`: its seat, and its principal where the read showed it.
fn provenance(said: &MessageSeen) -> Value {
    values::json(&Provenance {
        seat: said.author.as_str().to_owned(),
        principal: said
            .principal
            .as_ref()
            .map(|principal| principal.as_str().to_owned()),
    })
}

/// Returns `capabilities/v1`'s params of a card that says `waking`.
pub(crate) fn capabilities(waking: wire::Waking) -> Value {
    values::json(&Capabilities {
        wakeable: waking.wakeable,
        arrivals_wake: waking.arrivals_wake,
    })
}

/// The messages an answer is made of, each by the id munus gave it, never the one its sender did:
/// those of its history, in its order, that of its status, and the answer its artifact is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Said {
    /// Each message of its history, in order.
    pub(crate) history: Vec<Text>,
    /// The message of its status, where it has one munus kept.
    pub(crate) status: Option<Text>,
    /// The answer its artifact is, where it has one.
    pub(crate) artifact: Option<Text>,
}

/// Puts on `written`, a task as `GetTask` writes it of `task` from the messages `said`, which
/// `told` holds, the extensions `named` names: custody on the task, provenance on each message and
/// the artifact.
pub(crate) fn on_task(
    written: &mut Value,
    task: &TaskSeen,
    (said, told): (&Said, &BTreeMap<Text, MessageSeen>),
    named: &Named,
) {
    if named.has(Extension::Custody) {
        put(written, Extension::Custody, custody(task));
    }
    on_messages(written, (said, told), named);
}

/// Puts provenance, where `named` names it, on each message of `written` (its history and its
/// status's) and on its artifact, each from the message of `said` it was written of, which `told`
/// holds by the id munus gave it.
pub(crate) fn on_messages(
    written: &mut Value,
    (said, told): (&Said, &BTreeMap<Text, MessageSeen>),
    named: &Named,
) {
    if !named.has(Extension::Provenance) {
        return;
    }
    let on = |item: &mut Value, id: &Text| {
        if let Some(seen) = told.get(id) {
            put(item, Extension::Provenance, provenance(seen));
        }
    };
    if let Some(history) = written.get_mut("history").and_then(Value::as_array_mut) {
        for (message, id) in history.iter_mut().zip(&said.history) {
            on(message, id);
        }
    }
    let status = (written.get_mut("status")).and_then(|status| status.get_mut("message"));
    if let (Some(message), Some(id)) = (status, &said.status) {
        on(message, id);
    }
    let artifact = (written.get_mut("artifacts").and_then(Value::as_array_mut))
        .and_then(|artifacts| artifacts.first_mut());
    if let (Some(artifact), Some(id)) = (artifact, &said.artifact) {
        on(artifact, id);
    }
}

/// Puts `send/v1`'s answer on `answered`, a task or a message, where `named` names it and the send
/// decided a wake: the decision, and why where it says.
pub(crate) fn on_sent(answered: &mut Value, wake: Option<&Wake>, named: &Named) {
    if let (true, Some(wake)) = (named.has(Extension::Send), wake) {
        let answer = SendAnswer {
            wake: Decided {
                decision: word!(&wake.decision).unwrap_or_default(),
                why: wake.why.as_ref().map(|why| why.as_str().to_owned()),
            },
        };
        put(answered, Extension::Send, values::json(&answer));
    }
}

/// What `send/v1` asks of a send.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Asks {
    /// Its deadline, in the ledger's seconds, rounded up to the second.
    pub(crate) deadline: Option<u64>,
    /// Whether it asks for a wake.
    pub(crate) wake: bool,
}

/// The field a send's deadline is refused by.
pub(crate) const DEADLINE: &str = concat!("metadata.", address!("send"), ".deadline");

/// The field a send's wake is refused by.
const WAKE: &str = concat!("metadata.", address!("send"), ".wake");

/// Returns what `named`, a send's parameters, asks by `send/v1` in its own `metadata`, where the
/// call names it; nothing where it doesn't, the metadata unread. A field it doesn't know is
/// ignored (A2A 1.0, §5.7).
///
/// # Errors
///
/// The field, and the form it is in, where a field it knows is not in its form.
pub(crate) fn asks(
    params: &Map<String, Value>,
    named: &Named,
) -> Result<Asks, (&'static str, &'static str)> {
    if !named.has(Extension::Send) {
        return Ok(Asks::default());
    }
    let given = (params
        .get("metadata")
        .and_then(|metadata| metadata.get(Extension::Send.uri())))
    .filter(|given| !given.is_null());
    let Some(given) = given else {
        return Ok(Asks::default());
    };
    let given =
        (given.as_object()).ok_or((concat!("metadata.", address!("send")), "it is an object"))?;
    let instant = "it is an instant, as RFC 3339 writes one, past 1970";
    let read = SendAsks {
        deadline: field(given, "deadline").map_err(|()| (DEADLINE, instant))?,
        wake: field(given, "wake").map_err(|()| (WAKE, "it is true or false"))?,
    };
    let deadline = match &read.deadline {
        Some(at) => Some(seconds(at).ok_or((DEADLINE, instant))?),
        None => None,
    };
    Ok(Asks {
        deadline,
        wake: read.wake.unwrap_or(false),
    })
}

/// Returns the field `name` of `given` as a `T`, none where it is absent or null.
fn field<T: serde::de::DeserializeOwned>(
    given: &Map<String, Value>,
    name: &str,
) -> Result<Option<T>, ()> {
    match given.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(|_| ()),
    }
}

/// Returns the instant `at`, written as RFC 3339 writes one, in whole seconds since 1970, rounded
/// up.
fn seconds(text: &str) -> Option<u64> {
    if !matches!(text.as_bytes().get(10), Some(b'T' | b't')) {
        return None;
    }
    let at: chrono::DateTime<chrono::Utc> = serde_json::from_value(Value::from(text)).ok()?;
    let whole = u64::try_from(at.timestamp()).ok()?;
    Some(whole + u64::from(at.timestamp_subsec_nanos() > 0))
}

#[cfg(test)]
mod tests {
    use hyper::Request;
    use hyper::header::HeaderValue;

    use super::{BASE, Extension, Named, Operation, seconds};

    /// Each extension's address is exactly what it was released as, under the one base.
    ///
    /// Scenario: the four addresses, against their text written out.
    ///
    /// Expected behavior:
    /// - each is its text, byte for byte;
    /// - each is the base, its name and `/v1`.
    #[test]
    fn each_address_is_its_released_text() {
        let released = [
            "https://w3id.org/munus/a2a/custody/v1",
            "https://w3id.org/munus/a2a/send/v1",
            "https://w3id.org/munus/a2a/provenance/v1",
            "https://w3id.org/munus/a2a/capabilities/v1",
        ];
        let names = ["custody", "send", "provenance", "capabilities"];

        let uris = Extension::ALL.map(Extension::uri);

        assert_eq!(uris, released);
        for (uri, name) in uris.iter().zip(names) {
            assert_eq!(*uri, format!("{BASE}{name}/v1"));
        }
    }

    /// A call names extensions in every header it carries, by their exact addresses, and an
    /// answer echoes those its operation carries.
    ///
    /// Scenario: three `A2A-Extensions` headers, one of them written in capitals, lists with
    /// spaces about commas; among them custody's address in another case, a `v2` of send's, a
    /// stranger's, a name holding a byte that is no text, and send's, provenance's and
    /// capabilities' exactly.
    ///
    /// Expected behavior:
    /// - send, provenance and capabilities, the byte ignored with its name alone;
    /// - a send echoes send and provenance, a read provenance alone, the extended card none;
    /// - a head with no header names none.
    #[test]
    fn a_call_names_extensions_in_every_header_by_exact_uri() {
        let unreadable =
            b"https://w3id.org/munus/a2a/custody/v1\xff, https://w3id.org/munus/a2a/send/v1";
        let head = Request::builder()
            .header("A2A-Extensions", "https://example.com/ext/v1 ,  https://w3id.org/munus/a2a/capabilities/v1")
            .header(
                "a2a-extensions",
                "HTTPS://W3ID.ORG/MUNUS/A2A/CUSTODY/V1,https://w3id.org/munus/a2a/send/v2, https://w3id.org/munus/a2a/provenance/v1",
            )
            .header("a2a-extensions", HeaderValue::from_bytes(unreadable).unwrap())
            .body(())
            .unwrap()
            .into_parts()
            .0;

        let named = Named::of(&head);

        assert_eq!(
            named,
            Named(vec![
                Extension::Send,
                Extension::Provenance,
                Extension::Capabilities
            ])
        );
        assert_eq!(
            named.echo(Operation::SendMessage).as_deref(),
            Some("https://w3id.org/munus/a2a/send/v1, https://w3id.org/munus/a2a/provenance/v1")
        );
        assert_eq!(
            named.echo(Operation::GetTask).as_deref(),
            Some("https://w3id.org/munus/a2a/provenance/v1")
        );
        assert_eq!(named.echo(Operation::GetExtendedAgentCard), None);
        let none = Request::builder().body(()).unwrap().into_parts().0;
        assert_eq!(Named::of(&none).echo(Operation::GetTask), None);
    }

    /// A deadline is an RFC 3339 instant, rounded up to the second.
    ///
    /// Scenario: a whole second, a fraction past one, an offset, a number, a date alone, and an
    /// instant with a space for its `T`.
    ///
    /// Expected behavior:
    /// - the seconds, the next second, and the same instant in UTC;
    /// - none for the number, the date alone and the space.
    #[test]
    fn a_deadline_is_read_as_an_instant_rounded_up() {
        let read = |at: serde_json::Value| at.as_str().and_then(seconds);

        assert_eq!(
            read(serde_json::json!("2026-12-17T09:00:00Z")),
            Some(1_797_498_000)
        );
        assert_eq!(
            read(serde_json::json!("2026-12-17T09:00:00.2Z")),
            Some(1_797_498_001)
        );
        assert_eq!(
            read(serde_json::json!("2026-12-17T10:00:00+01:00")),
            Some(1_797_498_000)
        );
        assert_eq!(read(serde_json::json!(1_797_498_000)), None);
        assert_eq!(read(serde_json::json!("2026-12-17")), None);
        assert_eq!(read(serde_json::json!("2026-12-17 09:00:00Z")), None);
    }
}
