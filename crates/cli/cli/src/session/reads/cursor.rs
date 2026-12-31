// SPDX-License-Identifier: Apache-2.0
//! The leaf `cursor`: what a session showed its agent, said once it was shown. It names a task,
//! which then counts as shown, alone of the tasks the turn fetched; or, by `--news`, the mark of
//! the last item of the seat's news shown, which the news starts after from then on. One line says
//! one of the two, and the server's answer to it names which: neither passes the other. A cursor
//! for the news that kept nothing says that the session does not hold its seat, and leads to the
//! start that takes it.
//!
//! Nothing of it is kept in the session's file: a report made again is answered as the first was.

use serde_json::{Map, Value, json};
use wire::{AgentSeat, Cursor, Effect, News, Reason, Refusal, Signal, Text};

use super::{READS, answered, at_most_a_task, declared, text, valued};
use crate::session::{Stopped, ran, start_again};
use crate::{Command, Error, Ran, Tree, Unanswered};

/// The leaf's path.
pub(super) const PATH: &str = "cursor";

/// The leaf's template.
const TEMPLATE: &str = "munus cursor [<task>] [--news <news>]";

/// The two forms of the leaf, which a line that names no showing, or two, is refused with: the
/// template takes each of the two as it may be left out, and so says of neither line what is wrong.
const FORMS: &str = "munus cursor <task>, or munus cursor --news <news>";

/// The argument that names the task shown.
const TASK: &str = "task";

/// The option that names the last item of news shown, by its mark.
pub(super) const NEWS: &str = "news";

/// Returns the leaf `cursor`.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(super) fn command() -> Result<Command, Error> {
    let properties = json!({
        TASK: text("The task shown."),
        NEWS: text("The mark of the last item of news shown, its `mark` as `munus read news` gave it; instead of a task.")
    });
    declared(
        (PATH, Effect::Read),
        "Reports that the session showed its agent a task, or the seat's news through an item, after the showing.",
        TEMPLATE,
        (properties, &[]),
        (serde_json::from_str(wire::SIGNALLED_SCHEMA)?, READS),
        &[
            "munus cursor task-1",
            "munus cursor --news n3b058bfb73901770.1-2",
        ],
        &[
            (Reason::Unavailable, "munus cursor task-lost"),
            (Reason::NotRunning, "munus cursor task-gone"),
            (Reason::InvalidUsage, "munus cursor task-1 task-2"),
            (Reason::InvalidUsage, "munus cursor"),
            (
                Reason::InvalidUsage,
                "munus cursor task-1 --news n3b058bfb73901770.1-2",
            ),
            (Reason::UnknownOption, "munus cursor task-1 --text ready"),
        ],
        &[Reason::Malformed],
        (at_most_a_task, run),
    )
}

/// What a line says was shown.
enum Shown {
    /// The task of this id.
    Task(Text),
    /// The seat's news, through the item of this mark.
    News(Text),
}

impl Shown {
    /// Returns what `args` say was shown.
    ///
    /// # Errors
    ///
    /// [`Stopped::Refused`] with `invalid_usage` where they name neither a task nor a mark, or both:
    /// the leaf's two forms, and for both, `--news` as the option to leave out.
    fn of(args: &Map<String, Value>) -> Result<Self, Stopped> {
        let given = |name: &str| args.get(name).and_then(Value::as_str);
        let refused = |refusal: Refusal| Stopped::Refused(Box::new(refusal));
        match (given(TASK), given(NEWS)) {
            (Some(task), None) => Ok(Self::Task(Text::new(task)?)),
            (None, Some(mark)) => Ok(Self::News(Text::new(mark)?)),
            (None, None) => Err(refused(Refusal::invalid_usage(&Text::new(FORMS)?))),
            (Some(_), Some(_)) => {
                let option = Text::new(&format!("--{NEWS}"))?;
                Err(refused(Refusal::invalid_usage_with(
                    &Text::new(FORMS)?,
                    &option,
                )))
            }
        }
    }

    /// Returns the signal that says it, made as `seat`.
    fn said(&self, seat: AgentSeat) -> Signal {
        match self {
            Self::Task(task) => Signal::Cursor(Cursor::new(seat, task.clone())),
            Self::News(mark) => Signal::News(News::new(seat, mark.clone())),
        }
    }
}

/// Runs `cursor`, refusing a line that names neither a task nor a mark, or both, before any call. A
/// report of the news of which nothing was kept is followed by the start ([`start_again`]).
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = Shown::of(&args).and_then(|shown| {
        answered(tree.world(), &args, |world, session, _, call| {
            let seat =
                Text::new(&session.seat).map_err(|said| Unanswered::Fault(said.to_string()))?;
            let signal = shown.said(AgentSeat::new(seat));
            valued(world.plane().signal(call, &signal))
        })
    });
    let unkept = came.as_ref().is_ok_and(unkept_news);
    let next = unkept.then(start_again).transpose()?;
    ran(PATH, args, came, next.into_iter().collect())
}

/// Says whether `signalled`, what a cursor was answered, is that munus kept nothing of a report of
/// the news, which it answers a reporter that does not attend the seat, whatever the mark (§4.6).
fn unkept_news(signalled: &Value) -> bool {
    (signalled.get(NEWS)).is_some_and(|news| news.get("kept").is_none())
}
