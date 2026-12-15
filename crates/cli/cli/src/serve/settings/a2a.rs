// SPDX-License-Identifier: Apache-2.0
//! The settings of A2A: the values they take ([`url`], [`seat`], [`callers`]), the port A2A comes
//! to where none is given ([`ported`]), and the rules they are held to ([`broken`]): production
//! serves A2A at the address that `a2a.public_url` names, and takes no other of them without it;
//! and A2A is served on a port of its own.

use serde_json::{Value, json};

use super::{Mode, Setting, Settings, Source};
use crate::bound::{ARGUMENT, DIRECTORY};

/// The most principals that `a2a.callers` gives a seat.
const CALLERS: usize = 1_024;

/// What an address `<role>/<key>` is, as a pattern of JSON Schema.
const SEAT: &str = "^[^/]+/.+$";

/// The settings that production reads only beside `a2a.public_url`.
const BESIDE: [&str; 4] = ["a2a.port", "a2a.callers", "a2a.root", "a2a.public_cards"];

/// Whether `text` is an address that clients call: `https://` or `http://`, a host, a port or
/// none, and a path or none, with no user, no query and no fragment, each character one that an
/// address holds as it is (RFC 3986, section 2).
pub(super) fn url(text: &str) -> bool {
    let Some(rest) = (text.strip_prefix("https://")).or_else(|| text.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest
        .split_once('/')
        .map_or(rest, |(authority, _)| authority);
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.ends_with(']') => (host, Some(port)),
        Some(_) | None => (authority, None),
    };
    let ported = port.is_none_or(|port| {
        port.bytes().all(|byte| byte.is_ascii_digit()) && port.parse::<u16>().is_ok()
    });
    let bracketed = host.starts_with('[') && host.ends_with(']');
    let hosted = !host.is_empty() && (bracketed || !host.contains([':', '[', ']']));
    let held = |byte: u8| byte.is_ascii_graphic() && !br#""<>\^`{|}?#@"#.contains(&byte);
    ported && hosted && text.len() <= DIRECTORY && text.bytes().all(held)
}

/// Whether `text` is an address `<role>/<key>`, of 1 to [`ARGUMENT`] characters: neither is empty,
/// and the key may hold a `/`, as one under a prefix does.
pub(super) fn seat(text: &str) -> bool {
    text.chars().count() <= ARGUMENT
        && (text.split_once('/')).is_some_and(|(role, key)| !role.is_empty() && !key.is_empty())
}

/// Whether `value` is a table of at most [`CALLERS`] principals, each with the address it acts as.
pub(super) fn callers(value: &Value) -> bool {
    value.as_object().is_some_and(|callers| {
        callers.len() <= CALLERS
            && callers.iter().all(|(principal, acts)| {
                (1..=ARGUMENT).contains(&principal.chars().count())
                    && acts.as_str().is_some_and(seat)
            })
    })
}

/// Returns what `a2a.callers` takes, in a refusal's words.
pub(super) fn called() -> String {
    format!(
        "a table of at most {CALLERS} principals, each a text of 1 to {ARGUMENT} characters that gives the address `<role>/<key>` it acts as"
    )
}

/// Returns the schema of an address `<role>/<key>`.
pub(super) fn seated() -> Value {
    json!({ "type": "string", "minLength": 3, "maxLength": ARGUMENT, "pattern": SEAT })
}

/// Returns the schema of `a2a.callers`.
pub(super) fn calling() -> Value {
    json!({
        "type": "object",
        "maxProperties": CALLERS,
        "propertyNames": { "minLength": 1, "maxLength": ARGUMENT },
        "additionalProperties": seated()
    })
}

/// Gives `a2a.port` the port it comes to where no layer gave one: the one after `listen.port`, so
/// that a second server on this machine, started at another port, needs no word of A2A's; and `0`,
/// any free one, where the system chooses that port too, or where no port is after it.
pub(super) fn ported(values: &mut [(&'static Setting, Option<Value>, Source)]) {
    let listened = (values.iter())
        .find(|(setting, _, _)| setting.path == "listen.port")
        .and_then(|(_, value, _)| u16::try_from(value.as_ref()?.as_u64()?).ok());
    let after = match listened {
        None | Some(0) => 0,
        Some(port) => port.checked_add(1).unwrap_or_default(),
    };
    for (setting, value, _) in values {
        if setting.path == "a2a.port" && value.is_none() {
            *value = Some(Value::from(after));
        }
    }
}

impl Settings {
    /// Whether the settings serve A2A: always in development, and in production where
    /// `a2a.public_url` names the address clients call.
    #[must_use]
    pub fn serves_a2a(&self) -> bool {
        self.mode() == Mode::Development || self.value("a2a.public_url").is_some()
    }
}

/// Returns the first rule the settings break, its setting's path and the change it needs, in the
/// order they are checked.
pub(super) fn broken(settings: &Settings) -> Option<(&'static str, &'static str)> {
    if !settings.serves_a2a() {
        let given = |path: &&str| match settings.source(path) {
            Some(Source::File | Source::Environment | Source::Flag) => true,
            Some(Source::Default | Source::Mode) | None => false,
        };
        return BESIDE.into_iter().find(given).map(|path| {
            (
                path,
                "Name in `a2a.public_url` the address clients call, or remove it: production serves A2A only where that address is named, and reads this for A2A alone.",
            )
        });
    }
    let port = settings.value("a2a.port").and_then(Value::as_u64);
    (port != Some(0) && port == settings.value("listen.port").and_then(Value::as_u64)).then_some((
        "a2a.port",
        "Name another port than `listen.port`: A2A is served on a port of its own.",
    ))
}
