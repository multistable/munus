// SPDX-License-Identifier: Apache-2.0
//! The leaf `send`: its options, its declaration, the words it reads and how it runs. It reads its
//! addresses as `listed` says, and offers what `waits` makes of its receipt. A plan's answer says,
//! beside its plan, that it wakes no one, `"wakes":"none"`, as [`super::super::receipted_then`]
//! prints every plan's answer.

use serde_json::{Map, Value, json};
use wire::{Act, Leaf, Reason, Refusal};

use super::super::act::acted_as;
use super::super::file::AsSeat;
use super::super::made::{EXPIRES_IN, SEND, send};
use super::super::receipted_then;
use super::{Declared, listed, option, waits};
use crate::bound::{ARGUMENT, DIRECTORY};
use crate::{Ran, Tree};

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
        option(
            "parent",
            "The task the message is for, one that its turn fetched: needed where the turn fetched several and the message opens a new task.",
            ARGUMENT,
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
    .chain(planning())
    .collect()
}

/// Returns the options that make a `send` a plan, and say when it expires (§5).
fn planning() -> [(String, Value); 2] {
    [
        (
            "plan".to_owned(),
            json!({ "description": "Makes the send a plan, which sends nothing until the seat applies it by its digest: `munus read gated` shows what it holds and offers the apply. A plan wakes no one: each address reads it at its next turn.", "type": "boolean" }),
        ),
        (
            "expires_in".to_owned(),
            json!({ "description": "With `--plan`, how long the plan waits to be applied, in seconds from now on this machine's clock: an hour where none is given.", "type": "integer", "minimum": 1, "maximum": 9_007_199_254_740_991_u64, "default": EXPIRES_IN }),
        ),
    ]
}

/// Returns `send`'s declaration.
pub(super) fn send_leaf() -> Declared {
    let line = |rest: &str| format!("munus send agent/bo --text status{rest}");
    Declared {
        path: "send",
        summary: "Sends a message to a seat, or to each seat of a list as one selection, naming the open turn unless `--turn none`; `--plan` makes it a plan, applied by `apply`.",
        template: SEND.to_owned(),
        options: sending(),
        required: &["text"],
        examples: vec![
            line(""),
            "munus send agent/bo agent/cy --text status".to_owned(),
            "munus send --to-file seats.txt --text status".to_owned(),
            "munus send agent/bo agent/cy --text status --plan".to_owned(),
            "munus send agent/bo agent/cy --text status --plan --expires-in 600".to_owned(),
            line(" --deadline 7200 --turn none"),
            line(" --wake"),
            line(" --about task-1 --reply-by 7200"),
            line(" --about task-1 --joins"),
            line(" --thread message-1"),
            line(" --context release-notes"),
            line(" --parent task-1"),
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
            Reason::ParentUnnamed,
            Reason::ParentWithoutTurn,
            Reason::NotFetched,
            Reason::Hops,
            Reason::Undeclared,
            Reason::Closed,
            Reason::NotCustodian,
            Reason::NoSuchFact,
            Reason::Gated,
            Reason::Malformed,
        ],
        resolve: to,
        run: run_send,
    }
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

/// Runs `send` to the addresses `listed` reads, and offers what [`waits::waits`] makes of its
/// receipt.
fn run_send(tree: &Tree, args: Map<String, Value>) -> Ran {
    let world = tree.world();
    let sent = listed::addressed(world, &args);
    let stated = (sent.as_ref()).map_or(listed::Stated::One, listed::Stated::of);
    let came = sent.and_then(|sent| acted_as(world, "send", &sent, send));
    let made = came.as_ref().map_or(AsSeat::Another, |(_, made)| *made);
    receipted_then("send", args, came.map(|(receipt, _)| receipt), |receipt| {
        waits::waits(receipt, stated, made)
    })
}
