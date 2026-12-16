// SPDX-License-Identifier: Apache-2.0
//! The classes of error as A2A's bindings write them ([`Kind`]), and the table of the one each of
//! munus's reasons is ([`ROWS`]).

use hyper::StatusCode;
use wire::Reason;

/// A class of error as A2A's bindings write it (A2A 1.0, §5.4): its JSON-RPC code, its HTTP status
/// with the name `google.rpc` gives it, and its name where it is one of A2A's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `TaskNotFoundError`.
    TaskNotFound,
    /// `TaskNotCancelableError`.
    TaskNotCancelable,
    /// `PushNotificationNotSupportedError`.
    PushNotificationNotSupported,
    /// `UnsupportedOperationError`.
    UnsupportedOperation,
    /// `ContentTypeNotSupportedError`.
    ContentTypeNotSupported,
    /// `VersionNotSupportedError`.
    VersionNotSupported,
    /// `ExtendedAgentCardNotConfiguredError`.
    ExtendedAgentCardNotConfigured,
    /// What was sent is no JSON.
    Unparsed,
    /// It is no JSON-RPC request.
    InvalidRequest,
    /// No operation is called so.
    MethodNotFound,
    /// What the operation names is not in its form.
    InvalidParameters,
    /// A limit of munus's was met: the same call may pass later.
    Limited,
    /// The caller may not.
    Denied,
    /// The caller is not known.
    Unauthenticated,
    /// The call names another host.
    Misdirected,
    /// The path takes another method.
    WrongMethod,
    /// The call is longer than the edge takes.
    TooLarge,
    /// munus could not answer now: the same call may be answered later.
    Unavailable,
    /// A fault.
    Internal,
}

/// How a class of error is written: its JSON-RPC code, its HTTP status, that status's name, and its
/// name in `ErrorInfo` where it is one of A2A's own.
type Written = (i32, StatusCode, &'static str, Option<&'static str>);

impl Kind {
    /// Returns how it is written.
    pub(crate) const fn written(self) -> Written {
        let ((code, named), (http, status)) = (self.code(), self.http());
        (code, http, status, named)
    }

    /// Returns its JSON-RPC code, and its name where it is one of A2A's own. What neither JSON-RPC
    /// nor A2A has a code for is JSON-RPC's internal error, its details saying what it is.
    const fn code(self) -> (i32, Option<&'static str>) {
        use a2a::error_code as code;
        match self {
            Self::TaskNotFound => (code::TASK_NOT_FOUND, Some("TASK_NOT_FOUND")),
            Self::TaskNotCancelable => (code::TASK_NOT_CANCELABLE, Some("TASK_NOT_CANCELABLE")),
            Self::PushNotificationNotSupported => (
                code::PUSH_NOTIFICATION_NOT_SUPPORTED,
                Some("PUSH_NOTIFICATION_NOT_SUPPORTED"),
            ),
            Self::UnsupportedOperation => {
                (code::UNSUPPORTED_OPERATION, Some("UNSUPPORTED_OPERATION"))
            }
            Self::ContentTypeNotSupported => (
                code::CONTENT_TYPE_NOT_SUPPORTED,
                Some("CONTENT_TYPE_NOT_SUPPORTED"),
            ),
            Self::VersionNotSupported => {
                (code::VERSION_NOT_SUPPORTED, Some("VERSION_NOT_SUPPORTED"))
            }
            Self::ExtendedAgentCardNotConfigured => (
                code::EXTENDED_CARD_NOT_CONFIGURED,
                Some("EXTENDED_AGENT_CARD_NOT_CONFIGURED"),
            ),
            Self::Unparsed => (code::PARSE_ERROR, None),
            Self::InvalidRequest => (code::INVALID_REQUEST, None),
            Self::MethodNotFound => (code::METHOD_NOT_FOUND, None),
            Self::InvalidParameters => (code::INVALID_PARAMS, None),
            Self::Limited
            | Self::Denied
            | Self::Unauthenticated
            | Self::Misdirected
            | Self::WrongMethod
            | Self::TooLarge
            | Self::Unavailable
            | Self::Internal => (code::INTERNAL_ERROR, None),
        }
    }

