// SPDX-License-Identifier: Apache-2.0
//! The act leaves, flat, in the specification's words: `send`, `answer`, `report`, `refuse`,
//! `release`, `cancel` and `take`: their declarations, and how each runs. Each makes its act as
//! `made` says, keeps its retry before its first attempt ([`super::act`]), and prints the act's
//! receipt as one line. A `send` to a list reads its addresses as `listed` says.

mod listed;

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{Act, Effect, FactKind, Leaf, NextAction, Open, Path, Reason, Refusal, Text};

use super::act::{Make, acted};
use super::made::{SEND, answer, cancel, refuse, release, report, send, take};
use super::{late, receipted_then};
use crate::bound::{ARGUMENT, DIRECTORY};
use crate::{Command, Error, Ran, Resolve, Run, Tree, shell};

/// The longest an act's leaf runs, in seconds: the client's deadline of 30 seconds over its
/// attempts, and 10 more for an answer.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// The reasons that only a session's world gives, which no line of a leaf with no `--key`
/// provokes in the census's one world: no session at the key, its token unreadable, a key that
/// the worktree's name gives at which no session can be kept, and a served session's credential
/// that the profile does not name or that the command could not get. The session's tests give
/// each.
pub(crate) const WORLDLY: [Reason; 5] = [
    Reason::NoSession,
    Reason::TokenUnreadable,
    Reason::KeyUnusable,
    Reason::NoCredential,
    Reason::CredentialUnusable,
];

/// The reasons that only a running server relays about any act, which no line that `cli::run`
/// runs can provoke: among them a credential it did not take, a development server's token or a
/// served munus's credential got again.
pub(crate) const RELAYED: [Reason; 7] = [
    Reason::IdConflict,
    Reason::NotHolder,
    Reason::Superseded,
    Reason::Unauthenticated,
    Reason::UnknownSpace,
    Reason::NotBuilt,
    Reason::CredentialRefused,
];

/// One act's leaf, as declared: its path, summary and template, the arguments it requires, its
/// options, its examples, the line of its own for each reason it lists that a line
/// provokes, the reasons only a running server relays about it beside [`RELAYED`], and how it
/// reads its words and runs.
struct Declared {
    /// The leaf's path, which is the act's word.
    path: &'static str,
    /// What it does, in one sentence.
    summary: &'static str,
    /// Its template.
    template: String,
    /// Its options, each by name with its schema, its positional word among them.
    options: Map<String, Value>,
    /// The arguments it requires, its positional word among them where every line gives one.
    required: &'static [&'static str],
    /// Its examples.
    examples: Vec<String>,
    /// The reasons a line of its own provokes, each with that line.
    refusing: Vec<(Reason, String)>,
    /// The reasons only a running server relays about this act, beside [`RELAYED`].
    relayed: &'static [Reason],
    /// How it reads its words.
    resolve: Resolve,
    /// How it runs.
    run: Run,
}

/// Returns the act leaves, in the order `describe` lists them.
///
/// # Errors
///
/// [`Error`] when a declaration is one that the wire refuses, a fault of the program.
pub(crate) fn commands() -> Result<Vec<Command>, Error> {
    [
        send_leaf(),
        answer_leaf(),
        report_leaf(),
        tasked(
            "refuse",
            "Refuses a task the session's seat holds, with a reason where one is given.",
            Some(option("reason", "Why, in a word, as `declined`.", ARGUMENT)),
            run_refuse,
        ),
        tasked(
            "release",
            "Gives back a task the session's seat holds, as no fault of the task.",
            None,
            run_release,
        ),
        tasked(
            "cancel",
            "Cancels a task the session's seat sent.",
            None,
            run_cancel,
        ),
        tasked(
            "take",
            "Takes a task at the session's seat into its custody.",
            None,
            run_take,
        ),
    ]
    .iter()
    .map(command)
    .collect()
}

/// Returns the schema of a text option `name`, what it is, of at most `longest` characters.
fn option(name: &str, what: &str, longest: usize) -> (String, Value) {
    (
        name.to_owned(),
        json!({ "description": what, "type": "string", "minLength": 1, "maxLength": longest }),
    )
}

