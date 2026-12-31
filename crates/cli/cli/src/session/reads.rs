// SPDX-License-Identifier: Apache-2.0
//! The leaves that write nothing a retry keeps: `cursor`, the signal that reports what the session
//! showed its agent, a task or its seat's news (`reads/cursor.rs`);
//! `card`, the signal that says what the session's address is for (`reads/card.rs`); `read`, of a
//! task, a message, the session's seat, its head or its news, whose read leads to the first item's
//! and last to the cursor for them all (`reads/news.rs`), an address's card, a gated act, a plan's
//! read offering its apply while it waits (`reads/gated.rs`), or the door of the session's own
//! registration, made as the session's
//! seat or, with `--as owner`, as the scope's owner; and `wait`, a read the server holds until what it names
//! has ended, or, for `seat`, until a task waits at the session's seat, or its seconds have passed,
//! then a read of the answer that ended it (`reads/said.rs`); a wait on a message leads with the
//! counts of what it names (`reads/counts.rs`). A read of the seat, its head or its news, and a
//! wait, print a page of each list (`reads/paged.rs`).
//! Each is the same answer when run again, so its literal retry is the line.

mod card;
mod counts;
mod cursor;
mod gated;
pub(super) mod news;
mod paged;
mod said;

use std::cell::OnceCell;
use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, MadeAs, NextAction, Path, Read, Reason, Refusal, Text, Thing, Until};

use super::act::{Through, called, calling, credential, through};
use super::acts::{RELAYED, WORLDLY, address};
use super::file::Session;
use super::{Stopped, ran};
use crate::bound::ARGUMENT;
use crate::{Call, Command, Error, Ran, Tree, World, shell};

/// The seconds a wait holds where the line gives none.
const WAIT: u16 = 60;

/// The most seconds a wait holds.
const LONGEST: u16 = 300;

/// The time a leaf that reads allows, in seconds: the client's deadline and an answer's.
const READS: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// The time `wait` allows, in seconds: its longest hold, and 15 more; and the read of the answer
/// that may follow it.
const WAITS: NonZeroU32 = match NonZeroU32::new(LONGEST as u32 + 15 + READS.get()) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaves `cursor`, `card`, `read` and `wait`.
///
/// # Errors
///
/// [`Error`] when a declaration is one that the wire refuses, a fault of the program.
pub(crate) fn commands() -> Result<Vec<Command>, Error> {
    Ok(vec![cursor::command()?, card::command()?, read()?, wait()?])
}

/// Returns the schema of a text option or word, what it is.
fn text(what: &str) -> Value {
    json!({ "description": what, "type": "string", "minLength": 1, "maxLength": ARGUMENT })
}

/// Returns the leaf `path`, whose effect is `effect` and which `summary` says, of `template`, its options `properties`, its
/// result `result`, its examples, the lines that provoke its own reasons, the reasons only a
/// server relays about it beside [`RELAYED`], and how it reads its words and runs.
#[expect(
    clippy::too_many_arguments,
    reason = "a leaf's declaration is these parts, each named where the leaf is"
)]
fn declared(
    (path, effect): (&str, Effect),
    summary: &str,
    template: &str,
    (properties, required): (Value, &[&str]),
    (result, timeout): (Map<String, Value>, NonZeroU32),
    examples: &[&str],
    refusing: &[(Reason, &str)],
    relayed: &[Reason],
    (resolve, run): (crate::Resolve, crate::Run),
) -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(path)?,
        Text::new(summary)?,
        Text::new(template)?,
        effect,
        timeout,
    );
    leaf.declare(serde_json::from_value(json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    }))?)?;
    leaf.result = Some(result);
    for example in examples {
        leaf.examples.push(Text::new(example)?);
    }
    let unprovoked: Vec<Reason> = (WORLDLY.iter().chain(&RELAYED).chain(relayed))
        .copied()
        .collect();
    Command::listing_unprovoked(leaf, resolve, run, refusing, &unprovoked)
}

