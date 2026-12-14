// SPDX-License-Identifier: Apache-2.0
//! What each act leaf makes of its arguments: its act, of the wire's form (`ACT_FORMS`), made as
//! the session's seat, `send` as another where `--as` states it; a `send` names the session's open
//! turn unless it says `--turn none`.

use serde_json::{Map, Value, json};
use wire::{Act, ActName, Content, MadeAs, Refusal, Text};

use super::Stopped;
use super::file::Session;
use crate::World;

/// `send`'s template.
pub(super) const SEND: &str = "munus send <to> --text <text> [--within <within>] [--deadline <deadline>] [--turn <turn>] [--wake] [--as <as>]";

/// Returns the text of the argument `name`, where it is given.
fn text(args: &Map<String, Value>, name: &str) -> Option<String> {
    args.get(name).and_then(Value::as_str).map(str::to_owned)
}

/// Returns the pair of `name` and the argument `name`'s value, as `declared` names it.
fn pair(args: &Map<String, Value>, name: &str) -> Option<Value> {
    text(args, name).map(|value| json!([name, value]))
}

/// Returns the act `name` under `id`, made as the session's seat, stating `declared`, with the
/// content `content` where it carries one.
fn made(
    session: &Session,
    name: ActName,
    id: Text,
    declared: Vec<Value>,
    content: Option<String>,
) -> Result<Act, Stopped> {
    let mut act = Act::new(id, name, MadeAs::Seat(Text::new(&session.seat)?));
    act.declared = declared;
    act.content = content.map(|content| Content::new(Value::from(content)));
    Ok(act)
}

/// Makes a `send`: the seat it is to, then its deadline and its turn, each where it states one,
/// carrying its text, and asking for a wake at the seat where `--wake` is given (§8.4, rule 7);
/// made as `--as` states, else as the session's seat. The wire's deadline is an
/// instant of the ledger's time, so `--within` is counted from the world's clock: on one machine
/// the session's clock is the server's, and a server on a held clock, a test's, takes
/// `--deadline`.
pub(super) fn send(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    world: &World,
) -> Result<Act, Stopped> {
    let mut declared: Vec<Value> = text(args, "to").map(Value::from).into_iter().collect();
    let deadline = match (
        args.get("within").and_then(Value::as_u64),
        args.get("deadline").and_then(Value::as_u64),
    ) {
        (Some(_), Some(_)) => {
            let usage = Text::new(SEND)?;
            return Err(Stopped::Refused(Box::new(Refusal::invalid_usage(&usage))));
        }
        (Some(within), None) => Some(world.seconds().saturating_add(within)),
        (None, deadline) => deadline,
    };
    if let Some(deadline) = deadline {
        declared.push(json!(["deadline", deadline.to_string()]));
    }
    match (text(args, "turn"), &session.open) {
        (Some(none), _) => declared.push(json!(["turn", none])),
        (None, Some(open)) => declared.push(json!(["turn", open])),
        (None, None) => {}
    }
    let mut act = made(session, ActName::Send, id, declared, text(args, "text"))?;
    act.wake = args.get("wake").and_then(Value::as_bool).unwrap_or(false);
    act.made_as = match text(args, "as").as_deref() {
        Some(MadeAs::OWNER) => MadeAs::Owner,
        Some(seat) => MadeAs::Seat(Text::new(seat)?),
        None => act.made_as,
    };
    Ok(act)
}

/// Makes an `answer`: the pair `task` alone, carrying its text.
pub(super) fn answer(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    let declared = pair(args, "task").into_iter().collect();
    made(session, ActName::Answer, id, declared, text(args, "text"))
}

/// Makes a `report`: `completion` where it is one, then the pair `task`.
pub(super) fn report(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    let complete = args.get("complete").and_then(Value::as_bool) == Some(true);
    let declared = (complete.then(|| json!("completion")).into_iter())
        .chain(pair(args, "task"))
        .collect();
    made(session, ActName::Report, id, declared, None)
}

/// Makes a `refuse`: the pair `reason` where it gives one, then the pair `task`.
pub(super) fn refuse(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    let declared = pair(args, "reason")
        .into_iter()
        .chain(pair(args, "task"))
        .collect();
    made(session, ActName::Refuse, id, declared, None)
}

/// Makes a `release`: the pair `task` alone.
pub(super) fn release(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    on_task(session, args, id, ActName::Release)
}

/// Makes a `cancel`: the pair `task` alone.
pub(super) fn cancel(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    on_task(session, args, id, ActName::Cancel)
}

/// Makes a `take` of a task: the pair `task` alone.
pub(super) fn take(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    on_task(session, args, id, ActName::Take)
}

/// Makes the act `name` that states the pair `task` alone, and carries no content.
fn on_task(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    name: ActName,
) -> Result<Act, Stopped> {
    let declared = pair(args, "task").into_iter().collect();
    made(session, name, id, declared, None)
}
