// SPDX-License-Identifier: Apache-2.0
//! An event as a value and as its line: its name under `event`, its level under `level`, then its
//! fields, in their order, written as the wire writes an output's result.

use serde_json::{Map, Value, json};
use wire::{Outcome, Output, Text};

use super::{Event, UNREAD};
use crate::Error;
use crate::serve::PATH;
use crate::serve::settings::Issuer;

impl Event {
    /// Returns the event as a value: its name under `event`, its level under `level`, then its
    /// fields, in their order.
    #[must_use]
    pub fn value(&self) -> Map<String, Value> {
        let mut value = Map::new();
        value.insert("event".to_owned(), json!(self.name()));
        value.insert("level".to_owned(), json!(self.level().name()));
        match self {
            Self::Ready(ready) => ready.fields(&mut value),
            Self::RestoreRecorded(recorded) => recorded.fields(&mut value),
            Self::CharterApplied(applied) => {
                value.insert("role".to_owned(), json!(applied.role));
                value.insert("change".to_owned(), json!(applied.change.name()));
                value.insert("id".to_owned(), json!(applied.id));
            }
            Self::CharterExtra(role) => {
                value.insert("role".to_owned(), json!(role));
            }
            Self::LimitApplied(applied) => {
                value.insert("limit".to_owned(), json!(applied.limit.line));
                value.insert("value".to_owned(), json!(applied.limit.value));
                value.insert("change".to_owned(), json!(applied.change.name()));
                value.insert("id".to_owned(), json!(applied.id));
            }
            Self::LimitExtra(limit) => {
                value.insert("limit".to_owned(), json!(limit.line));
                value.insert("value".to_owned(), json!(limit.value));
            }
            Self::LimitsUnread(cause) => {
                value.insert("cause".to_owned(), json!(cause));
                value.insert("note".to_owned(), json!(UNREAD));
            }
            Self::IssuerUnchecked(prefix) => {
                value.insert("prefix".to_owned(), json!(prefix));
                value.insert("unchecked".to_owned(), json!(Issuer::UNCHECKED));
            }
            Self::CourierFailed(failed)
            | Self::CourierHeld(failed)
            | Self::FollowerFailed(failed)
            | Self::TellerFailed(failed)
            | Self::BellRefused(failed)
            | Self::WakeRefused(failed)
            | Self::CallFailed(failed)
            | Self::CallerUnseated(failed) => failed.fields("space", &mut value),
            Self::BellUnanswered(unanswered) => unanswered.fields(&mut value),
            Self::ActLanded(landed) => landed.fields(&mut value),
            Self::ActRefused(refused) => refused.fields(&mut value),
            Self::TaskEnded(ended) => ended.fields(&mut value),
            Self::Dropped(lines) => {
                value.insert("lines".to_owned(), json!(lines.to_string()));
            }
            Self::Stopped(why) | Self::FrontStopped(why) => {
                value.insert("why".to_owned(), json!(why.name()));
            }
            Self::FrontReady(ready) => ready.fields(&mut value),
            Self::FrontFailed(failed) => failed.fields("seat", &mut value),
            Self::FrontThrough(through) => through.fields(&mut value),
        }
        value
    }

    /// Returns the event's line, without its end: its value in the wire's written form, as the
    /// wire writes an output's result.
    ///
    /// # Errors
    ///
    /// [`Error::Json`] when the wire does not write the value, a fault of the program.
    pub fn line(&self) -> Result<String, Error> {
        let value = Value::Object(self.value());
        let carrier = Output::new(
            Text::new(PATH)?,
            Outcome::Result {
                args: Map::new(),
                result: value,
            },
            Vec::new(),
        )?;
        let line = carrier.line()?;
        let before = format!(r#"{{"ok":true,"command":"{PATH}","args":{{}},"result":"#);
        line.strip_prefix(&before)
            .and_then(|rest| rest.strip_suffix(r#","next_actions":[]}"#))
            .map(str::to_owned)
            .ok_or(Error::Json)
    }
}
