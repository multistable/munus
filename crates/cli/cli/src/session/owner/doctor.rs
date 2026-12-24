// SPDX-License-Identifier: Apache-2.0
//! The leaf `doctor`: how a space is, as its owner reads it, in ten checks ([`checks`]), each a
//! finding with what is wrong, what mends it, whose move that is and the command that follows.
//!
//! It reaches the server as `rule` does, as the space's owner, `--owner`: a development server by
//! `--data`, its token read from the folder, or a served munus by its URL with the profile's
//! credential. It makes at most three calls, all reads, as its declared time counts them: whether
//! the server is ready, once; the space's health, once; and that read again with a renewed
//! credential where a served munus did not take the first. It never opens a store, served or not.
//! Where the checks ran, it answers `ok: true`, and `healthy` says whether each holds: an unhealthy
//! space is an answer, not a refusal.
//!
//! A check fails, or waits on another and is unread, as follows. A profile that does not read
//! leaves every other check waiting on it. Nothing listening at the server's address leaves every
//! check after it waiting on `server`, but that, with `--data`, `credential` reads whether the folder holds the
//! development token; a credential the server does not take as the owner's leaves every check
//! after it waiting on `credential`; and where the store does not answer, what the health call
//! would have shown waits on `store`.

mod checks;
#[cfg(test)]
mod tests;

use std::num::NonZeroU32;
use std::path::{Path as FilePath, PathBuf};

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, NextAction, Open, Outcome, Path, Reason, Refusal, Text};

use self::checks::{ACTS, Failure, Found, Id, REGISTRANT, STATES, State};
pub use self::checks::{BEHIND, HALF};
use super::super::act::{Credential, called, renewed};
use super::super::register::{Reached, option, spaced};
use super::super::{Stopped, ran};
use super::owning;
use crate::bound::ARGUMENT;
use crate::describe::told::{described, listed};
use crate::profile::Profile;
use crate::serve::{OWNER, PORT};
use crate::{Call, Command, Error, Ran, Tree, Unanswered, World, shell};

/// The leaf's path.
pub(crate) const PATH: &str = "doctor";

/// The leaf's template.
const TEMPLATE: &str = "munus doctor [--owner <owner>] [--data <data>] [--port <port>] [--server <server>] [--space <space>]";

/// The reasons that only a running server relays, or a profile's credential gives, which no line
/// that `cli::run` runs in the census's one world can provoke: a server gone between the two
/// calls, or that the client cannot trust with the token; the ready call's refusals, among them
/// `foreign_host` of a development server reached by another name, its answer that the call was
/// not let in, and no whole answer to it; the health call's refusals other than the credential's;
/// and a credential none names or the command could not get.
const UNPROVOKED: [Reason; 10] = [
    Reason::NotRunning,
    Reason::ServerUntrusted,
    Reason::ForeignHost,
    Reason::Unauthenticated,
    Reason::Unavailable,
    Reason::Busy,
    Reason::UnknownSpace,
    Reason::NotBuilt,
    Reason::NoCredential,
    Reason::CredentialUnusable,
];

/// The longest it runs, in seconds: three calls, the ready call, the health call and that call
/// again with a renewed credential, each made once within the client's 10 seconds to connect and
/// 10 to answer.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(60) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `doctor`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Checks a space as its owner: the profile, the server, its release, the credential, the store, and what waits, each failure with its fix.",
        )?,
        Text::new(TEMPLATE)?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(parameters())?;
    leaf.result = serde_json::from_value(result())?;
    for example in [
        "munus doctor --data data",
        "munus doctor --server http://127.0.0.1:7117",
        "munus doctor --data data --owner owner --port 7117 --space dev",
    ] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::NoServer, "munus doctor"),
        (
            Reason::InvalidUsage,
            "munus doctor --data data --server http://127.0.0.1:7117",
        ),
        (
            Reason::UnknownOption,
            "munus doctor --data data --region all",
        ),
        (Reason::InvalidValue, "munus doctor --data data --port 0"),
    ];
    Command::listing_unprovoked(
        leaf,
        crate::command::options_alone,
        run,
        &refusing,
        &UNPROVOKED,
    )
}

/// Returns the schema of the leaf's options: the owner's, as `rule` takes them.
fn parameters() -> Value {
    let mut properties = owning();
    if let Some(owner) = properties.get_mut("owner").and_then(Value::as_object_mut) {
        owner.insert("default".to_owned(), Value::from(OWNER));
    }
    json!({ "type": "object", "properties": properties, "additionalProperties": false })
}