/// Returns the leaf `read`.
fn read() -> Result<Command, Error> {
    let properties = json!({
        "thing": { "description": "What is read: a task, a message and what it says, the session's seat, its head, its news, what came back to it and is not yet reported as shown with `munus cursor --news`, a hold its principal holds, whose incarnation a replica presents to join it, an address's card, what it says it is for, a gated act of the seat's own, a plan among them, and what it holds, or the door of the session's own registration, what waits behind it and when it is next tried.", "enum": ["task", "message", "seat", "head", "news", "hold", "card", "gated", "door"] },
        "id": text("The task's id, for a read of a task; the message's, the hold's or the gated act's, for a read of one, as the plane names it; the address, `<role>/<key>`, for a read of its card; the registration's id, for a read of its door: the `hold` that `munus register` answers, and the `registration` that the server's log line `bell.unanswered` names."),
        "as": { "description": "`owner`, for a read made as the scope's owner.", "enum": ["owner"] },
        "after": paged::schema("for a read of the seat, its head or its news, each of whose lists is printed at most 100 items at a time")
    });
    declared(
        ("read", Effect::Read),
        "Reads a task, a message and what it says, the seat, its head, its news, a hold it holds, an address's card, a gated act or its door; `--as owner`, as the scope's owner.",
        "munus read <thing> [<id>] [--as <as>] [--after <after>]",
        (properties, &["thing"]),
        (serde_json::from_str(wire::SEEN_SCHEMA)?, READS),
        &[
            "munus read task task-1",
            "munus read message message-2",
            "munus read seat",
            "munus read head",
            "munus read news",
            "munus read hold hold-1",
            "munus read card agent/bo",
            "munus read gated gated-act-1",
            "munus read door hold-1",
        ],
        &[
            (Reason::Unavailable, "munus read task task-lost"),
            (Reason::NotRunning, "munus read task task-gone"),
            (Reason::InvalidUsage, "munus read seat task-1"),
            (Reason::InvalidValue, "munus read seat --as agent"),
            (Reason::UnknownOption, "munus read seat --text ready"),
        ],
        &[Reason::Malformed],
        (thing_words, run_read),
    )
}

/// Returns the leaf `wait`.
fn wait() -> Result<Command, Error> {
    let properties = json!({
        "id": text("What is waited on, by its id: a task, or a message that opened tasks, whose tasks are waited on, as a send's receipt names either in `opened`; or `seat`, the session's seat, waited on until a task waits there for a holder, answered `waiting`."),
        "seconds": { "description": "How long the server holds the wait.", "type": "integer", "minimum": 0, "maximum": LONGEST, "default": WAIT },
        "until": { "description": "What it waits for: `ended`, the task's end, or `asked`, its end or a question open on it, whoever asked it, answered `asked`. A wait on `seat` takes none, and is refused one.", "enum": ["ended", "asked"], "default": "ended" },
        "after": paged::schema("for a wait on a message, whose tasks are printed at most 100 at a time")
    });
    declared(
        ("wait", Effect::Read),
        "Waits until a task, or each a message opened, ends, or asks with `--until asked`, or one waits at `seat`, or 60 seconds pass; one answered task prints its answer.",
        "munus wait <id> [--seconds <seconds>] [--until <until>] [--after <after>]",
        (properties, &["id"]),
        (waited()?, WAITS),
        &[
            "munus wait task-1",
            "munus wait task-1 --seconds 0",
            "munus wait task-1 --until asked",
            "munus wait seat --seconds 300",
        ],
        &[
            (Reason::Unavailable, "munus wait task-lost"),
            (Reason::NotRunning, "munus wait task-gone"),
            (Reason::InvalidValue, "munus wait task-1 --seconds 301"),
            (Reason::InvalidUsage, "munus wait task-1 task-2"),
            (Reason::UnknownOption, "munus wait task-1 --text ready"),
        ],
        &[Reason::Busy, Reason::Malformed, Reason::NothingToWaitOn],
        (super::again::id_word, run_wait),
    )
}

