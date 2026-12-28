// SPDX-License-Identifier: Apache-2.0
//! What the edge refuses a call for ([`Refused`]), each as A2A's error: its class ([`Kind`]), its
//! message and its details.
//!
//! An error of A2A's own carries its name as A2A's `ErrorInfo` does (A2A 1.0, §9.5, §11.6), munus's
//! reason beside it in `metadata` where there is one. An error that is none of A2A's, such as a store
//! that does not answer, carries munus's reason as that `ErrorInfo`'s, under munus's own domain. The
//! message is munus's text: what happened, then what to do.

use machine::{Failed, Refuses, Unidentified, Worded};
use serde_json::{Value, json};
use wire::{Open, Reason, Text};

use crate::facing::Declares;
use crate::operation::Operation;

mod kind;

use kind::kind_of;
pub(crate) use kind::{Kind, ROWS};

/// The domain of A2A's own errors.
const A2A: &str = "a2a-protocol.org";

/// The domain of munus's reasons.
const MUNUS: &str = "munus";

/// The most characters of a caller's own text, or of the plane's words, that an error carries.
const SAID: usize = 512;

/// What a call is told where its path can be no agent's.
const NO_AGENT: &str = "No agent is at this path. An agent's URL is `/a2a/<space>/<role>/<key>`, the key one escaped segment, and its card is under it, at `/.well-known/agent-card.json`.";

/// What the edge refuses a call for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// Its path can be no agent's.
    NoAgent,
    /// JSON-RPC calls no operation so: the name, as it came.
    NoMethod(String),
    /// No operation is at its path, under an agent's URL: the path, as it came. A key's `/` written
    /// as it is comes here, the path then one segment too long for the agent it names.
    NoOperation(String),
    /// Its path takes another method, each it takes named.
    WrongMethod(String),
    /// It speaks another version of A2A, or states none.
    Version,
    /// Its principal has no seat.
    Unseated,
    /// What was sent is no JSON: what the reader said.
    Unparsed(String),
    /// It is no JSON-RPC request: why.
    InvalidRequest(&'static str),
    /// The field named is not in its form: why.
    InvalidParameters(&'static str, String),
    /// The caller is shown no task of that id at this agent.
    TaskNotFound,
    /// A part names a media type, this one, that the agent's card does not say it reads.
    ContentType(String),
    /// The operation, this one, names a task that has ended.
    Ended(Operation),
    /// The caller could not take its seat for this reason, `undeclared` or `not_eligible`, of its
    /// role, this one, which what is named here declares.
    Untaken(Reason, Text, Declares),
    /// The edge does not serve the operation.
    Unserved(Operation),
    /// One of munus's reasons, with what varies of it, where it says any.
    Munus(Reason, Option<String>),
    /// A call to be held was not, munus's `busy`, for this reason: the held calls take their whole
    /// share of the connections, or the server drains.
    Unheld(listen::Unheld),
}

/// A refusal as both bindings write it: its class, its message and its details, each object with its
/// `@type`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Error {
    /// Its class.
    pub(crate) kind: Kind,
    /// What happened, then what to do.
    pub(crate) message: String,
    /// Its details.
    pub(crate) details: Vec<Value>,
}

