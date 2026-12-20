// SPDX-License-Identifier: Apache-2.0
//! A2A's extensions (A2A 1.0, §3.2.6, §4.6): what munus knows and A2A's own shapes have no place
//! for, told only to a call that names it. Two, none required, each under an address made of
//! [`BASE`]: `custody`, where a task stands and how it ended; `send`, a send's deadline and wake,
//! and what was decided of the wake, with, as its parameters on a card, how its agent is woken.
//!
//! A call names an extension in its `A2A-Extensions` headers, each a list split at commas, by its
//! address byte for byte; any other is ignored, a later version of ours too, and none is used in
//! its place. An answer that used any says which in its own `A2A-Extensions`. A value is put on
//! only from what the call read for its caller anyway, so an extension never shows more than
//! munus's own read shows the same caller.

use hyper::http::request::Parts;
use serde_json::{Map, Value};
use wire::{Natural, TaskSeen, Wake};

use crate::operation::Operation;

mod values;

pub use values::schemas;
use values::{Custody, Decided, SendAnswer, SendAsks, SendParams};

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
    /// A send's deadline and wake, read from its request, and the decision on the wake, answered;
    /// on a card, as its parameters, whether its agent may be woken and whether each arrival wakes
    /// it.
    Send,
}

impl Extension {
    /// Every extension, in the order a card declares them and an answer names them.
    pub(crate) const ALL: [Self; 2] = [Self::Custody, Self::Send];

    /// Returns its address.
    pub(crate) const fn uri(self) -> &'static str {
        match self {
            Self::Custody => address!("custody"),
            Self::Send => address!("send"),
        }
    }

    /// Returns what a card says of it.
    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::Custody => {
                "Preview. Where a task stands in munus, how it ended and its deadline, at the task's metadata under this URI, for a call that names it in A2A-Extensions."
            }
            Self::Send => {
                "Preview. A send's deadline and a wake, read from the request's metadata under this URI; what was decided of the wake, at the answer's. Params: whether this agent can be woken."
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
/// custody where it answers a task, and send too where it answers a send. A card's parameters of
/// send are its own declaration, made whatever the call names.
pub(crate) const fn carried(operation: Operation) -> &'static [Extension] {
    match operation {
        Operation::GetTask
        | Operation::ListTasks
        | Operation::CancelTask
        | Operation::SubscribeToTask => &[Extension::Custody],
        Operation::SendMessage | Operation::SendStreamingMessage => {
            &[Extension::Custody, Extension::Send]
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

/// Returns `at`, in the ledger's seconds, as A2A's types write a time; none where RFC 3339 cannot
/// write it, past the last second of the year 9999.
fn instant(at: &Natural) -> Option<String> {
    let at = chrono::DateTime::from_timestamp(i64::try_from(at.get()).ok()?, 0)?;
    if chrono::Datelike::year(&at) > 9999 {
        return None;
    }
    serde_json::to_value(at).ok()?.as_str().map(str::to_owned)
}

/// Returns `send/v1`'s params on a card that says `waking`.
pub(crate) fn send_params(waking: wire::Waking) -> Value {
    values::json(&SendParams {
        wakeable: waking.wakeable,
        arrivals_wake: waking.arrivals_wake,
    })
}

/// Puts custody on `written`, a task as `GetTask` writes it of `task`, where `named` names it.
pub(crate) fn on_task(written: &mut Value, task: &TaskSeen, named: &Named) {
    if named.has(Extension::Custody) {
        put(written, Extension::Custody, custody(task));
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

    use wire::Natural;

    use super::{BASE, Extension, Named, Operation, instant, seconds};

    /// Each extension's address is exactly what it was released as, under the one base.
    ///
    /// Scenario: the two addresses, against their text written out.
    ///
    /// Expected behavior:
    /// - each is its text, byte for byte;
    /// - each is the base, its name and `/v1`.
    #[test]
    fn each_address_is_its_released_text() {
        let released = [
            "https://w3id.org/munus/a2a/custody/v1",
            "https://w3id.org/munus/a2a/send/v1",
        ];
        let names = ["custody", "send"];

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
    /// spaces about commas; among them send's address in another case, a `v2` of custody's, a
    /// stranger's, an address under the base that munus lacks, a name holding a byte that is no
    /// text, and custody's and send's exactly.
    ///
    /// Expected behavior:
    /// - custody and send, the byte ignored with its name alone;
    /// - a send echoes custody and send, a read custody alone, the extended card none;
    /// - a head with no header names none.
    #[test]
    fn a_call_names_extensions_in_every_header_by_exact_uri() {
        let unreadable =
            b"https://w3id.org/munus/a2a/custody/v1\xff, https://w3id.org/munus/a2a/send/v1";
        let head = Request::builder()
            .header("A2A-Extensions", "https://example.com/ext/v1 ,  https://w3id.org/munus/a2a/capabilities/v1")
            .header(
                "a2a-extensions",
                "HTTPS://W3ID.ORG/MUNUS/A2A/SEND/V1,https://w3id.org/munus/a2a/custody/v2, https://w3id.org/munus/a2a/custody/v1",
            )
            .header("a2a-extensions", HeaderValue::from_bytes(unreadable).unwrap())
            .body(())
            .unwrap()
            .into_parts()
            .0;

        let named = Named::of(&head);

        assert_eq!(named, Named(vec![Extension::Custody, Extension::Send]));
        assert_eq!(
            named.echo(Operation::SendMessage).as_deref(),
            Some("https://w3id.org/munus/a2a/custody/v1, https://w3id.org/munus/a2a/send/v1")
        );
        assert_eq!(
            named.echo(Operation::GetTask).as_deref(),
            Some("https://w3id.org/munus/a2a/custody/v1")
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

    /// A deadline is told as RFC 3339 writes a time, up to the last second it writes, and is not
    /// told past it.
    ///
    /// Scenario: the ledger's seconds of `9999-12-31T23:59:59Z`, the second after it, and the
    /// most the ledger holds.
    ///
    /// Expected behavior:
    /// - the first is that instant; the other two are told as none.
    #[test]
    fn a_deadline_rfc_3339_cannot_write_is_not_told() {
        let told = |at: u64| instant(&Natural::from(at));

        assert_eq!(
            told(253_402_300_799).as_deref(),
            Some("9999-12-31T23:59:59Z")
        );
        assert_eq!(told(253_402_300_800), None);
        assert_eq!(told(u64::MAX), None);
    }
}