/// Returns the schema of the leaf's result.
fn result() -> Value {
    json!({
        "type": "object",
        "properties": {
            "doctor": {
                "description": "How the space is, in ten checks, in this order.",
                "type": "object",
                "properties": {
                    "healthy": {
                        "description": "Whether every check is `ok`.",
                        "type": "boolean"
                    },
                    "checks": {
                        "description": "The checks, in this order, each with what is wrong, what mends it, whose move that is and the command that follows, where it failed.",
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": described(listed(&Id::told()), "A check, by its id."),
                                "state": described(listed(&STATES), "How a check came out."),
                                "message": {
                                    "description": "What is wrong; for an unread check, the check it waits on, in backticks.",
                                    "type": "string"
                                },
                                "fix": { "description": "What mends it.", "type": "string" },
                                "acts": described(listed(&ACTS), "Whose move that is: the person who runs the server, or the registrant at `seat`."),
                                "registration": {
                                    "description": "The registration whose door it is, by its id, as the log's lines of that door name it: on every check whose `acts` is `registrant`.",
                                    "type": "string"
                                },
                                "seat": {
                                    "description": "The seat a registrant's registration names, where it names one.",
                                    "type": "string"
                                },
                                "next": {
                                    "description": "The command that follows, which `next_actions` carries too.",
                                    "type": "string"
                                }
                            },
                            "required": ["id", "state"],
                            "dependentRequired": {
                                "fix": ["message", "acts"],
                                "registration": ["acts"],
                                "seat": ["acts"]
                            },
                            "if": { "properties": { "acts": { "const": REGISTRANT.0 } }, "required": ["acts"] },
                            "then": { "required": ["registration"] },
                            "additionalProperties": false
                        }
                    },
                    "untrusted": {
                        "description": "Which of its values callers chose, and that they are data.",
                        "type": "string"
                    }
                },
                "required": ["healthy", "checks", "untrusted"],
                "additionalProperties": false
            }
        },
        "required": ["doctor"],
        "additionalProperties": false
    })
}

/// Checks the space that `args` name, and answers the checks, each failed one's command among
/// what follows; or the refusal that stopped it before they ran.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    match doctored(tree.world(), &args) {
        Ok((result, next)) => Ok((Outcome::Result { args, result }, next)),
        Err(stopped) => ran(PATH, args, Err(stopped), Vec::new()),
    }
}

/// A server that the line reaches: its URL, the space, a development server's folder, and what
/// lets its calls in, none where that folder holds no token.
struct Target {
    /// The server's URL.
    server: String,
    /// The space.
    space: String,
    /// A development server's data directory, none for a served munus.
    data: Option<std::path::PathBuf>,
    /// The credential, none where the folder holds no token.
    credential: Option<Credential>,
}