impl Refused {
    /// Returns the refusal as both bindings write it.
    pub(crate) fn error(&self) -> Error {
        let (kind, message) = match self {
            Self::NoAgent => (Kind::MethodNotFound, NO_AGENT.to_owned()),
            Self::NoMethod(named) => (
                Kind::MethodNotFound,
                format!("A2A 1.0 has no operation `{}`. Call one that its specification names.", cut(named)),
            ),
            Self::NoOperation(path) => (Kind::MethodNotFound, no_operation(path)),
            Self::WrongMethod(taken) => (
                Kind::WrongMethod,
                format!("This path takes another method. Call it with {taken}."),
            ),
            Self::Version => (
                Kind::VersionNotSupported,
                "This agent speaks A2A 1.0 alone. State it: the header `A2A-Version: 1.0`. A call that states no version speaks 0.3.".to_owned(),
            ),
            Self::Unseated => (
                Kind::Denied,
                "The caller may not call agents here. Ask whoever runs this server to let it in.".to_owned(),
            ),
            Self::Unparsed(said) => (
                Kind::Unparsed,
                format!("What was sent is no JSON: {}. Send a JSON-RPC 2.0 request.", cut(said)),
            ),
            Self::InvalidRequest(why) => (
                Kind::InvalidRequest,
                format!("What was sent is no JSON-RPC 2.0 request: {why}."),
            ),
            Self::InvalidParameters(field, why) => (
                Kind::InvalidParameters,
                format!("`{field}` is not in its form: {}.", cut(why)),
            ),
            Self::TaskNotFound => (
                Kind::TaskNotFound,
                "No task of that id is yours at this agent. Read the id from the answer that gave it, at the same agent's URL.".to_owned(),
            ),
            Self::ContentType(media) => (
                Kind::ContentTypeNotSupported,
                format!("This agent does not read `{}`, by its card. Send parts of a media type its card's `defaultInputModes` names, or none.", cut(media)),
            ),
            Self::Ended(Operation::CancelTask) => (
                Kind::TaskNotCancelable,
                "This task has ended, and cannot be canceled. Read it to learn how it ended.".to_owned(),
            ),
            Self::Ended(Operation::SubscribeToTask) => (
                Kind::UnsupportedOperation,
                "This task has ended, and has no more changes to stream. Read it with `GetTask` to learn how it ended.".to_owned(),
            ),
            Self::Ended(_) => (
                Kind::UnsupportedOperation,
                "This task has ended, and takes no more messages. Send without `taskId` to start another.".to_owned(),
            ),
            Self::Untaken(reason, role, declares) => (Kind::Denied, untaken(*reason, role, *declares)),
            Self::Unserved(Operation::PushNotifications) => (
                Kind::PushNotificationNotSupported,
                "This agent sends no push notifications, as its card says. Read the task again instead.".to_owned(),
            ),
            Self::Unserved(operation) => (
                Kind::UnsupportedOperation,
                format!("This server does not serve `{operation:?}` over A2A. It serves an agent's card, `SendMessage`, `SendStreamingMessage`, `GetTask`, `SubscribeToTask` and `CancelTask`."),
            ),
            Self::Unheld(listen::Unheld::Full) => (
                kind_of(Reason::Busy),
                "This agent holds as many calls open as it can now. Send again in a second, or ask to be answered at once (`returnImmediately`) and read the task with `GetTask`.".to_owned(),
            ),
            Self::Unheld(listen::Unheld::Draining(_)) => (
                kind_of(Reason::Busy),
                "This server is stopping, and holds no call open while it does. Send again once it has stopped, after the seconds `Retry-After` gives, or ask to be answered at once (`returnImmediately`) and read the task with `GetTask`.".to_owned(),
            ),
            Self::Munus(reason, _) => (
                kind_of(*reason),
                format!("{} {}", reason.message(), reason.fix()),
            ),
        };
        Error {
            details: self.details(kind),
            kind,
            message,
        }
    }

