// SPDX-License-Identifier: Apache-2.0
//! The front's waits on a task as the proxy hears them: each told, and the one for a task's end
//! that the test has run out passed on with no time to hold, so that munus itself answers it
//! `not_ended` at once, as it answers one whose minutes passed.

use serde_json::Value;

use super::{Heard, Switched, Switches};

/// Tells `heard` of the wait on a task that `request` makes, where it makes one: `wait` and the
/// position it waits past, or `end` and the task whose end it waits for. Returns the request as it
/// is passed on: one for an end with no seconds to hold, where `switched` has the next run out.
pub(super) fn waited(request: String, heard: &Heard, switched: &Switches) -> String {
    let line = request.lines().next().unwrap_or_default();
    if !line.contains("/waits?") {
        return request;
    }
    let tell = |name: &str, told: &str| {
        let mut heard = heard.lock().unwrap();
        heard.push((name.to_owned(), told.to_owned()));
    };
    if let Some((_, rest)) = line.split_once("position=") {
        tell("wait", rest.split([' ', '&']).next().unwrap_or_default());
        return request;
    }
    let body = request.split("\r\n\r\n").nth(1).unwrap_or_default();
    let read: Value = serde_json::from_str(body).unwrap_or_default();
    let Some(task) = read["of"]["task"].as_str() else {
        return request;
    };
    let mut each = switched.lock().unwrap();
    let runs_out = each.get("end") == Some(&Switched::RunOut);
    if runs_out {
        each.remove("end");
    }
    tell("end", task);
    match request.split_once("seconds=") {
        Some((before, after)) if runs_out => {
            let after = after.trim_start_matches(|digit: char| digit.is_ascii_digit());
            format!("{before}seconds=0{after}")
        }
        _ => request,
    }
}

/// Returns whether `request` is a wait on a seat.
pub(super) fn on_seat(request: &str) -> bool {
    request.contains("/waits?") && request.contains(r#""of":{"seat":"#)
}
