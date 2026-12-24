// SPDX-License-Identifier: Apache-2.0
//! Holds the log's registry, `crate::describe::events`, to the lines the log writes: each name
//! once in the order of `Event::NAMES`, each line's level its name's, and each name's lines
//! carrying every field it registers and no other.

use std::ffi::OsString;

use serde_json::{Map, json};

use super::super::{BellUnanswered, Event, Failed, Failure, NoReply, Ready};
use super::{each, unanswered};
use crate::Error;
use crate::describe::events::REGISTERED;
use crate::serve::settings::{Layers, SETTINGS, Settings};
use crate::serve::{Serve, Token};

/// Returns a start in development on Postgres, its anchor in a directory, whose calls are known
/// by an issuer's tokens and whose settings declare a charter: one whose ready line carries
/// `data`, `postgres`, `issuers` and `charter`. Its value is read back with the issuer in place of
/// the token, as no start of development's identity names one, so that nothing is written.
fn on_postgres() -> Serve {
    let roles =
        r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"}]"#;
    let variables = [
        ("MUNUS_STORE_KIND", "postgres"),
        (
            "MUNUS_STORE_URL",
            "postgresql://munus@db.example:5432/munus",
        ),
        ("MUNUS_STORE_DATA", "/srv/munus"),
        ("MUNUS_CHARTER_ROLES", roles),
    ];
    let variable = |name: &str| {
        (variables.iter())
            .find(|(held, _)| *held == name)
            .map(|(_, value)| OsString::from(value))
    };
    let layers = Layers {
        options: &Map::new(),
        variables: &variable,
        directory: None,
    };
    let settings = Settings::layered(&layers).unwrap();
    let token = |_: &_| Token::read("dev_0123456789abcdef0123456789abcdef").ok_or(Error::Json);
    let mut value = Serve::of(&settings, token).unwrap().value();
    let start = value.as_object_mut().unwrap();
    start.remove("token");
    start.insert(
        "issuers".to_owned(),
        json!([{"issuer": "platform", "jwks": "https://platform.example/keys", "audience": "munus", "prefix": "app"}]),
    );
    Serve::shown(&value, None).unwrap()
}

/// Returns a line of each field that [`each`] leaves out: each failure said again, a bell the
/// door answered 503, and the ready line of [`on_postgres`].
fn optional() -> Vec<Event> {
    let again = |kind: Failure| Failed {
        space: "dev".to_owned(),
        kind,
        note: "unavailable".to_owned(),
        repeated: 3,
    };
    vec![
        Event::Ready(Ready::new(&on_postgres(), 7117, Some(7118))),
        Event::CourierFailed(again(Failure::Store)),
        Event::CourierHeld(again(Failure::NotBuilt)),
        Event::FollowerFailed(again(Failure::Fault)),
        Event::TellerFailed(again(Failure::Store)),
        Event::BellRefused(again(Failure::Refused)),
        Event::BellUnanswered(BellUnanswered {
            attempt: 20,
            why: NoReply::Status(503),
            ..unanswered()
        }),
        Event::WakeRefused(again(Failure::Refused)),
        Event::CallFailed(again(Failure::Unsure)),
        Event::CallerUnseated(again(Failure::Refused)),
        Event::FrontFailed(again(Failure::Refused)),
    ]
}

/// The registry holds each name of the log once, in the order of `Event::NAMES`.
///
/// Scenario: the registry's names beside `Event::NAMES`.
///
/// Expected behavior:
/// - the registry's names are `Event::NAMES`, in its order: none missing, none added, none
///   twice.
#[test]
fn the_registry_holds_each_name_of_the_log_once_in_its_order() {
    let names: Vec<&str> = REGISTERED
        .iter()
        .map(|registered| registered.name)
        .collect();

    assert_eq!(names, Event::NAMES);
}

/// Each line says the level its name registers, and carries only the fields its name
/// registers, in their order.
///
/// Scenario: one event of each member of the sum, `each()`, and a line of each field it leaves
/// out, `optional()`, each written as its line.
///
/// Expected behavior:
/// - each event's level is the one its name registers;
/// - the keys of each line after `event` and `level` are, in order, among its name's
///   registered fields, in theirs.
#[test]
fn each_line_says_its_registered_level_and_carries_only_registered_fields() {
    for event in each().into_iter().chain(optional()) {
        let registered = REGISTERED
            .iter()
            .find(|registered| registered.name == event.name());
        let registered = registered.unwrap_or_else(|| panic!("`{}` is registered", event.name()));
        let value = event.value();
        let mut fields = registered.fields.iter().map(|(key, _)| *key);

        assert_eq!(event.level(), registered.level, "{}", event.name());
        for key in value.keys().skip(2) {
            assert!(
                fields.any(|registered| registered == key),
                "`{}` carries `{key}` out of its registered fields, or in another order",
                event.name()
            );
        }
    }
}

/// Each name's lines, together, carry every field its name registers, and no other.
///
/// Scenario: the lines of `each()` and `optional()`: one event of each member of the sum, each
/// failure said again, a bell the door answered 503, and a ready line of a start on Postgres with
/// an issuer and a charter.
///
/// Expected behavior:
/// - for each registered name, the keys its lines carry after `event` and `level`, together and
///   set in the order of its registered fields, are its registered fields: none unwritten, none
///   unregistered.
#[test]
fn each_name_s_lines_carry_every_field_it_registers_and_no_other() {
    let lines: Vec<Event> = each().into_iter().chain(optional()).collect();
    for registered in &REGISTERED {
        let fields: Vec<&str> = registered.fields.iter().map(|(key, _)| *key).collect();
        let mut carried: Vec<String> = Vec::new();
        for event in lines.iter().filter(|event| event.name() == registered.name) {
            for key in event.value().keys().skip(2) {
                if !carried.contains(key) {
                    carried.push(key.clone());
                }
            }
        }
        let mut carried: Vec<&str> = carried.iter().map(String::as_str).collect();
        carried.sort_by_key(|key| fields.iter().position(|field| field == key));

        assert_eq!(carried, fields, "{}", registered.name);
    }
}

/// Every dotted name that a registered text or a setting's text writes in backticks is a name of
/// the log or a setting, so that what `describe` offers next from it, or a reader looks up, names
/// something.
///
/// Scenario: each registered name's meaning and its fields' texts, and each setting's text in the
/// settings' table; and each part of them written in backticks that is lower case, dotted and of
/// letters, digits and `_` alone.
///
/// Expected behavior:
/// - each such part is a name of `Event::NAMES` or the path of a setting of the settings' table.
#[test]
fn every_dotted_name_the_log_s_or_a_setting_s_text_writes_is_an_event_or_a_setting() {
    let dotted = |part: &str| {
        part.contains('.')
            && part.starts_with(|first: char| first.is_ascii_lowercase())
            && !part.ends_with('.')
            && (part.chars()).all(|each| {
                each.is_ascii_lowercase() || each.is_ascii_digit() || each == '.' || each == '_'
            })
    };
    let registered = REGISTERED.iter().flat_map(|registered| {
        let fields = registered.fields.iter().map(|(_, text)| *text);
        std::iter::once(registered.meaning)
            .chain(fields)
            .map(|text| (registered.name, text))
    });
    let settings = SETTINGS.iter().map(|setting| (setting.path, setting.about));
    for (whose, text) in registered.chain(settings) {
        for part in text
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|part| dotted(part))
        {
            assert!(
                Event::NAMES.contains(&part) || SETTINGS.iter().any(|setting| setting.path == part),
                "`{whose}`'s text writes `{part}`, which is neither a name of the log nor a setting"
            );
        }
    }
}