/// Returns the leaf of the act `path` on a task, which `summary` says, taking the option `more`
/// where it takes one, and run by `run`: its lines, each on `task-1`, `task-lost`, whose answer
/// the census's plane loses, and `task-gone`, at no server.
fn tasked(
    path: &'static str,
    summary: &'static str,
    more: Option<(String, Value)>,
    run: Run,
) -> Declared {
    let flag = more
        .as_ref()
        .map(|(name, _)| format!(" [--{name} <{name}>]"));
    let mut options: Map<String, Value> =
        std::iter::once(option("task", "The task the act is on.", ARGUMENT)).collect();
    options.extend(more);
    let relayed: &'static [Reason] = match path.as_bytes() {
        b"take" => &[Reason::Closed],
        b"cancel" => &[Reason::NotCustodian, Reason::Closed],
        _ => &[Reason::NotCustodian],
    };
    Declared {
        path,
        summary,
        template: format!("munus {path} <task>{}", flag.unwrap_or_default()),
        options,
        required: &["task"],
        examples: vec![format!("munus {path} task-1")],
        refusing: vec![
            (Reason::Unsure, format!("munus {path} task-lost")),
            (Reason::NotRunning, format!("munus {path} task-gone")),
            (
                Reason::UnknownOption,
                format!("munus {path} task-1 --text ready"),
            ),
            (Reason::InvalidUsage, format!("munus {path} task-1 task-2")),
        ],
        relayed,
        resolve: task_of,
        run,
    }
}

/// Returns `send`'s options, the addresses it is to among them.
fn sending() -> Map<String, Value> {
    let numbers = |what: &str, least: u64| json!({ "description": what, "type": "integer", "minimum": least, "maximum": 9_007_199_254_740_991_u64 });
    let address = json!({ "type": "string", "minLength": 1, "maxLength": ARGUMENT });
    [
        (
            "to".to_owned(),
            json!({
                "description": "The seat the message is to, as `agent/bo`; two or more words, a list, each of whose seats it is sent to as one selection.",
                "anyOf": [{ "type": "string" }, { "type": "array", "items": address }],
                "minLength": 1,
                "maxLength": ARGUMENT
            }),
        ),
        option(
            listed::TO_FILE,
            "A file of the list's addresses, one a line, or `-` for standard input; never beside a word.",
            DIRECTORY,
        ),
        option("text", "The message's content, as text.", DIRECTORY),
        option(
            "about",
            "The task the message is about: from one of the task's two seats to the other, it joins the task while it is open, and else opens a new one.",
            ARGUMENT,
        ),
        (
            "reply_by".to_owned(),
            numbers(
                "With `--about`, when a reply is due, an instant of the ledger's time in seconds: from the task's holder it is a question, which stops the task's clock until the reply or that time.",
                0,
            ),
        ),
        (
            "joins".to_owned(),
            json!({ "description": "With `--about`, that the message may only join the task: refused where it would open a new one, as `closed` once the task has ended.", "type": "boolean" }),
        ),
        option(
            "thread",
            "The first message of a conversation, by its id: the message opens a new task in that conversation.",
            ARGUMENT,
        ),
        option(
            "context",
            "The session's own name for the conversation the message starts, shown to whoever is shown its text; never with `--about` or `--thread`, whose conversation it is in already.",
            Act::CONTEXT,
        ),
        (
            "within".to_owned(),
            numbers(
                "The task's deadline, in seconds from now on this machine's clock, which is the server's on one machine; against a held clock, as a test's, use `--deadline`.",
                1,
            ),
        ),
        (
            "deadline".to_owned(),
            numbers(
                "The task's deadline, an instant of the ledger's time in seconds.",
                0,
            ),
        ),
        (
            "turn".to_owned(),
            json!({ "description": "`none`, for a message sent under no turn.", "enum": ["none"] }),
        ),
        (
            "wake".to_owned(),
            json!({ "description": "Asks for a wake at the seat, which the receipt says was granted, folded or deferred; a send to a list wakes no one in this version.", "type": "boolean" }),
        ),
        option(
            "as",
            "What the act is made as, where not the session's seat: another seat, or `owner`.",
            ARGUMENT,
        ),
    ]
    .into_iter()
    .collect()
}