/// Reads at most one word after the path, as the task.
pub(super) fn at_most_a_task(
    leaf: &Leaf,
    words: &[&str],
) -> Result<Map<String, Value>, Box<Refusal>> {
    if words.is_empty() {
        return Ok(Map::new());
    }
    task_word(leaf, words)
}

/// Reads exactly one word after the path, as the task.
pub(super) fn task_word(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    match words {
        [task] => Ok(Map::from_iter([("task".to_owned(), Value::from(*task))])),
        _ => Err(Box::new(Refusal::invalid_usage(&leaf.template))),
    }
}

/// Reads what `read` reads: `task <id>`, `message <id>`, `hold <id>`, `card <seat>`, `gated <id>`,
/// `door <registration>`, `seat`, `head` or `news`.
fn thing_words(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    let thing = |thing: &str| ("thing".to_owned(), Value::from(thing));
    match words {
        [
            one @ ("task" | "message" | "hold" | "card" | "gated" | "door"),
            id,
        ] => Ok(Map::from_iter([
            thing(one),
            ("id".to_owned(), Value::from(*id)),
        ])),
        [one @ ("seat" | "head" | "news")] => Ok(Map::from_iter([thing(one)])),
        _ => Err(Box::new(Refusal::invalid_usage(&leaf.template))),
    }
}

