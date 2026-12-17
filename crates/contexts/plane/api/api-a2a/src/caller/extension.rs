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
use serde_json::{Map, Value, json};
use wire::{MessageSeen, Natural, TaskSeen, Text, Wake};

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
    /// split at commas and trimmed, matched byte for byte.
    pub(crate) fn of(head: &Parts) -> Self {
        let given: Vec<&str> = (head.headers.get_all(HEADER).iter())
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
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

    /// Returns what an answer that used them says in its `A2A-Extensions`; none where it names
    /// none.
    pub(crate) fn echo(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| {
            let uris: Vec<&str> = self.0.iter().map(|extension| extension.uri()).collect();
            uris.join(", ")
        })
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
        serde_json::to_value($value).ok().filter(Value::is_string)
    };
}

/// Returns `custody/v1` of `task`: its position, how it ended where it has, and its deadline where
/// the read gives one.
pub(crate) fn custody(task: &TaskSeen) -> Value {
    let mut custody = Map::new();
    if let Some(position) = word!(&task.position) {
        custody.insert("position".to_owned(), position);
    }
    let ended = (task.detail.as_ref().and_then(|detail| word!(detail)))
        .or_else(|| task.ending.as_ref().and_then(|ending| word!(ending)));
    if let Some(ended) = ended {
        custody.insert("ended".to_owned(), ended);
    }
    if let Some(at) = task.deadline.as_ref().and_then(instant) {
        custody.insert("deadline".to_owned(), at);
    }
    Value::Object(custody)
}

/// Returns `at`, in the ledger's seconds, as A2A's types write a time; none where it is past what
/// they hold.
fn instant(at: &Natural) -> Option<Value> {
    let at = chrono::DateTime::from_timestamp(i64::try_from(at.get()).ok()?, 0)?;
    serde_json::to_value(at).ok()
}

/// Returns `provenance/v1` of `said`: its seat, and its principal where the read showed it.
fn provenance(said: &MessageSeen) -> Value {
    let mut provenance = json!({ "seat": said.author.as_str() });
    if let (Some(principal), Some(object)) = (&said.principal, provenance.as_object_mut()) {
        object.insert("principal".to_owned(), json!(principal.as_str()));
    }
    provenance
}

/// Puts on `written`, a task as `GetTask` writes it of `task` with the messages `told`, the
/// extensions `named` names: custody on the task, provenance on each message and the artifact.
pub(crate) fn on_task(
    written: &mut Value,
    task: &TaskSeen,
    told: &BTreeMap<Text, MessageSeen>,
    named: &Named,
) {
    if named.has(Extension::Custody) {
        put(written, Extension::Custody, custody(task));
    }
    on_messages(written, told, named);
}

/// Puts provenance, where `named` names it, on each message of `written` (its history and its
/// status's) and each artifact, as the messages `told` say: a message by the id its sender gave
/// it or its own, an artifact by its answer's.
pub(crate) fn on_messages(written: &mut Value, told: &BTreeMap<Text, MessageSeen>, named: &Named) {
    if !named.has(Extension::Provenance) {
        return;
    }
    let by: BTreeMap<&str, &MessageSeen> = (told.iter())
        .flat_map(|(id, said)| {
            [Some(id.as_str()), said.act.as_ref().map(Text::as_str)]
                .into_iter()
                .flatten()
                .map(move |named| (named, said))
        })
        .collect();
    let on = |item: &mut Value, key: &str| {
        let said = (item.get(key).and_then(Value::as_str)).and_then(|id| by.get(id).copied());
        if let Some(said) = said {
            put(item, Extension::Provenance, provenance(said));
        }
    };
    if let Some(history) = written.get_mut("history").and_then(Value::as_array_mut) {
        for message in history {
            on(message, "messageId");
        }
    }
    if let Some(message) = (written.get_mut("status")).and_then(|status| status.get_mut("message"))
    {
        on(message, "messageId");
    }
    if let Some(message) = written.get_mut("message") {
        on(message, "messageId");
    }
    if let Some(artifacts) = written.get_mut("artifacts").and_then(Value::as_array_mut) {
        for artifact in artifacts {
            on(artifact, "artifactId");
        }
    }
    if let Some(artifact) = written.get_mut("artifact") {
        on(artifact, "artifactId");
    }
}