    /// Returns its HTTP status, and the name `google.rpc` gives that.
    const fn http(self) -> (StatusCode, &'static str) {
        match self {
            Self::TaskNotFound | Self::MethodNotFound => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Self::TaskNotCancelable
            | Self::PushNotificationNotSupported
            | Self::UnsupportedOperation
            | Self::VersionNotSupported
            | Self::ExtendedAgentCardNotConfigured => {
                (StatusCode::BAD_REQUEST, "FAILED_PRECONDITION")
            }
            Self::Unparsed
            | Self::InvalidRequest
            | Self::InvalidParameters
            | Self::ContentTypeNotSupported => (StatusCode::BAD_REQUEST, "INVALID_ARGUMENT"),
            Self::Limited => (StatusCode::TOO_MANY_REQUESTS, "RESOURCE_EXHAUSTED"),
            Self::Denied => (StatusCode::FORBIDDEN, "PERMISSION_DENIED"),
            Self::Unauthenticated => (StatusCode::UNAUTHORIZED, "UNAUTHENTICATED"),
            Self::Misdirected => (StatusCode::MISDIRECTED_REQUEST, "FAILED_PRECONDITION"),
            Self::WrongMethod => (StatusCode::METHOD_NOT_ALLOWED, "UNIMPLEMENTED"),
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "INVALID_ARGUMENT"),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "UNAVAILABLE"),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL"),
        }
    }
}

/// Returns A2A's error for `reason`, by [`ROWS`]; a fault, for a reason it has no row for, which a
/// test holds there is none of.
pub(crate) fn kind_of(reason: Reason) -> Kind {
    (ROWS.iter())
        .find(|(_, reasons)| reasons.contains(&reason))
        .map_or(Kind::Internal, |(kind, _)| *kind)
}

/// A2A's error for each of munus's reasons, each reason in one row. The registry may grow, and is
/// open to every crate but the wire, so no `match` here could ask for a new reason's row: the test
/// of this table does, over every reason there is.
const ROWS: [(Kind, &[Reason]); 13] = [
    (
        Kind::TaskNotFound,
        &[
            Reason::NoSuchFact,
            Reason::NotCustodian,
            Reason::NotOwed,
            Reason::NotHeld,
        ],
    ),
    (
        Kind::UnsupportedOperation,
        &[Reason::Closed, Reason::NotBuilt],
    ),
    (
        Kind::InvalidParameters,
        &[Reason::Malformed, Reason::IdConflict],
    ),
    (
        Kind::Limited,
        &[
            Reason::Pair,
            Reason::Rate,
            Reason::Burst,
            Reason::Repeat,
            Reason::Hops,
            Reason::Cap,
            Reason::Share,
        ],
    ),
    (
        Kind::Denied,
        &[
            Reason::NotHolder,
            Reason::NotEligible,
            Reason::NoPower,
            Reason::Revoked,
            Reason::Undeclared,
            Reason::BuiltIn,
            Reason::Chartered,
            Reason::LimitChartered,
            Reason::OneCopyEach,
            Reason::Full,
            Reason::Superseded,
            Reason::CapacityEnded,
            Reason::Taken,
        ],
    ),
    (
        Kind::Unauthenticated,
        &[Reason::Unauthenticated, Reason::TokenRefused],
    ),
    (Kind::Misdirected, &[Reason::ForeignHost]),
    (
        Kind::MethodNotFound,
        &[Reason::UnknownRoute, Reason::UnknownSpace],
    ),
    (Kind::WrongMethod, &[Reason::WrongMethod]),
    (Kind::TooLarge, &[Reason::TooLarge]),
    (
        Kind::Unavailable,
        &[Reason::Unavailable, Reason::Busy, Reason::KeysUnavailable],
    ),
    // What a command says of itself, of its session or of a start, which no machine answers.
    (
        Kind::Internal,
        &[
            Reason::UnknownCommand,
            Reason::UnknownOption,
            Reason::MissingOption,
            Reason::InvalidValue,
            Reason::InvalidUsage,
            Reason::UnknownName,
            Reason::TimedOut,
            Reason::InvalidSetting,
            Reason::InternalError,
            Reason::PortTaken,
            Reason::DataUnusable,
            Reason::StoreUnopened,
            Reason::VolumeFull,
            Reason::NoSession,
            Reason::NotRunning,
            Reason::Unsure,
            Reason::TokenUnreadable,
            Reason::KeyUnusable,
            Reason::SettingsRefused,
            Reason::StoreUntrusted,
            Reason::SchemaUnmigrated,
            Reason::SchemaLocked,
            Reason::DatabaseRefused,
            Reason::AnchorUnmatched,
            Reason::CharterRefused,
            Reason::LimitRefused,
            Reason::NoServer,
            Reason::NoCredential,
            Reason::CredentialUnusable,
            Reason::CredentialRefused,
        ],
    ),
    // What the plane refuses of forms the edge never makes: a fault of the edge's, were one met.
    (
        Kind::Internal,
        &[
            Reason::TurnEnded,
            Reason::NoSuchTurn,
            Reason::FetchUnnamed,
            Reason::DoorUnreachable,
            Reason::SelectionCap,
            Reason::SelectionRepeats,
            Reason::LineBelowOne,
            Reason::LineOverOneCopy,
            Reason::LinePastCopies,
            Reason::MoreCopiesThanPlaces,
            Reason::Gated,
            Reason::NotARegistration,
            Reason::NoChange,
            Reason::NoOffer,
            Reason::CancelTheRoot,
            Reason::NotSetAside,
            Reason::ReasonClass,
            Reason::AnswerACopy,
            Reason::NotAnAsk,
            Reason::NotAsked,
            Reason::NotDistinct,
            Reason::TurnUnnamed,
            Reason::ParentWithoutTurn,
            Reason::NotFetched,
            Reason::ParentUnnamed,
            Reason::OverBudget,
            Reason::Overrun,
            Reason::BudgetWithoutTask,
            Reason::UndeclaredMeter,
            Reason::NegativeCost,
        ],
    ),
];