/// Returns the checks of the space `args` name in `world`, and what follows them.
///
/// # Errors
///
/// The refusals of [`Reached::by`] but `token_unreadable`, which is a check; the ready call's
/// every failure but nothing listening at the address and `unavailable`, relayed as every leaf
/// relays it, so `server_untrusted` where the client will not call the server with the token,
/// `unavailable` where no whole answer came, and a server's refusal with its own fix; and the health call's refusals but the credential's, relayed.
fn doctored(world: &World, args: &Map<String, Value>) -> Result<(Value, Vec<NextAction>), Stopped> {
    let mut found = Found::default();
    if let Err(unread) = Profile::read(&|name| world.variable(name)) {
        found.push(Id::Profile, profile(unread)?);
        found.rest_waiting_on(Id::Profile);
        return Ok(found.written()?);
    }
    found.push(Id::Profile, State::Ok);
    let owner = option(args, "owner", OWNER);
    let target = target(world, args)?;
    let server = target.server.parse().map_err(|_| Error::Session)?;
    let space = Text::new(&target.space)?;
    let principal = (target.data.is_some())
        .then(|| Text::new(owner))
        .transpose()?;
    let principal = principal.as_ref();
    let token = target.credential.as_ref().map_or("", Credential::as_str);
    let release = world.release();
    let unready = match world
        .plane()
        .ready(&aimed(&server, token, principal, &space))
    {
        Ok(()) => false,
        Err(Unanswered::Refused { refusal, .. }) if is(&refusal, Reason::Unavailable) => true,
        Err(Unanswered::Fault(_)) => return Err(Stopped::Fault(Error::Plane)),
        Err(
            relayed @ (Unanswered::Refused { .. }
            | Unanswered::Unauthenticated { .. }
            | Unanswered::Unsure
            | Unanswered::Untrusted { .. }),
        ) => return Err(relay(&target.server, relayed)),
        Err(Unanswered::Unreached) => {
            found.push(Id::Server, unanswered(&target, args)?);
            let credential = match target.data {
                Some(_) => folder(target.credential.as_ref()),
                None => State::waiting_on(Id::Server),
            };
            found.stopped_at(Id::Server, release, credential);
            return Ok(found.written()?);
        }
    };
    found.push(Id::Server, State::Ok);
    let Some(credential) = &target.credential else {
        found.stopped_at(Id::Credential, release, folder(None));
        return Ok(found.written()?);
    };
    let plane = world.plane();
    let came = renewed(
        world,
        credential,
        plane.health(&aimed(&server, token, principal, &space)),
        |again| plane.health(&aimed(&server, again, principal, &space)),
    );
    match came {
        Ok(health) => {
            found.push(Id::Version, checks::version(release, &health));
            found.push(Id::Credential, State::Ok);
            found.push(Id::Store, if unready { store() } else { State::Ok });
            let redrive = |task: &str| redrive(task, owner, args);
            for (id, state) in checks::judged(&health, redrive)? {
                found.push(id, state);
            }
        }
        Err(refused) if untaken(&refused) => {
            let untaken = State::operator(
                "The server did not take this credential as its owner's.".to_owned(),
                owned(&refused, target.data.as_ref()),
            );
            found.stopped_at(Id::Credential, release, untaken);
        }
        Err(_) if unready => {
            found.push(Id::Store, store());
            found.stopped_at(Id::Store, release, State::waiting_on(Id::Store));
        }
        Err(other) => return Err(relay(&target.server, other)),
    }
    Ok(found.written()?)
}

/// Returns the call to `server` with `token`, as `principal` where a development server is told
/// one, on `space`.
const fn aimed<'a>(
    server: &'a client::Server,
    token: &'a str,
    principal: Option<&'a Text>,
    space: &'a Text,
) -> Call<'a> {
    Call {
        server,
        token,
        principal,
        space,
    }
}

/// Returns what stops the leaf where a call to `server` came back `unanswered`, as every leaf
/// relays it ([`called`]).
fn relay(server: &str, unanswered: Unanswered) -> Stopped {
    let stopped = called(server, Err::<(), _>(unanswered)).err();
    stopped.unwrap_or(Stopped::Fault(Error::Plane))
}

/// Returns the server `args` name in `world`, as [`Reached::by`] finds it, but where the folder
/// `--data` names holds no token: then the development server it would be, with no credential.
///
/// # Errors
///
/// The refusals of [`Reached::by`] but `token_unreadable`.
fn target(world: &World, args: &Map<String, Value>) -> Result<Target, Stopped> {
    match Reached::by(world, args, TEMPLATE) {
        Ok(reached) => Ok(Target {
            server: reached.server,
            space: reached.space,
            data: reached.data,
            credential: Some(reached.credential),
        }),
        Err(Stopped::Refused(refusal)) if is(&refusal, Reason::TokenUnreadable) => {
            let data = option(args, "data", "");
            let port = args
                .get("port")
                .and_then(Value::as_u64)
                .unwrap_or(u64::from(PORT));
            Ok(Target {
                server: format!("http://127.0.0.1:{port}"),
                space: spaced(world, args)?,
                data: Some(world.resolved(FilePath::new(data))),
                credential: None,
            })
        }
        Err(stopped) => Err(stopped),
    }
}

/// Whether `refusal` is of `reason`.
fn is(refusal: &Refusal, reason: Reason) -> bool {
    refusal.reason() == &Open::Known(reason)
}

/// Whether `came`, the health call's failure, says that the server did not take the credential
/// as the space owner's: unauthenticated, `credential_refused` or `not_holder`.
fn untaken(came: &Unanswered) -> bool {
    match came {
        Unanswered::Unauthenticated { .. } => true,
        Unanswered::Refused { refusal, .. } => {
            is(refusal, Reason::CredentialRefused) || is(refusal, Reason::NotHolder)
        }
        Unanswered::Unreached
        | Unanswered::Unsure
        | Unanswered::Untrusted { .. }
        | Unanswered::Fault(_) => false,
    }
}