/// Puts `send/v1`'s answer on `answered`, a task or a message, where `named` names it and the send
/// decided a wake: the decision, and why where it says.
pub(crate) fn on_sent(answered: &mut Value, wake: Option<&Wake>, named: &Named) {
    if let (true, Some(wake)) = (named.has(Extension::Send), wake) {
        put(answered, Extension::Send, json!({ "wake": wake }));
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
const DEADLINE: &str = concat!("metadata.", address!("send"), ".deadline");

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
    let deadline = match given.get("deadline") {
        None | Some(Value::Null) => None,
        Some(at) => Some(seconds(at).ok_or((
            DEADLINE,
            "it is an instant, as RFC 3339 writes one, past 1970",
        ))?),
    };
    let wake = match given.get("wake") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(wake)) => *wake,
        Some(_) => {
            return Err((WAKE, "it is true or false"));
        }
    };
    Ok(Asks { deadline, wake })
}

/// Returns the instant `at`, written as RFC 3339 writes one, in whole seconds since 1970, rounded
/// up.
fn seconds(at: &Value) -> Option<u64> {
    at.as_str()?;
    let at: chrono::DateTime<chrono::Utc> = serde_json::from_value(at.clone()).ok()?;
    let whole = u64::try_from(at.timestamp()).ok()?;
    Some(whole + u64::from(at.timestamp_subsec_nanos() > 0))
}

/// Returns the schema of each extension's values, by its name, as `docs/a2a/<name>/v1.json`
/// publishes it: what a client reads of it, and, of `send`, what it may ask. Each is open: a
/// reader keeps a key and a word it doesn't know, so a later field breaks no reader of `v1`.
#[must_use]
pub fn schemas() -> Vec<(&'static str, Value)> {
    vec![
        ("custody", custody_schema()),
        ("send", send_schema()),
        ("provenance", provenance_schema()),
        ("capabilities", capabilities_schema()),
    ]
}

/// Returns the schema of `extension`, titled `title`, its body `body`.
fn schema(extension: Extension, title: &str, body: &Value) -> Value {
    let mut schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": format!("{}.json", extension.uri()),
        "title": title,
    });
    if let (Some(schema), Some(body)) = (schema.as_object_mut(), body.as_object()) {
        schema.extend(body.clone());
    }
    schema
}

/// Returns the schema of an open word, which says `about`.
fn open_word(about: &str) -> Value {
    json!({ "type": "string", "description": about })
}

/// Returns the schema of an instant, as RFC 3339 writes one, which says `about`.
fn instant_schema(about: &str) -> Value {
    json!({ "type": "string", "format": "date-time", "description": about })
}

/// Returns the schema of `custody/v1`.
fn custody_schema() -> Value {
    let title = "custody/v1: where a task stands, at a task's or a status update's metadata";
    schema(
        Extension::Custody,
        title,
        &json!({
            "type": "object",
            "properties": {
                "position": open_word("Where the task stands: gated, waiting, taken, working, input_required, set_aside or closed; open to more."),
                "ended": open_word("How it ended, where it has: the detail where munus gives one (answer, report, attention, declined, failed, gone, at_the_close, ...), else the ending (completed, refused, canceled, expired); open to more."),
                "deadline": instant_schema("When the task expires if it has not ended, where the read gives it; never on a status update."),
            },
            "required": ["position"],
        }),
    )
}