    /// Returns the details of the refusal, of the class `kind`.
    fn details(&self, kind: Kind) -> Vec<Value> {
        let (_, _, _, named) = kind.written();
        let munus = match self {
            Self::Munus(reason, said) => Some((reason.name(), said)),
            Self::Untaken(reason, _, _) => Some((reason.name(), &None)),
            Self::Unheld(_) => Some((Reason::Busy.name(), &None)),
            Self::InvalidParameters(field, why) => {
                return vec![json!({
                    "@type": "type.googleapis.com/google.rpc.BadRequest",
                    "fieldViolations": [{ "field": field, "description": cut(why) }]
                })];
            }
            Self::NoAgent
            | Self::NoMethod(_)
            | Self::NoOperation(_)
            | Self::WrongMethod(_)
            | Self::Version
            | Self::Unseated
            | Self::Unparsed(_)
            | Self::InvalidRequest(_)
            | Self::TaskNotFound
            | Self::ContentType(_)
            | Self::Ended(_)
            | Self::Unserved(_) => None,
        };
        let mut metadata = serde_json::Map::new();
        if let Some((reason, said)) = &munus {
            metadata.insert("reason".to_owned(), json!(reason));
            if let Some(said) = said {
                metadata.insert("said".to_owned(), json!(cut(said)));
            }
        }
        let (reason, domain) = match (named, &munus) {
            (Some(named), _) => (named.to_owned(), A2A),
            (None, Some((reason, _))) => (reason.to_uppercase(), MUNUS),
            (None, None) => return Vec::new(),
        };
        vec![json!({
            "@type": "type.googleapis.com/google.rpc.ErrorInfo",
            "reason": reason,
            "domain": domain,
            "metadata": metadata
        })]
    }
}

impl From<Unidentified> for Refused {
    /// Returns the refusal of a call the identity seam found no principal for.
    fn from(unidentified: Unidentified) -> Self {
        match unidentified {
            Unidentified::Unauthenticated => Self::Munus(Reason::Unauthenticated, None),
            Unidentified::Unstated(said) => Self::Munus(Reason::Malformed, Some(said)),
            Unidentified::Refused(check) => {
                Self::Munus(Reason::TokenRefused, Some(check.word().to_owned()))
            }
            Unidentified::Unavailable(issuer) => Self::Munus(Reason::KeysUnavailable, Some(issuer)),
        }
    }
}

impl From<&Failed> for Refused {
    /// Returns what the edge answers a call the machine took to no answer: no word of a fault; a
    /// check that refuses as the act it stopped words it, by the plane's reason alone, `malformed`
    /// with its words, or not built.
    fn from(failed: &Failed) -> Self {
        match failed {
            Failed::NotBuilt(stop)
            | Failed::Refuses(Refuses {
                words: stop,
                worded: Worded::NotBuilt,
                ..
            }) => Self::Munus(Reason::NotBuilt, Some(stop.clone())),
            Failed::Refuses(Refuses {
                words,
                worded: Worded::Malformed,
                ..
            }) => Self::Munus(Reason::Malformed, Some(words.clone())),
            Failed::Refuses(Refuses {
                worded: Worded::Refused(refusal),
                ..
            }) => match refusal.reason() {
                Open::Known(reason) => Self::Munus(*reason, None),
                Open::Unknown(_) => Self::Munus(Reason::InternalError, None),
            },
            Failed::PutBack(_) | Failed::Unsure(_) => Self::Munus(Reason::Unavailable, None),
            Failed::Store(error) => match error.code() {
                "unavailable" => Self::Munus(Reason::Unavailable, None),
                "not_built" => Self::Munus(Reason::NotBuilt, Some(error.to_string())),
                _ => Self::Munus(Reason::InternalError, None),
            },
            Failed::Fault(_) => Self::Munus(Reason::InternalError, None),
        }
    }
}

/// Returns what a caller is told that could not take a seat of `role` for `reason`, and what
/// declares the role, as `declares` says.
fn untaken(reason: Reason, role: &Text, declares: Declares) -> String {
    let role = role.as_str();
    let (happened, eligible) = if reason == Reason::NotEligible {
        (
            format!("The role `{role}`, which this caller acts under, does not admit it."),
            "admit it in the role's `eligible`",
        )
    } else {
        (
            format!(
                "The role `{role}`, which this caller acts under, is not declared in this space."
            ),
            "declare it",
        )
    };
    let or = match declares {
        Declares::Charter => String::new(),
        Declares::CharterOrRule => {
            format!(
                ", or with `munus rule {role} --eligible any --scope key` (`--port`, `--data` or `--server`)"
            )
        }
    };
    format!(
        "{happened} Ask whoever runs this server to {eligible}, in its settings' `charter.roles`{or}."
    )
}

