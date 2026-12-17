// SPDX-License-Identifier: Apache-2.0
//! Why a call to an agent came to no answer of its operation: one closed sum, the same from both
//! bindings. What the agent answered is read into it here and nowhere else, so a caller decides by
//! the case what to do next, and reads no code, no reason and no status.
//!
//! Only an agent out of reach may be called again: no connection, one that was cut, 408, 429, a
//! 5xx, and JSON-RPC's `-32603`. Every other refusal is for good, an answer over the bound on its
//! size and one in no shape of A2A's among them: the same call would come to the same.
//!
//! What a case shows for a log names the failure by A2A's own names, by numbers and by places in
//! the answer, never by a text of the agent's: its words are its sender's alone.

use std::fmt;
use std::net::IpAddr;

use a2a::error_code;
use egress::{Answer, Unanswered};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::binding::Binding;

/// Why a call to an agent came to no answer of its operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    /// The agent knows no task of the id the call named.
    Unknown,
    /// Refused for good: the same call would come to the same.
    ForGood(ForGood),
    /// The agent did not take the credential, or there was none to present.
    Credential(Credential),
    /// Out of reach: the same call may be answered later.
    Away(Away),
    /// No call was made: the policy refuses every address the agent's host resolves to, this one
    /// first, or calls it over `https` alone.
    Barred(IpAddr),
}

/// What makes a refusal one for good.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForGood {
    /// The agent refused the call.
    Refused {
        /// What names its refusal.
        named: Named,
        /// What the agent said of it, for whoever sent the message and for no log.
        said: Option<String>,
    },
    /// The answer is larger than the bound on an answer.
    TooLarge,
    /// The answer is not what the operation answers.
    Unreadable {
        /// What it should be, in words, as `a task`.
        wanted: &'static str,
        /// Where its reader stopped, none where it read it to its end and found none.
        at: Option<Place>,
    },
    /// The interface's URL is not one that is called.
    Uncallable,
}

/// A place in an answer: its line and its column, each from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The line.
    pub line: usize,
    /// The column.
    pub column: usize,
}

/// What names an agent's refusal: never a text of the agent's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    /// A2A's or JSON-RPC's own name of the error (A2A 1.0, §5.4), as `UNSUPPORTED_OPERATION`.
    Error(&'static str),
    /// A code of JSON-RPC's that neither names.
    Code(i64),
    /// An HTTP status, where the answer names no error.
    Status(u16),
}

impl fmt::Display for Named {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Error(name) => formatter.write_str(name),
            Self::Code(code) => write!(formatter, "JSON-RPC error {code}"),
            Self::Status(status) => write!(formatter, "HTTP {status}"),
        }
    }
}

/// How a credential came to nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Credential {
    /// The agent refused it: 401 or 403.
    Refused,
    /// It could not be read from its file, or holds what a header cannot carry: no call was made.
    Unread,
}

/// How an agent is out of reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Away {
    /// No whole answer came, as `egress` says.
    Unanswered(Unanswered),
    /// The agent, or what stands before it, answered that it cannot now.
    Said(Named),
}

impl fmt::Display for Failed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => formatter.write_str("the agent knows no such task"),
            Self::ForGood(why) => write!(formatter, "{why}"),
            Self::Credential(Credential::Refused) => {
                formatter.write_str("the agent refused its credential")
            }
            Self::Credential(Credential::Unread) => {
                formatter.write_str("the agent's credential could not be read")
            }
            Self::Away(Away::Unanswered(unanswered)) => {
                write!(formatter, "unreached: {}", kind(unanswered))
            }
            Self::Away(Away::Said(named)) => write!(formatter, "unreached: {named}"),
            Self::Barred(_) => formatter.write_str("unreached: forbidden"),
        }
    }
}

impl fmt::Display for ForGood {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused { named, .. } => write!(formatter, "refused: {named}"),
            Self::TooLarge => formatter.write_str("the agent's answer is too large"),
            Self::Unreadable { wanted, at } => {
                write!(formatter, "the agent's answer is not {wanted}")?;
                at.map_or(Ok(()), |Place { line, column }| {
                    write!(formatter, ": line {line}, column {column}")
                })
            }
            Self::Uncallable => formatter.write_str("the agent's URL is not one that is called"),
        }
    }
}

/// Returns the kind of `unanswered`, in a word, naming no header and nothing the agent said.
const fn kind(unanswered: &Unanswered) -> &'static str {
    match unanswered {
        Unanswered::Address(_) => "address",
        Unanswered::Scheme(_) => "scheme",
        Unanswered::Unencrypted(_) => "unencrypted",
        Unanswered::Untrusted => "untrusted",
        Unanswered::Unresolved => "unresolved",
        Unanswered::Forbidden(_) => "forbidden",
        Unanswered::Unreached => "unreached",
        Unanswered::TimedOut => "timed_out",
        Unanswered::TooLarge => "too_large",
        Unanswered::Broken => "broken",
        Unanswered::Header(_) => "header",
    }
}

impl From<Unanswered> for Failed {
    fn from(unanswered: Unanswered) -> Self {
        match unanswered {
            Unanswered::Forbidden(address) | Unanswered::Unencrypted(address) => {
                Self::Barred(address)
            }
            Unanswered::TooLarge => Self::ForGood(ForGood::TooLarge),
            Unanswered::Address(_) | Unanswered::Scheme(_) => Self::ForGood(ForGood::Uncallable),
            Unanswered::Header(_) => Self::Credential(Credential::Unread),
            Unanswered::Untrusted
            | Unanswered::Unresolved
            | Unanswered::Unreached
            | Unanswered::TimedOut
            | Unanswered::Broken => Self::Away(Away::Unanswered(unanswered)),
        }
    }
}