/// Returns the schema of `send/v1`: its request and its answer.
fn send_schema() -> Value {
    let title = "send/v1: a send's deadline and wake, at the request's metadata; the decision on the wake, at the answer's";
    schema(
        Extension::Send,
        title,
        &json!({
            "$defs": {
                "request": {
                    "type": "object",
                    "properties": {
                        "deadline": instant_schema("When the task the send opens expires, rounded up to the second."),
                        "wake": { "type": "boolean", "description": "Whether the send asks that its agent be woken." },
                    },
                },
                "answer": {
                    "type": "object",
                    "properties": {
                        "wake": {
                            "type": "object",
                            "properties": {
                                "decision": open_word("What was decided of the wake: granted, folded, deferred or at_the_pass; open to more."),
                                "why": open_word("Why, where munus says."),
                            },
                            "required": ["decision"],
                        },
                    },
                },
            },
            "anyOf": [{ "$ref": "#/$defs/request" }, { "$ref": "#/$defs/answer" }],
        }),
    )
}

/// Returns the schema of `provenance/v1`.
fn provenance_schema() -> Value {
    let title = "provenance/v1: who said a message, at a message's or an artifact's metadata";
    schema(
        Extension::Provenance,
        title,
        &json!({
            "type": "object",
            "properties": {
                "seat": open_word("The seat the message was said as."),
                "principal": open_word("The principal that said it, where the reader is shown it."),
            },
            "required": ["seat"],
        }),
    )
}

/// Returns the schema of `capabilities/v1`'s params.
fn capabilities_schema() -> Value {
    let title = "capabilities/v1: how an agent is woken, at its card's declaration's params";
    schema(
        Extension::Capabilities,
        title,
        &json!({
            "type": "object",
            "properties": {
                "wakeable": { "type": "boolean", "description": "Whether the runtime that serves the address may be woken." },
                "arrivalsWake": { "type": "boolean", "description": "Whether each arrival at the address wakes it." },
            },
            "required": ["wakeable", "arrivalsWake"],
        }),
    )
}

#[cfg(test)]
mod tests {
    use hyper::Request;

    use super::{BASE, Extension, Named, seconds};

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

    /// A call names extensions in every header it carries, by their exact addresses.
    ///
    /// Scenario: two `A2A-Extensions` headers, one of them written in capitals, lists with
    /// spaces about commas; among them custody's address in another case, a `v2` of send's, a
    /// stranger's, provenance's and capabilities' exactly.
    ///
    /// Expected behavior:
    /// - provenance and capabilities alone, echoed in the card's order;
    /// - a head with no header names none.
    #[test]
    fn a_call_names_extensions_in_every_header_by_exact_uri() {
        let head = Request::builder()
            .header("A2A-Extensions", "https://example.com/ext/v1 ,  https://w3id.org/munus/a2a/capabilities/v1")
            .header(
                "a2a-extensions",
                "HTTPS://W3ID.ORG/MUNUS/A2A/CUSTODY/V1,https://w3id.org/munus/a2a/send/v2, https://w3id.org/munus/a2a/provenance/v1",
            )
            .body(())
            .unwrap()
            .into_parts()
            .0;

        let named = Named::of(&head);

        assert_eq!(
            named,
            Named(vec![Extension::Provenance, Extension::Capabilities])
        );
        assert_eq!(
            named.echo().as_deref(),
            Some(
                "https://w3id.org/munus/a2a/provenance/v1, https://w3id.org/munus/a2a/capabilities/v1"
            )
        );
        let none = Request::builder().body(()).unwrap().into_parts().0;
        assert_eq!(Named::of(&none).echo(), None);
    }

    /// A deadline is an RFC 3339 instant, rounded up to the second.
    ///
    /// Scenario: a whole second, a fraction past one, an offset, a number, and a date alone.
    ///
    /// Expected behavior:
    /// - the seconds, the next second, and the same instant in UTC;
    /// - none for the number and the date alone.
    #[test]
    fn a_deadline_is_read_as_an_instant_rounded_up() {
        let read = |at: serde_json::Value| seconds(&at);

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
    }
}