/// Makes the call `ask` makes as the session at the world's key, and returns its answer; made
/// once more where a served munus did not take the credential, got again.
fn answered(
    world: &World,
    args: &Map<String, Value>,
    ask: impl Fn(&World, &Session, &Map<String, Value>, &Call<'_>) -> Result<Value, crate::Unanswered>,
) -> Result<Value, Stopped> {
    let Through {
        sessions, session, ..
    } = through(world)?;
    let credential = credential(world, &sessions, &session)?;
    let came = calling(world, &session, &credential, |call| {
        ask(world, &session, args, call)
    })?;
    called(&session.server, came)
}

/// Returns the text of the argument `name`.
fn arg(args: &Map<String, Value>, name: &str) -> String {
    args.get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Runs `read`, refusing a card's id that is no address `<role>/<key>` before any call, as `send`
/// refuses one ([`address`]). A task that an answer ended is followed by the read of that
/// message, which the scope's owner is not shown; a task that the session's seat sent, by the
/// wait on the message it copies ([`said::sent`]); a plan that waits, by its apply
/// ([`gated::applies`]); a seat where work waits, by the pull of it ([`pulls`]); a seat's news, by
/// the read of its first item ([`news::first`]); a page that was cut, by the next, whoever reads it
/// ([`paged::read_on`]); and, after it, the seat's news by the cursor for the last item printed
/// ([`news::shown`]), and the seat, but where it is `nothing` to its own session, by the read of its
/// news ([`news::waits`]). A read of the session's own seat, its head or its news that shows it
/// `nothing` is followed by the start alone ([`super::start_again`]).
fn run_read(tree: &Tree, args: Map<String, Value>) -> Ran {
    if arg(&args, "thing") == "card"
        && let Err(odd) = address("<id>", &arg(&args, "id"))
    {
        return ran("read", args, Err(odd), Vec::new());
    }
    let reader = OnceCell::new();
    let came = answered(tree.world(), &args, |world, session, args, call| {
        let _ = reader.set(session.seat.clone());
        seen(world, session, args, call)
    });
    let mut next = Vec::new();
    if let Ok(seen) = &came {
        let own = arg(&args, "as") != MadeAs::OWNER;
        if own {
            next.extend(said::following(seen.pointer("/task/answer"))?);
            next.extend(said::sent(seen.get("task"), reader.get())?);
            next.extend(gated::applies(seen.get("gated"))?);
            next.extend(news::first(seen.get("news"))?);
        }
        next.extend(pulls(seen)?);
        next.extend(paged::read_on(&args, seen)?);
        if own {
            next.extend(news::shown(seen.get("news"))?);
        }
        let thing = arg(&args, "thing");
        if own && seen.get("nothing").is_some() && matches!(&*thing, "seat" | "head" | "news") {
            next.push(super::start_again()?);
        } else if thing == "seat" {
            next.push(news::waits()?);
        }
    }
    ran("read", args, came, next)
}

/// Returns the pull of the work that `seen`, the answer to a read, shows waiting at the session's
/// seat; none where nothing waits, or where it is no read of the seat. A task that the session took
/// before and gave back waits there too, and a pull passes it over, so the words say so.
fn pulls(seen: &Value) -> Result<Option<NextAction>, Error> {
    let waiting = seen.pointer("/seat/waiting").and_then(Value::as_array);
    (waiting.filter(|waiting| !waiting.is_empty()))
        .map(|_| {
            Ok(NextAction::new(
                Text::new(&shell::line(["pull"]))?,
                Text::new(
                    "Take each task that waits at the seat, and show each with what it says; one that this session took before is passed over, unless `munus take <task>` took it again first",
                )?,
            ))
        })
        .transpose()
}

/// Runs `wait`: the wait on the task its id names, or, where the session sees no task of that id,
/// on the message of that id, whose tasks it then waits on, printed with their counts. Where the
/// line gives `--after`, the task of that id is not tried first, since a wait on a task carries no
/// `more`. Then, where an answer ended the task it saw, the read of that message, a call of its own
/// as `munus read message` makes it. An id that names neither is refused `nothing_to_wait_on`,
/// never answered as a wait on nothing, since a send's own id, which names its act, is the one most
/// often given.
fn run_wait(tree: &Tree, args: Map<String, Value>) -> Ran {
    let world = tree.world();
    let came = answered(world, &args, |world, session, args, call| {
        let seconds = (args.get("seconds").and_then(Value::as_u64))
            .and_then(|seconds| u16::try_from(seconds).ok())
            .unwrap_or(WAIT);
        let until = Until::named(&arg(args, "until")).unwrap_or_default();
        let id = arg(args, "id");
        let on = |thing: &str, page: Page, seconds: u16| {
            let read = made(session, &naming(thing, &id))?;
            let read = match page {
                Page::Asked => paged::asking(read, args)?,
                Page::Whole => read,
            };
            valued(world.plane().wait(call, &read, (seconds, until)))
        };
        if id == "seat" {
            return on("seat", Page::Asked, seconds);
        }
        if !args.contains_key(paged::AFTER) {
            let waited = on("task", Page::Asked, seconds)?;
            if !nothing(&waited) {
                return Ok(waited);
            }
        }
        let page = on("message", Page::Asked, seconds)?;
        // Its counts are of every task the message opened: of the page where it holds them all.
        let whole = if page.get("more").is_some() || args.contains_key(paged::AFTER) {
            Some(on("message", Page::Whole, 0)?)
        } else {
            None
        };
        // A message that opened no task the session sees, such as an answer, has nothing to wait
        // on: it is refused as an id that names nothing.
        let every = (whole.as_ref().unwrap_or(&page).get("seen")).and_then(Value::as_array);
        if every.is_some_and(Vec::is_empty) {
            return Ok(json!({ "waited": "nothing", "seen": [] }));
        }
        let every = every.cloned().unwrap_or_default();
        Ok(counts::counted(page, &every))
    });
    let (came, next) = match came {
        Ok(waited) if nothing(&waited) => {
            let id = Text::new(&crate::bound::cut(&arg(&args, "id")))?;
            let refused = Stopped::Refused(Box::new(Refusal::nothing_to_wait_on(&id)));
            (Err(refused), Vec::new())
        }
        Ok(waited) => {
            let after = paged::wait_on(&args, &waited)?;
            let (came, mut next) = said::beside(waited, |answer| {
                answered(world, &naming("message", answer), seen)
            })?;
            next.extend(after);
            (came, next)
        }
        Err(stopped) => (Err(stopped), Vec::new()),
    };
    ran("wait", args, came, next)
}

/// Returns the schema of what `wait` prints: the wire's answer to a wait, with the answer that
/// ended its task beside it (`said`) and, for a message, the counts of what it lists (`counts`).
///
/// # Errors
///
/// [`Error`] when the wire's schema is no JSON object of `properties`, a fault of the program.
fn waited() -> Result<Map<String, Value>, Error> {
    let mut schema = said::schema()?;
    if let Some(Value::Object(properties)) = schema.get_mut("properties") {
        properties.insert(counts::COUNTS.to_owned(), counts::schema());
    }
    Ok(schema)
}

/// Says whether `waited`, what a wait answered, is that its waiter sees nothing of what it named.
fn nothing(waited: &Value) -> bool {
    waited.get("waited").and_then(Value::as_str) == Some("nothing")
}

/// How much of a list a wait asks for.
enum Page {
    /// The page the line asks for.
    Asked,
    /// Every item.
    Whole,
}

/// Returns the arguments of a read of the `thing` at `id`.
fn naming(thing: &str, id: &str) -> Map<String, Value> {
    Map::from_iter([
        ("thing".to_owned(), Value::from(thing)),
        ("id".to_owned(), Value::from(id)),
    ])
}

/// Makes the read that `args` name, and returns what is seen.
fn seen(
    world: &World,
    session: &Session,
    args: &Map<String, Value>,
    call: &Call<'_>,
) -> Result<Value, crate::Unanswered> {
    let read = made(session, args)?;
    let read = match arg(args, "thing").as_str() {
        "seat" | "head" | "news" => paged::asking(read, args)?,
        _ if args.contains_key(paged::AFTER) => paged::asking(read, args)?,
        _ => read,
    };
    valued(world.plane().read(call, &read))
}

/// Returns the read that `args` name, made as the session's seat, or as the owner where they
/// say `--as owner`.
fn made(session: &Session, args: &Map<String, Value>) -> Result<Read, crate::Unanswered> {
    let text =
        |text: &str| Text::new(text).map_err(|said| crate::Unanswered::Fault(said.to_string()));
    let seat = text(&session.seat)?;
    let of = match arg(args, "thing").as_str() {
        "task" => Thing::Task(text(&arg(args, "id"))?),
        "message" => Thing::Message(text(&arg(args, "id"))?),
        "hold" => Thing::Hold(text(&arg(args, "id"))?),
        "card" => Thing::Card(text(&arg(args, "id"))?),
        "gated" => Thing::Gated(text(&arg(args, "id"))?),
        "door" => Thing::Door(text(&arg(args, "id"))?),
        "head" => Thing::Head(seat.clone()),
        "news" => Thing::News(seat.clone()),
        _ => Thing::Seat(seat.clone()),
    };
    let made_as = match arg(args, "as").as_str() {
        MadeAs::OWNER => MadeAs::Owner,
        _ => MadeAs::Seat(seat),
    };
    Ok(Read::new(made_as, of))
}

/// Returns the JSON value of what a call answered, as the wire writes it.
fn valued(came: Result<impl Into<Answer>, crate::Unanswered>) -> Result<Value, crate::Unanswered> {
    let answer: Answer = came?.into();
    answer
        .value()
        .map_err(|said| crate::Unanswered::Fault(said.to_string()))
}

/// What a call that is no act answers: what munus kept of a signal, what is seen, or what came
/// of a wait.
enum Answer {
    /// What munus kept of a signal.
    Signalled(wire::Signalled),
    /// What is seen.
    Seen(wire::Seen),
    /// What came of a wait.
    Waited(wire::Waited),
}

impl Answer {
    /// Returns its JSON value, as the wire writes it.
    fn value(&self) -> Result<Value, serde_json::Error> {
        match self {
            Self::Signalled(signalled) => serde_json::to_value(signalled),
            Self::Seen(seen) => serde_json::to_value(seen),
            Self::Waited(waited) => serde_json::to_value(waited),
        }
    }
}

impl From<wire::Signalled> for Answer {
    fn from(signalled: wire::Signalled) -> Self {
        Self::Signalled(signalled)
    }
}

impl From<wire::Seen> for Answer {
    fn from(seen: wire::Seen) -> Self {
        Self::Seen(seen)
    }
}

impl From<wire::Waited> for Answer {
    fn from(waited: wire::Waited) -> Self {
        Self::Waited(waited)
    }
}