/// What a call asked, as far as its answer is read by it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Asked {
    /// The binding it was made in.
    pub(crate) binding: Binding,
    /// What it named.
    pub(crate) on: On,
    /// What its operation answers, in words, as `a task`.
    pub(crate) wanted: &'static str,
}

/// What a call named of the agent's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum On {
    /// A task, so that a 404 says the agent knows it not.
    ATask,
    /// No task: a new message, or the card.
    Nothing,
}

/// An answer of JSON-RPC 2.0, its `result` read as `T` where it stands, so that a fault in it
/// keeps its place.
#[derive(Deserialize)]
#[serde(bound = "T: DeserializeOwned")]
struct Envelope<T> {
    /// The operation's answer, where it has one.
    #[serde(default = "Option::default")]
    result: Option<T>,
    /// The error, where it has one, which [`Said`] reads.
    #[serde(default)]
    error: Option<IgnoredAny>,
}

/// Returns what `answer` says to the call `asked`, read as `T`.
///
/// # Errors
///
/// The [`Failed`] it comes to, where it is no `T`.
pub(crate) fn read<T: DeserializeOwned>(asked: Asked, answer: &Answer) -> Result<T, Failed> {
    if answer.status != 200 {
        return Err(refused(asked, answer));
    }
    let unreadable = |fault: &serde_json::Error| {
        Failed::ForGood(ForGood::Unreadable {
            wanted: asked.wanted,
            at: (fault.line() > 0).then(|| Place {
                line: fault.line(),
                column: fault.column(),
            }),
        })
    };
    match asked.binding {
        Binding::Rest => serde_json::from_slice(&answer.body).map_err(|fault| unreadable(&fault)),
        Binding::JsonRpc => {
            let envelope: Envelope<T> =
                serde_json::from_slice(&answer.body).map_err(|fault| unreadable(&fault))?;
            match envelope {
                Envelope {
                    error: None,
                    result: Some(result),
                } => Ok(result),
                Envelope { error: Some(_), .. } => Err(refused(asked, answer)),
                Envelope { .. } => Err(Failed::ForGood(ForGood::Unreadable {
                    wanted: asked.wanted,
                    at: None,
                })),
            }
        }
    }
}

/// Returns what `answer`, which is not the operation's, says to the call `asked`: by its status
/// where that is about the credential; else by the error it names; else by its status.
fn refused(asked: Asked, answer: &Answer) -> Failed {
    let Said {
        code,
        named,
        message,
    } = Said::read(asked.binding, &answer.body);
    let for_good = |named| {
        Failed::ForGood(ForGood::Refused {
            named,
            said: message,
        })
    };
    match (answer.status, named) {
        (401 | 403, _) => Failed::Credential(Credential::Refused),
        (_, Some((error_code::TASK_NOT_FOUND, _))) => Failed::Unknown,
        (_, Some((error_code::INTERNAL_ERROR, name))) => {
            Failed::Away(Away::Said(Named::Error(name)))
        }
        (_, Some((_, name))) => for_good(Named::Error(name)),
        (408 | 429 | 500..=599, None) => Failed::Away(Away::Said(Named::Status(answer.status))),
        (404, None) if asked.binding == Binding::Rest && asked.on == On::ATask => Failed::Unknown,
        (200, None) => for_good(Named::Code(code.unwrap_or_default())),
        (status, None) => for_good(Named::Status(status)),
    }
}

/// The error an answer says, as either binding writes it under `error`.
#[derive(Default)]
struct Said {
    /// JSON-RPC's code.
    code: Option<i64>,
    /// The error it names, A2A's or JSON-RPC's own: its code and its name.
    named: Option<(i32, &'static str)>,
    /// What it says in words.
    message: Option<String>,
}

impl Said {
    /// Reads the error of `body`, in `binding`: what it names by the `reason` of its details where
    /// that is one of A2A's, else by JSON-RPC's code.
    fn read(binding: Binding, body: &[u8]) -> Self {
        let Ok(value) = serde_json::from_slice::<Value>(body) else {
            return Self::default();
        };
        let of = |field: &str| value.get("error").and_then(|error| error.get(field));
        let (details, code) = match binding {
            Binding::JsonRpc => (of("data"), of("code").and_then(Value::as_i64)),
            Binding::Rest => (of("details"), None),
        };
        let reason = (details.and_then(Value::as_array).into_iter().flatten())
            .filter_map(|detail| detail.get("reason").and_then(Value::as_str))
            .filter_map(a2a::reason_to_error_code)
            .next_back();
        let known = reason.or_else(|| {
            code.and_then(|code| i32::try_from(code).ok())
                .filter(|code| a2a::reason_to_error_code(a2a::error_reason(*code)) == Some(*code))
        });
        Self {
            code,
            named: known.map(|code| (code, a2a::error_reason(code))),
            message: (of("message").and_then(Value::as_str))
                .filter(|said| !said.is_empty())
                .map(str::to_owned),
        }
    }
}

/// Returns `said` as JSON, the body of a call.
///
/// # Errors
///
/// [`ForGood::Uncallable`] where it is none, which no request of A2A's types is.
pub(crate) fn written<B: Serialize>(said: &B) -> Result<String, Failed> {
    serde_json::to_string(said).map_err(|_| Failed::ForGood(ForGood::Uncallable))
}