/// Returns `send`'s declaration.
fn send_leaf() -> Declared {
    let line = |rest: &str| format!("munus send agent/bo --text status{rest}");
    Declared {
        path: "send",
        summary: "Sends a message to a seat, or to each seat of a list as one selection, naming the open turn unless `--turn none`.",
        template: SEND.to_owned(),
        options: sending(),
        required: &["text"],
        examples: vec![
            line(""),
            "munus send agent/bo agent/cy --text status".to_owned(),
            "munus send --to-file seats.txt --text status".to_owned(),
            line(" --deadline 7200 --turn none"),
            line(" --wake"),
            line(" --about task-1 --reply-by 7200"),
            line(" --about task-1 --joins"),
            line(" --thread message-1"),
            line(" --context release-notes"),
        ],
        refusing: vec![
            (
                Reason::Unsure,
                "munus send agent/lost --text status".to_owned(),
            ),
            (
                Reason::NotRunning,
                "munus send agent/gone --text status".to_owned(),
            ),
            (Reason::MissingOption, "munus send agent/bo".to_owned()),
            (Reason::InvalidValue, line(" --turn open")),
            (Reason::InvalidUsage, line(" --within 60 --deadline 7200")),
            (Reason::UnknownOption, line(" --content status")),
            (
                Reason::SelectionRepeats,
                "munus send agent/bo agent/bo --text status".to_owned(),
            ),
            (
                Reason::EmptySelection,
                "munus send --to-file none.txt --text status".to_owned(),
            ),
        ],
        relayed: &[
            Reason::Repeat,
            Reason::Pair,
            Reason::TurnEnded,
            Reason::NoSuchTurn,
            Reason::Undeclared,
            Reason::Closed,
            Reason::NotCustodian,
            Reason::NoSuchFact,
            Reason::Gated,
        ],
        resolve: to,
        run: run_send,
    }
}

/// Returns `answer`'s declaration.
fn answer_leaf() -> Declared {
    let mut declared = tasked(
        "answer",
        "Answers a task the session's seat holds, with its content.",
        Some(option("text", "The answer's content, as text.", DIRECTORY)),
        run_answer,
    );
    "munus answer <task> --text <text>".clone_into(&mut declared.template);
    declared.required = &["task", "text"];
    declared.examples = vec!["munus answer task-1 --text ready".to_owned()];
    declared.refusing = vec![
        (
            Reason::Unsure,
            "munus answer task-lost --text ready".to_owned(),
        ),
        (
            Reason::NotRunning,
            "munus answer task-gone --text ready".to_owned(),
        ),
        (Reason::MissingOption, "munus answer task-1".to_owned()),
        (
            Reason::UnknownOption,
            "munus answer task-1 --text ready --turn none".to_owned(),
        ),
        (
            Reason::InvalidUsage,
            "munus answer task-1 task-2 --text ready".to_owned(),
        ),
        (
            Reason::InvalidValue,
            format!("munus answer {} --text ready", "x".repeat(ARGUMENT + 1)),
        ),
    ];
    declared.relayed = &[Reason::NotCustodian, Reason::NotOwed];
    declared
}

/// Returns `report`'s declaration.
fn report_leaf() -> Declared {
    let complete = json!({ "description": "Reports the task complete.", "type": "boolean" });
    let mut declared = tasked(
        "report",
        "Reports on a task the session's seat holds; `--complete` reports it complete.",
        Some(("complete".to_owned(), complete)),
        run_report,
    );
    "munus report <task> [--complete]".clone_into(&mut declared.template);
    declared
        .examples
        .push("munus report task-1 --complete".to_owned());
    declared
}

/// Returns the leaf that `declared` declares.
fn command(declared: &Declared) -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(declared.path)?,
        Text::new(declared.summary)?,
        Text::new(&declared.template)?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(json!({
        "type": "object",
        "properties": declared.options,
        "required": declared.required,
        "additionalProperties": false
    }))?;
    leaf.result = serde_json::from_str(wire::RECEIPT_SCHEMA)?;
    for example in &declared.examples {
        leaf.examples.push(Text::new(example)?);
    }
    let unprovoked: Vec<Reason> = (WORLDLY.iter().chain(&RELAYED).chain(declared.relayed))
        .copied()
        .collect();
    Command::listing_unprovoked(
        leaf,
        declared.resolve,
        declared.run,
        &declared.refusing,
        &unprovoked,
    )
}

