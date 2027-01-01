// SPDX-License-Identifier: Apache-2.0
//! What a session's acts say they are made under across its starts: what it left unsure goes on
//! under its own new start, a start anew ends what another session left, while a start's
//! answer is lost, the hold its acts say, and once that answer names no incarnation, the one they
//! say.

use std::sync::{Arc, Mutex, PoisonError};

use client::Retry;
use munus_cli::session::SESSION;
use munus_cli::{Call, Plane, Unanswered};
use serde_json::{Value, json};
use wire::{
    Act, ActName, Fact, FactKind, Health, Open, Read, Receipt, Seen, Signal, Signalled, Text,
    Until, Waited,
};

use super::{given, world_of};
use crate::sessions::{Failed, KEY, Place, answered};

/// A session that starts anew goes on with what it left unsure, sent again under the new start,
/// so that munus never refuses it for the start its own session replaced; while the answer of a
/// start anew is lost, which may have replaced it, its acts say no hold; and while that of a start
/// presenting an incarnation is, which changes neither, they say the one they did.
///
/// Scenario: in a place, `munus send agent/once --text status`, whose answer the plane loses;
/// `munus register --role agent --data data`, then `munus again <id>`; `munus register --data data
/// --role once --incarnation 1`, whose answer it loses, and `munus send agent/bo --text status`;
/// then `munus register --data data --role once`, whose answer it loses, and the same send.
///
/// Expected behavior:
/// - the first send was made under `hold-0` at 1, and is sent again, its id the same, under
///   `hold-1`, which the start was answered with, at 1 too;
/// - the second send says `hold-1` at 1, and the last no hold.
#[test]
fn an_act_left_unsure_goes_on_under_its_session_s_new_start() -> Result<(), Failed> {
    let place = Place::new("goes-on")?;
    let tree = place.tree(&[])?;

    let sent = answered(&tree, &["send", "agent/once", "--text", "status"])?;
    let id = (sent["error"]["details"]["id"].as_str()).ok_or("an id")?;
    answered(&tree, &["register", "--role", "agent", "--data", "data"])?;
    let again = answered(&tree, &["again", id])?;
    let status = ["send", "agent/bo", "--text", "status"];
    let rejoin = [
        "register",
        "--data",
        "data",
        "--role",
        "once",
        "--incarnation",
        "1",
    ];
    answered(&tree, &rejoin)?;
    answered(&tree, &status)?;
    answered(&tree, &["register", "--data", "data", "--role", "once"])?;
    answered(&tree, &status)?;

    let under = |hold: &str| json!({ "hold": hold, "incarnation": "1" });
    let given = given(&place)?;
    assert_eq!(given[0]["under"], under("hold-0"));
    let retried: Value = serde_json::from_str(&place.plane.again()[0])?;
    let ids = (&retried["id"], &again["result"]["id"]);
    assert_eq!(ids, (&json!(id), &json!(id)));
    assert_eq!(retried["under"], under("hold-1"));
    let sends: Vec<&Value> = (given.iter()).filter(|act| act["act"] == "send").collect();
    assert_eq!(sends[1]["under"], under("hold-1"));
    assert_eq!(sends.last().ok_or("a send")?.get("under"), None);
    Ok(())
}

/// A start anew ends what another session at its key, named by `MUNUS_SESSION`, left unsure: it
/// keeps none of it, since what landed is recorded and the rest, made under the start this one
/// replaced, would be refused.
///
/// Scenario: at the key `ana`, a session named `a` starts, and its `munus send agent/once --text
/// status` loses its answer; a session named `b` starts anew at the same key, then runs `munus
/// again <id>`.
///
/// Expected behavior:
/// - the file keeps no act;
/// - `again` is refused `nothing_to_send_again`, and sends nothing.
#[test]
fn a_start_anew_ends_what_another_session_left_unsure() -> Result<(), Failed> {
    let place = Place::new("another-s")?;
    let (a, b) = (
        place.tree(&[(SESSION, Some("a"))])?,
        place.tree(&[(SESSION, Some("b"))])?,
    );

    answered(&a, &["register", "--role", "agent", "--data", "data"])?;
    let sent = answered(&a, &["send", "agent/once", "--text", "status"])?;
    let id = (sent["error"]["details"]["id"].as_str()).ok_or("an id")?;
    answered(&b, &["register", "--role", "agent", "--data", "data"])?;
    let again = answered(&b, &["again", id])?;

    let kept = place.kept(KEY)?.ok_or("a session")?;
    assert!(kept.unsure.is_empty(), "{:?}", kept.unsure);
    assert_eq!(again["error"]["reason"], "nothing_to_send_again", "{again}");
    assert_eq!(place.plane.again(), Vec::<String>::new());
    Ok(())
}

/// A plane that loses the answer of each take, then answers it, sent again, with the hold it
/// names and no incarnation, as munus answers a retry once a newer start has replaced it; and
/// that answers every other act, and keeps it.
struct Replaced {
    /// The hold each take sent again is answered with.
    hold: &'static str,
    /// What each act it answered says it is made under.
    under: Arc<Mutex<Vec<Value>>>,
}

