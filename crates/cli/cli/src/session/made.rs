// SPDX-License-Identifier: Apache-2.0
//! What each act leaf makes of its arguments: its act, of the wire's form (`ACT_FORMS`), made as
//! the session's seat, `send` as another where `--as` states it; a `send` names the session's open
//! turn unless it says `--turn none`, and a plan's states when it expires; an `apply` names its
//! plan by its digest alone.

use serde_json::{Map, Value, json};
use wire::{Act, ActName, Content, MadeAs, Refusal, Text};

use super::Stopped;
use super::file::Session;
use crate::World;

/// `send`'s template.
pub(super) const SEND: &str = "munus send [<to>…] [--to-file <to_file>] --text <text> [--about <about>] [--reply-by <reply_by>] [--joins] [--thread <thread>] [--context <context>] [--within <within>] [--deadline <deadline>] [--plan [--expires-in <expires_in>]] [--turn <turn>] [--parent <parent>] [--wake] [--as <as>]";

/// `apply`'s template.
pub(super) const APPLY: &str = "munus apply <plan>";

/// How long a plan waits to be applied, in seconds, where `--expires-in` gives no time: an hour.
pub(super) const EXPIRES_IN: u64 = 60 * 60;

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

/// Returns whether `args` of a `send` state together what no one send says, which the plane would
/// read in no form: two ends of its task; a task it is about and the message whose thread it is in,
/// each of which says what it is about; a name for its conversation beside either, whose thread it
/// is in; a time to reply by, or that it may only join, with no task it is about; an end of a task,
/// or the parent it is made under, on a send that may only join one, and opens none; and an expiry
/// on a send that is no plan, which waits for nothing.
fn at_odds(args: &Map<String, Value>) -> bool {
    let given = |name: &str| {
        (args.get(name)).is_some_and(|value| !matches!(value, Value::Null | Value::Bool(false)))
    };
    let (task, thread) = (given("about"), given("thread"));
    let (within, deadline) = (given("within"), given("deadline"));
    (within && deadline)
        || (task && thread)
        || (given("context") && (task || thread))
        || ((given("joins") || given("reply_by")) && !task)
        || (given("joins") && (within || deadline || given("parent")))
        || (given("expires_in") && !given("plan"))
}

/// Makes a `send`: the seat it is to, or the list of the addresses it is to, then what it is about, the name of its conversation, its
/// deadline, when it expires and that it is a plan, where `--plan` makes it one, that it may only
/// join, the task it is for, its parent (§10), the time to reply by and its turn, each where it states one, in
/// the order of their names, carrying its text, and asking for a wake at the seat where `--wake` is given (§8.4, rule 7);
/// made as `--as` states, else as the session's seat. The wire's deadline and expiry are
/// instants of the ledger's time, so `--within` and `--expires-in` are counted from the world's
/// clock, a plan's [`EXPIRES_IN`] where it gives none: on one machine the session's clock is the
/// server's, and a server on a held clock, a test's, takes `--deadline`.
pub(super) fn send(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    world: &World,
) -> Result<Act, Stopped> {
    if at_odds(args) {
        let usage = Text::new(SEND)?;
        return Err(Stopped::Refused(Box::new(Refusal::invalid_usage(&usage))));
    }
    let number = |name: &str| args.get(name).and_then(Value::as_u64);
    let mut declared: Vec<Value> = args.get("to").cloned().into_iter().collect();
    for (option, kind) in [("about", "task"), ("thread", "message")] {
        declared.extend(text(args, option).map(|id| json!(["about", [kind, id]])));
    }
    declared.extend(pair(args, "context"));
    let within = number("within").map(|within| world.seconds().saturating_add(within));
    if let Some(deadline) = within.or_else(|| number("deadline")) {
        declared.push(json!(["deadline", deadline.to_string()]));
    }
    let plan = args.get("plan").and_then(Value::as_bool) == Some(true);
    if plan {
        let expires_in = number("expires_in").unwrap_or(EXPIRES_IN);
        let expires = world.seconds().saturating_add(expires_in);
        declared.push(json!(["expires", expires.to_string()]));
    }
    if args.get("joins").and_then(Value::as_bool) == Some(true) {
        declared.push(json!(["joins", true]));
    }
    declared.extend(text(args, "parent").map(|id| json!(["parent", ["task", id]])));
    if plan {
        declared.push(json!(["plan", true]));
    }
    if let Some(reply_by) = number("reply_by") {
        declared.push(json!(["reply_by", reply_by.to_string()]));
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

/// Makes an `apply`: the pair `plan` alone, the digest of a plan of the seat's own, with no content,
/// since what it sends is what its plan holds (§5).
pub(super) fn apply(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    let declared = pair(args, "plan").into_iter().collect();
    made(session, ActName::Apply, id, declared, None)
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

/// Makes an `assign` of a task, a redrive: the pair `task` alone, made as the session's seat.
pub(super) fn redrive(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    on_task(session, args, id, ActName::Assign)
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
