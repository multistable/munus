// SPDX-License-Identifier: Apache-2.0
//! A session of an agent at its seat: its file in the state directory (`file`), the key it is
//! found at (`key`), and the leaves `register`, which takes the seat and writes the file, and
//! `session`, which reads it alone. Both run in their tree's [`crate::World`]. Beside them, `rule`:
//! the space's owner declares a role, its act kept while unsure in a file of the owner's own among
//! the owners' files, apart from every agent's session; and `doctor`, which checks a space as its
//! owner.
//!
//! A leaf never prints the token, and never puts it in the environment: it reads it at each call
//! from the data directory the session names.

mod act;
mod acts;
mod again;
mod attend;
mod duty;
mod file;
mod kept;
mod key;
mod made;
mod owner;
mod pull;
mod reads;
mod record;
mod register;
mod show;

pub(crate) use acts::commands as acts;
pub(crate) use again::command as again;
pub use attend::DUTY;
pub(crate) use attend::command as attend;
pub use file::{Change, NAMED_MAX, Reach, STATE_DIR, Session, Sessions, holds, state_directory};
pub use kept::{Kept, says};
pub use key::{KEY, KEY_LONGEST, Key, Origin, SESSION, key, own, worktree};
pub(crate) use owner::doctor::command as doctor;
pub use owner::doctor::{BEHIND, HALF};
pub(crate) use owner::rule::command as rule;
pub(crate) use pull::command as pull;
pub(crate) use reads::commands as reads;
pub(crate) use register::command as register;
pub use register::front;
pub(crate) use register::{
    UNPROVOKED as UNPROVOKED_TAKE, incarnation, reaching, registered, seated,
};
pub(crate) use show::command as show;

use wire::{NextAction, Outcome, Reason, Refusal, Text};

use self::owner::rule;

use crate::bound::ARGUMENT;
use crate::{Error, Ran, shell};

/// Why a leaf of a session stopped short of its result: a refusal, which it answers, or a fault
/// of the program, which the outermost writer answers.
#[derive(Debug)]
pub enum Stopped {
    /// The leaf refuses, as this refusal says.
    Refused(Box<Refusal>),
    /// The program met a fault of its own.
    Fault(Error),
}

impl From<Error> for Stopped {
    fn from(fault: Error) -> Self {
        Self::Fault(fault)
    }
}

impl From<wire::Error> for Stopped {
    fn from(fault: wire::Error) -> Self {
        Self::Fault(Error::from(fault))
    }
}

/// Returns what the leaf at `path` ran to with `args`: its result, with `next` as what may follow;
/// or its refusal, with its arguments and what may follow it ([`following`]), and nothing after
/// `superseded`, so that a replaced runtime is offered no way back, not even the help that says
/// how a replica joins (§3.3); or the fault that stopped it.
pub(crate) fn ran(
    path: &str,
    args: serde_json::Map<String, serde_json::Value>,
    came: Result<serde_json::Value, Stopped>,
    next: Vec<NextAction>,
) -> Ran {
    match came {
        Ok(result) => Ok((Outcome::Result { args, result }, next)),
        Err(Stopped::Refused(refusal))
            if refusal.reason() == &wire::Open::Known(Reason::Superseded) =>
        {
            Ok(crate::answer::followed(Some(args), *refusal, Vec::new()))
        }
        Err(Stopped::Refused(refusal)) => match following(path, &args, &refusal)? {
            Some(next) => Ok(crate::answer::followed(Some(args), *refusal, vec![next])),
            None => crate::answer::helped(path, Some(args), *refusal),
        },
        Err(Stopped::Fault(fault)) => Err(fault),
    }
}

