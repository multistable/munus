// SPDX-License-Identifier: Apache-2.0
//! The owner's limit as a `rule` states it: the pair `limit`, a list of pairs of a line of §6.7
//! and its value, read by the wire's one list of the lines an owner sets and their forms.

use kernel::acts::Stated;
use kernel::acts::rule::{Limited, Rule};
use kernel::shape::ledger::{Name, Time};
use kernel::shape::rules::{Bound, Line, Share};
use serde_json::Value;
use wire::LineValue;

use super::Said;
use crate::machine::Failed;

/// Reads a `rule` that sets lines of §6.7, the owner's limit: each pair of a line's name and its
/// value, in the order the owner gives them (§6.7). A line an owner may set, [`wire::LINES`], is
/// read at its value, in its form; a line §6.7 names that nothing enforces yet is stopped, in
/// [`wire::UNENFORCED`]'s words; any other name reaches the kernel as one read for no line, which
/// it refuses `undeclared` with the nearest names.
pub(super) fn limit(said: &Said<'_>, lines: &Value) -> Result<Stated, Failed> {
    let Value::Array(lines) = lines else {
        return Err(said.unread());
    };
    let mut limited = Vec::with_capacity(lines.len());
    for line in lines {
        let [Value::String(name), Value::String(value)] = (line.as_array())
            .map(Vec::as_slice)
            .ok_or_else(|| said.unread())?
        else {
            return Err(said.unread());
        };
        limited.push(limited_line(name, value)?);
    }
    if limited.is_empty() {
        return Err(said.unread());
    }
    Ok(Stated::Rule(Rule::Limit { lines: limited }))
}

/// Returns the line `name` set at `value`, as the kernel takes it, as [`limit`] reads it.
fn limited_line(name: &str, value: &str) -> Result<Limited, Failed> {
    if wire::UNENFORCED_LINES.contains(&name) {
        return Err(Failed::NotBuilt(format!(
            "`{name}` is {}",
            wire::UNENFORCED
        )));
    }
    let Some(form) = wire::line_form(name) else {
        return Ok(Limited::Unread(Name(name.to_owned())));
    };
    let bound = (LineValue::read(value))
        .filter(|read| read.form() == form)
        .and_then(bound);
    let Some(bound) = bound else {
        return Err(Failed::NotBuilt(format!(
            "`{name}` takes {}, which `{value}` is not",
            form.words()
        )));
    };
    Ok(Limited::Line {
        name: Name(name.to_owned()),
        line: Line { bound },
    })
}

/// Returns the kernel's bound of a line's value as the wire reads it.
pub(crate) fn bound(value: LineValue) -> Option<Bound> {
    Some(match value {
        LineValue::Count(count) => Bound::Count(count),
        LineValue::PerWindow { count, window } => Bound::PerWindow {
            count,
            window: Time(window),
        },
        LineValue::Length(seconds) => Bound::Length(Time(seconds)),
        LineValue::Share { parts, of } => Bound::Share(Share::new(parts, of)?),
    })
}