#[cfg(test)]
mod tests {
    use wire::Reason;

    use super::{Kind, ROWS};

    /// Each of munus's reasons has one row, so that a reason added to the registry fails here until
    /// it is given A2A's error.
    ///
    /// Scenario: every reason the registry holds, against the table.
    ///
    /// Expected behavior:
    /// - each is in one row, and the table holds no other: none is left out, and none is there twice.
    #[test]
    fn every_reason_has_one_row() {
        let placed: Vec<Reason> = (ROWS.iter())
            .flat_map(|(_, reasons)| reasons.iter().copied())
            .collect();
        let uneven: Vec<&Reason> = (Reason::ALL.iter())
            .filter(|reason| placed.iter().filter(|one| one == reason).count() != 1)
            .collect();

        assert_eq!(uneven, Vec::<&Reason>::new());
        assert_eq!(placed.len(), Reason::ALL.len());
    }

    /// Each class of A2A's own errors is written with the code and the status its specification
    /// gives it.
    ///
    /// Scenario: the six of A2A's errors the edge gives, against the table of A2A 1.0, §5.4; and the
    /// names A2A's own types give their codes.
    ///
    /// Expected behavior:
    /// - each one's JSON-RPC code, HTTP status and status name are the table's;
    /// - its name is the one A2A's types give its code.
    #[test]
    fn each_of_a2a_s_errors_is_written_as_its_specification_says() {
        let due = [
            (Kind::TaskNotFound, -32001, 404, "NOT_FOUND"),
            (Kind::TaskNotCancelable, -32002, 400, "FAILED_PRECONDITION"),
            (
                Kind::PushNotificationNotSupported,
                -32003,
                400,
                "FAILED_PRECONDITION",
            ),
            (
                Kind::UnsupportedOperation,
                -32004,
                400,
                "FAILED_PRECONDITION",
            ),
            (
                Kind::VersionNotSupported,
                -32009,
                400,
                "FAILED_PRECONDITION",
            ),
            (
                Kind::ContentTypeNotSupported,
                -32005,
                400,
                "INVALID_ARGUMENT",
            ),
        ];
        for (kind, code, http, status) in due {
            let written = kind.written();
            assert_eq!(
                (written.0, written.1.as_u16(), written.2, written.3),
                (code, http, status, Some(a2a::error_reason(code)))
            );
        }
    }
}