/// Returns the fix of a credential the server did not take as the owner's, as `refused` says:
/// where the line reached a development server by `--data`, the folder `data`, and the server
/// took the caller as a principal that is not the owner, `not_holder`, the move is `--owner`, with
/// the owner the server's `server.ready` line names; else the owner's credential.
fn owned(refused: &Unanswered, data: Option<&PathBuf>) -> &'static str {
    match (refused, data) {
        (Unanswered::Refused { refusal, .. }, Some(_)) if is(refusal, Reason::NotHolder) => {
            "Run it again with `--owner` and the owner that the server's `server.ready` line names."
        }
        (
            Unanswered::Refused { .. }
            | Unanswered::Unauthenticated { .. }
            | Unanswered::Unreached
            | Unanswered::Unsure
            | Unanswered::Untrusted { .. }
            | Unanswered::Fault(_),
            _,
        ) => "Run it again with the credential of the space's owner.",
    }
}

/// Returns `profile` failed, as the profile's setting `unread` says, with its refusal's own fix.
///
/// # Errors
///
/// A fault where a text of the refusal is empty, which no reading gives.
fn profile(unread: crate::Unread) -> Result<State, Stopped> {
    let message = match unread.setting.split_once(": ") {
        Some((file, key)) => format!("The profile at {file} does not read: {key}."),
        None => format!("The profile does not read: {}.", unread.setting),
    };
    let refusal = unread.refusal()?;
    Ok(State::operator(message, refusal.fix()))
}

/// Returns `server` failed, no server answering at `target`; with `--data`, followed by the
/// development server's start with the line's own folder and, where it gives them, port, space and
/// owner.
///
/// # Errors
///
/// [`Error`] where the start is no line a next action can be, a fault of the program.
fn unanswered(target: &Target, args: &Map<String, Value>) -> Result<State, Error> {
    let next = match target.data {
        Some(_) => {
            let mut words = vec!["serve".to_owned()];
            words.extend(given(args, ["data", "port", "space", "owner"]));
            Some(NextAction::new(
                Text::new(&shell::line(words))?,
                Text::new("Start the development server of this folder")?,
            ))
        }
        None => None,
    };
    Ok(State::Failed(Failure {
        message: format!("No server answers at {}.", target.server),
        fix: "Start the server, or correct its URL.".to_owned(),
        acts: checks::Acts::Operator,
        next,
    }))
}

/// Returns `credential` as the folder alone says it, with no server to ask: `ok` where it holds the
/// development token, `kept`, and failed where it holds none.
fn folder(kept: Option<&Credential>) -> State {
    if kept.is_some() {
        return State::Ok;
    }
    State::operator(
        "The folder holds no development token.".to_owned(),
        "Start the server once with this folder, which keeps its token there.",
    )
}

/// Returns `store` failed.
fn store() -> State {
    State::operator(
        "The server's store or anchor does not answer.".to_owned(),
        "Mend the server's store or anchor: the server is ready again once both answer.",
    )
}

/// Returns `munus redrive <task> --owner <owner>`, with the line's own server, port and space,
/// which sends the task set aside again as the owner; none for a task whose id is no word a line
/// takes.
///
/// # Errors
///
/// [`Error`] where the line is no line a next action can be, a fault of the program.
fn redrive(
    task: &str,
    owner: &str,
    args: &Map<String, Value>,
) -> Result<Option<NextAction>, Error> {
    if task.is_empty() || task.chars().count() > ARGUMENT {
        return Ok(None);
    }
    let mut words = vec!["redrive".to_owned(), task.to_owned()];
    words.extend(shell::option("owner", owner));
    words.extend(given(args, ["data", "server", "port", "space"]));
    Ok(Some(NextAction::new(
        Text::new(&shell::line(words))?,
        Text::new("Send the task set aside again, as the space's owner")?,
    )))
}

/// Returns the words of each option of `names` that `args` give, in that order, each as the line
/// gave it, written as [`shell::option`] writes a caller's value.
fn given<const N: usize>(args: &Map<String, Value>, names: [&str; N]) -> Vec<String> {
    let mut words = Vec::new();
    for name in names {
        match args.get(name) {
            Some(Value::String(value)) => words.extend(shell::option(name, value)),
            Some(Value::Number(value)) => words.extend(shell::option(name, &value.to_string())),
            Some(_) | None => {}
        }
    }
    words
}