impl Plane for Replaced {
    fn act(&self, _: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        if act.act == Open::Known(ActName::Take) {
            return Err(Unanswered::Unsure);
        }
        (self.under.lock().unwrap_or_else(PoisonError::into_inner)).push(json!(act.under));
        Receipt::new(act).map_err(|said| Unanswered::Fault(said.to_string()))
    }

    fn again(&self, _: &Call<'_>, retry: &Retry) -> Result<Receipt, Unanswered> {
        let fault = |said: String| Unanswered::Fault(said);
        let act: Act =
            serde_json::from_str(retry.body()).map_err(|said| fault(said.to_string()))?;
        let mut receipt = Receipt::new(&act).map_err(|said| fault(said.to_string()))?;
        let hold = Text::new(self.hold).map_err(|said| fault(said.to_string()))?;
        receipt.opened.push(Fact::new(FactKind::Hold, hold));
        Ok(receipt)
    }

    fn signal(&self, _: &Call<'_>, _: &Signal) -> Result<Signalled, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn read(&self, _: &Call<'_>, _: &Read) -> Result<Seen, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn wait(&self, _: &Call<'_>, _: &Read, _: (u16, Until)) -> Result<Waited, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn ready(&self, _: &Call<'_>) -> Result<(), Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn health(&self, _: &Call<'_>) -> Result<Health, Unanswered> {
        Err(Unanswered::Unreached)
    }
}

/// How a session settles a start whose answer was lost.
#[derive(Clone, Copy)]
enum Settles {
    /// By `munus again <id>`.
    Again,
    /// By the same `munus register` line.
    SameLine,
}

/// Runs the start `line`, whose answer is lost, in a place whose session `ana` holds `hold-0` at
/// incarnation 1; settles it as `settles` says, answered with `hold` and no incarnation; and
/// returns what a send of the session then says it is made under.
fn under_once_settled(
    hold: &'static str,
    line: &[&str],
    settles: Settles,
) -> Result<Value, Failed> {
    let place = Place::new("replaced")?;
    let under = Arc::new(Mutex::new(Vec::new()));
    let answering = Replaced {
        hold,
        under: Arc::clone(&under),
    };
    let tree = munus_cli::tree_in(world_of(&place, answering))?;

    let lost = answered(&tree, line)?;
    let id = (lost.pointer("/error/details/id").and_then(Value::as_str)).ok_or("an id")?;
    let again = ["again", id];
    let settled = answered(
        &tree,
        match settles {
            Settles::Again => &again,
            Settles::SameLine => line,
        },
    )?;
    answered(&tree, &["send", "agent/bo", "--text", "status"])?;

    assert_eq!(settled.get("ok"), Some(&json!(true)), "{settled}");
    let said = under.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(said.last().ok_or("a send")?.clone())
}

/// A session whose start anew is settled by an answer that names no incarnation, since a newer
/// start replaced it, keeps the incarnation it had of that hold, so that its acts are refused once
/// another start has replaced it.
///
/// Scenario: in a place whose session `ana` holds `hold-0` at incarnation 1, `munus register
/// --role agent --data data`, whose answer is lost; then `munus again <id>`, or that line again,
/// answered with `hold-0` and no incarnation; then `munus send agent/bo --text status`.
///
/// Expected behavior:
/// - settled either way, the send says `hold-0` at 1.
#[test]
fn a_start_replaced_before_it_was_settled_keeps_the_incarnation_it_had() -> Result<(), Failed> {
    let line = ["register", "--role", "agent", "--data", "data"];

    let by_again = under_once_settled("hold-0", &line, Settles::Again)?;
    let by_its_line = under_once_settled("hold-0", &line, Settles::SameLine)?;

    let had = json!({ "hold": "hold-0", "incarnation": "1" });
    assert_eq!((&by_again, &by_its_line), (&had, &had));
    Ok(())
}

/// A session whose start is settled by an answer that names no incarnation says none of a hold it
/// was told none of: another hold, or one of another space or of another server, whose holds are
/// numbered apart.
///
/// Scenario: in a place whose session `ana` holds `hold-0` of one space at incarnation 1, `munus
/// register --role agent --data data`, whose answer is lost, then `munus again <id>`, answered with
/// `hold-1` and no incarnation, then `munus send agent/bo --text status`; and the same with `--space
/// other`, and with `--port 7118`, each answered with `hold-0`.
///
/// Expected behavior:
/// - the sends say `hold-1`, then `hold-0` twice, each with no incarnation.
#[test]
fn a_start_settled_at_another_hold_space_or_server_says_no_incarnation() -> Result<(), Failed> {
    let line = ["register", "--role", "agent", "--data", "data"];
    let in_another = [line.as_slice(), &["--space", "other"]].concat();
    let at_another = [line.as_slice(), &["--port", "7118"]].concat();

    let another_hold = under_once_settled("hold-1", &line, Settles::Again)?;
    let another_space = under_once_settled("hold-0", &in_another, Settles::Again)?;
    let another_server = under_once_settled("hold-0", &at_another, Settles::Again)?;

    assert_eq!(another_hold, json!({ "hold": "hold-1" }));
    assert_eq!(another_space, json!({ "hold": "hold-0" }));
    assert_eq!(another_server, json!({ "hold": "hold-0" }));
    Ok(())
}