/// Returns what follows `refusal` of the leaf at `path`, called with `args`, where it is not the
/// leaf's help as it stands: `munus again <id>` for an act left unsure, which sends it again under
/// its id, with `--owner <owner>` where `--owner` named the owner's file it is kept in
/// ([`rule::again_as_owner`]); `munus session`, which lists the session's unsure acts, for an id
/// that `again` finds no act kept under (`nothing_to_send_again`), but where `--owner` named the owner's file, which no
/// command lists, so that the leaf's help follows; and, for
/// a refusal by a guard on messages that says from when the guard admits the act, the leaf's help,
/// saying that instant; for `plan_ended`, what [`acts::waits::after_ended`] offers of its
/// `state`, with no read of a gated act to offer; for `malformed`, the read of the seat's news
/// where a cursor gave a mark ([`reads::news::again`]); for `server_untrusted`, its description,
/// which says each cause's move, where the leaf's help names none; for `not_holder` of a pull,
/// which is refused so only where the session does not hold its seat (§4.6), the start that takes
/// it ([`start_again`]); and for `server_not_plain`, the
/// help of `register`, saying what a start at the key does, but at an owner's file, which `rule`,
/// `again --owner` and `redrive --owner` read and no start replaces, its description, which says
/// to remove that file.
fn following(
    path: &str,
    args: &serde_json::Map<String, serde_json::Value>,
    refusal: &Refusal,
) -> Result<Option<NextAction>, Error> {
    let detail = |key: &str| {
        refusal
            .details()
            .get(key)
            .and_then(serde_json::Value::as_str)
    };
    let owner = args.get("owner").and_then(serde_json::Value::as_str);
    Ok(match (refusal.reason(), detail("id")) {
        (wire::Open::Known(Reason::Unsure), Some(id)) => Some(match owner {
            Some(owner) => rule::again_as_owner(id, owner)?,
            None => NextAction::new(
                Text::new(&format!("munus again {id}"))?,
                Text::new("Send the same act again under its id")?,
            ),
        }),
        (wire::Open::Known(Reason::NothingToSendAgain), _) if args.contains_key("owner") => None,
        (wire::Open::Known(Reason::NothingToSendAgain), _) => Some(NextAction::new(
            Text::new("munus session")?,
            Text::new("List the session's acts whose answer was lost")?,
        )),
        (wire::Open::Known(Reason::Rate | Reason::Burst | Reason::Pair), _) => {
            match detail("until") {
                Some(until) => Some(NextAction::new(
                    crate::shell::help(path)?.command,
                    Text::new(&format!(
                        "Show the form that `{path}` takes, to make the act again from {until}, in the ledger's seconds, when the guard that refused admits it"
                    ))?,
                )),
                None => None,
            }
        }
        (wire::Open::Known(Reason::Malformed), _) => reads::news::again(path, args)?,
        (wire::Open::Known(Reason::ServerUntrusted), _) => Some(NextAction::new(
            Text::new("munus describe server_untrusted")?,
            Text::new("Show each cause of `server_untrusted` and what mends it")?,
        )),
        (wire::Open::Known(Reason::NotHolder), _) if path == pull::PATH => Some(start_again()?),
        (wire::Open::Known(Reason::ServerNotPlain), _)
            if path == rule::PATH
                || ((path == again::PATH || path == acts::redrive::PATH)
                    && args.contains_key("owner")) =>
        {
            Some(NextAction::new(
                Text::new("munus describe server_not_plain")?,
                Text::new("Show each cause of `server_not_plain` and what mends it")?,
            ))
        }
        (wire::Open::Known(Reason::ServerNotPlain), _) => Some(NextAction::new(
            crate::shell::help("register")?.command,
            Text::new(
                "Show how a session starts; start this one again at its key and role, `agent` if its start named none, with its server written plainly: that start gives up each act kept for the old spelling and names it",
            )?,
        )),
        (wire::Open::Known(Reason::PlanEnded), _) => match detail("state") {
            Some(state) => acts::waits::after_ended(None, state)?.into_iter().next(),
            None => None,
        },
        _ => None,
    })
}

/// Returns the help of `register`, for an answer that shows the session `nothing` of its own seat,
/// and for a pull refused `not_holder`: the session does not hold the seat, and each act it makes as
/// that seat is refused so until it starts again (§2).
///
/// # Errors
///
/// [`Error`] when the wire refuses the action, a fault of the program.
pub(crate) fn start_again() -> Result<NextAction, Error> {
    Ok(NextAction::new(
        shell::help("register")?.command,
        Text::new(
            "The session does not hold its seat, as after a restore of the space: show how a session starts, then start this one again at its key and role",
        )?,
    ))
}

/// Returns the read of `task`, the task of the act that `receipt` answers, where the act came too
/// late: the receipt says that the task had already ended, and the read how, when and by whose
/// answer; none for an act in its time, and for a task whose id is no word a line takes.
pub(crate) fn late(
    receipt: &wire::Receipt,
    task: Option<&str>,
) -> Result<Option<NextAction>, Error> {
    read_of(
        task.filter(|_| receipt.late.is_some()),
        "Read how the task had ended: this act came too late, and counts for nothing",
    )
}

/// Returns the read of `task`, the task of an act whose receipt answered it, which `why` says;
/// none where no task is named, and for one whose id is no word a line takes.
pub(crate) fn read_of(task: Option<&str>, why: &str) -> Result<Option<NextAction>, Error> {
    (task.filter(|task| task.chars().count() <= ARGUMENT))
        .map(|task| {
            Ok(NextAction::new(
                Text::new(&shell::line(["read", "task", task]))?,
                Text::new(why)?,
            ))
        })
        .transpose()
}

/// Returns what the leaf at `path` ran to with `args` where it answers an act's receipt: the
/// receipt, as the wire writes it, or what stopped it ([`ran`]).
pub(crate) fn receipted(
    path: &str,
    args: serde_json::Map<String, serde_json::Value>,
    came: Result<wire::Receipt, Stopped>,
) -> Ran {
    receipted_then(path, args, came, |_| Ok(Vec::new()))
}

/// Returns what the leaf at `path` ran to with `args`, as [`receipted`] does, with what `then`
/// makes of its receipt as what may follow it. A receipt that answers a plan, of a send or of
/// `again` of one, says beside its plan `"wakes":"none"`: the command line's own word, not the
/// wire's, since an admitted plan wakes no one, and each address reads what it sends at its next
/// turn (§5).
pub(crate) fn receipted_then(
    path: &str,
    args: serde_json::Map<String, serde_json::Value>,
    came: Result<wire::Receipt, Stopped>,
    then: impl FnOnce(&wire::Receipt) -> Result<Vec<NextAction>, Error>,
) -> Ran {
    let next = match &came {
        Ok(receipt) => then(receipt)?,
        Err(_) => Vec::new(),
    };
    let came = came.and_then(|receipt| {
        let mut written =
            serde_json::to_value(&receipt).map_err(|_| Stopped::Fault(Error::Json))?;
        if let (Some(_), Some(fields)) = (&receipt.plan, written.as_object_mut()) {
            fields.insert("wakes".to_owned(), serde_json::json!("none"));
        }
        Ok(written)
    });
    ran(path, args, came, next)
}