/// Returns what a caller is told whose path, `path`, goes on under an agent's URL where no
/// operation is: as where a key's `/` is written as it is, which makes the path one segment too
/// long for the agent it names.
fn no_operation(path: &str) -> String {
    format!(
        "No operation of A2A 1.0 is at `{}`. Under an agent's URL, `/a2a/<space>/<role>/<key>`, are its card and the operations' paths alone; its key is one segment, a `/` in it written `%2F`, as `/a2a/<space>/agent/team%2Fana` for the key `team/ana`.",
        cut(path)
    )
}

/// Returns `said`, or its first [`SAID`] characters and the mark of a cut where it is longer.
fn cut(said: &str) -> String {
    match said.char_indices().nth(SAID) {
        Some((end, _)) => format!("{}…", said.get(..end).unwrap_or_default()),
        None => said.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wire::Reason;

    use super::{Kind, Refused};
    use crate::operation::Operation;

    /// An error of A2A's own carries its name under A2A's domain, munus's reason beside it; another
    /// carries munus's reason under munus's; and each message says what to do.
    ///
    /// Scenario: a task not found; a call not built, which says what; a store that does not answer;
    /// a version not spoken; a field out of its form; a caller with no seat; and an operation not
    /// served, and one on push notifications (A2A 1.0, §5.4, §9.5, §11.6).
    ///
    /// Expected behavior:
    /// - each one's class is A2A's, and its details are asserted whole;
    /// - the message of munus's own reason is its message and its fix.
    #[test]
    fn an_error_says_a2a_s_name_and_munus_s_reason() {
        let info = |reason: &str, domain: &str, metadata: serde_json::Value| {
            vec![json!({
                "@type": "type.googleapis.com/google.rpc.ErrorInfo",
                "reason": reason, "domain": domain, "metadata": metadata
            })]
        };
        let a2a = "a2a-protocol.org";
        let cases = [
            (
                Refused::TaskNotFound,
                Kind::TaskNotFound,
                info("TASK_NOT_FOUND", a2a, json!({})),
            ),
            (
                Refused::Munus(Reason::NotBuilt, Some("a set".to_owned())),
                Kind::UnsupportedOperation,
                info(
                    "UNSUPPORTED_OPERATION",
                    a2a,
                    json!({ "reason": "not_built", "said": "a set" }),
                ),
            ),
            (
                Refused::Munus(Reason::Unavailable, None),
                Kind::Unavailable,
                info("UNAVAILABLE", "munus", json!({ "reason": "unavailable" })),
            ),
            (
                Refused::Version,
                Kind::VersionNotSupported,
                info("VERSION_NOT_SUPPORTED", a2a, json!({})),
            ),
            (
                Refused::InvalidParameters("id", "it is not given".to_owned()),
                Kind::InvalidParameters,
                vec![json!({
                    "@type": "type.googleapis.com/google.rpc.BadRequest",
                    "fieldViolations": [{ "field": "id", "description": "it is not given" }]
                })],
            ),
            (Refused::Unseated, Kind::Denied, Vec::new()),
            (
                Refused::Unserved(Operation::SendMessage),
                Kind::UnsupportedOperation,
                info("UNSUPPORTED_OPERATION", a2a, json!({})),
            ),
            (
                Refused::Unserved(Operation::PushNotifications),
                Kind::PushNotificationNotSupported,
                info("PUSH_NOTIFICATION_NOT_SUPPORTED", a2a, json!({})),
            ),
        ];

        for (refused, kind, details) in cases {
            let error = refused.error();
            assert_eq!((error.kind, error.details), (kind, details), "{refused:?}");
        }
        let busy = Refused::Munus(Reason::Unavailable, None).error().message;
        let due = format!(
            "{} {}",
            Reason::Unavailable.message(),
            Reason::Unavailable.fix()
        );
        assert_eq!(busy, due);
    }
}