/// Reads the words after `send`'s path: one as the seat the message is to, two or more as a list,
/// and none where `--to-file` gives the list, which `listed` reads.
#[expect(
    clippy::unnecessary_wraps,
    reason = "its signature is `cli::Resolve`'s, which a leaf that refuses words needs"
)]
fn to(_: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    let to = match words {
        [] => return Ok(Map::new()),
        [seat] => Value::from(*seat),
        list => Value::from(list.to_vec()),
    };
    Ok(Map::from_iter([("to".to_owned(), to)]))
}

/// Reads the one word after the path as the task the act is on.
fn task_of(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    one(leaf, words, "task")
}

/// Reads exactly one word after the path, as the argument `name`.
fn one(leaf: &Leaf, words: &[&str], name: &str) -> Result<Map<String, Value>, Box<Refusal>> {
    match words {
        [word] => Ok(Map::from_iter([(name.to_owned(), Value::from(*word))])),
        _ => Err(Box::new(Refusal::invalid_usage(&leaf.template))),
    }
}

/// Runs the act that the leaf at `path` makes with `make`, and gives its receipt, with the read of
/// its task where it came too late.
fn run(tree: &Tree, args: Map<String, Value>, path: &str, make: Make) -> Ran {
    let came = acted(tree.world(), path, &args, make);
    let task = args.get("task").and_then(Value::as_str).map(str::to_owned);
    receipted_then(path, args, came, |receipt| {
        Ok(late(receipt, task.as_deref())?.into_iter().collect())
    })
}

/// Runs `send` to the addresses `listed` reads, and offers what [`waits`] makes of its receipt.
fn run_send(tree: &Tree, args: Map<String, Value>) -> Ran {
    let world = tree.world();
    let sent = listed::addressed(world, &args);
    let stated = (sent.as_ref()).map_or(listed::Stated::One, listed::Stated::of);
    let came = sent.and_then(|sent| acted(world, "send", &sent, send));
    receipted_then("send", args, came, |receipt| waits(receipt, stated))
}

/// Returns what a send whose receipt is `receipt` offers next, by what it names, where that id is a
/// word a line takes: the wait on the task it names, whatever the send stated; or, where it names a
/// message and the send stated a list (`stated`), the root of the list's copies, the read now of
/// what became of each address (§4.7), as long a line for a thousand addresses as for two. A
/// message that joined a task is the root of nothing, and is offered nothing; nor is the act's own
/// `id`, which no wait takes.
fn waits(receipt: &wire::Receipt, stated: listed::Stated) -> Result<Vec<NextAction>, Error> {
    let named = |kind| -> Vec<&str> {
        (receipt.opened.iter())
            .filter(|opened| opened.kind == Open::Known(kind))
            .map(|opened| opened.fact.as_str())
            .collect()
    };
    let (id, more, why): (&str, &[&str], _) = if let [task] = named(FactKind::Task)[..] {
        (
            task,
            &[],
            "Wait until the task has ended, and read its answer",
        )
    } else if let (listed::Stated::List, &[message]) = (stated, &named(FactKind::Message)[..]) {
        let why = "Read now what became of each address, and where its task stands";
        (message, &["--seconds", "0"], why)
    } else {
        return Ok(Vec::new());
    };
    if id.chars().count() > ARGUMENT {
        return Ok(Vec::new());
    }
    let line = shell::line([&["wait", id][..], more].concat());
    Ok(vec![NextAction::new(Text::new(&line)?, Text::new(why)?)])
}

/// Runs `answer`.
fn run_answer(tree: &Tree, args: Map<String, Value>) -> Ran {
    run(tree, args, "answer", answer)
}

/// Runs `report`.
fn run_report(tree: &Tree, args: Map<String, Value>) -> Ran {
    run(tree, args, "report", report)
}

/// Runs `refuse`.
fn run_refuse(tree: &Tree, args: Map<String, Value>) -> Ran {
    run(tree, args, "refuse", refuse)
}

/// Runs `release`.
fn run_release(tree: &Tree, args: Map<String, Value>) -> Ran {
    run(tree, args, "release", release)
}

/// Runs `cancel`.
fn run_cancel(tree: &Tree, args: Map<String, Value>) -> Ran {
    run(tree, args, "cancel", cancel)
}

/// Runs `take`.
fn run_take(tree: &Tree, args: Map<String, Value>) -> Ran {
    run(tree, args, "take", take)
}
