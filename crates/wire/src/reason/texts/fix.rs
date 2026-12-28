// SPDX-License-Identifier: Apache-2.0
//! What to do about each reason: the fix of a refusal for it, as an instruction, one arm for each
//! reason of the registry, kept apart from its message and its causes so that each list stays
//! whole and one screen.

use super::{acts, call, charter, guards, reach, restore, start};
use crate::Reason;

/// Returns what to do, as an instruction: the fix of a refusal for `reason`.
#[expect(
    clippy::too_many_lines,
    reason = "one arm for each reason of the registry, each its whole fix, so the fixes read as one list"
)]
pub(in crate::reason) const fn fix(reason: Reason) -> &'static str {
    match reason {
        Reason::UnknownCommand => {
            "Run a command that the next actions give: the nearest paths of the tree or, where none is near, the command that lists the tree."
        }
        Reason::UnknownOption => {
            "Use an option that the command's `--help` lists; the next actions give the nearest ones or, where none is near, that `--help`."
        }
        Reason::MissingOption => {
            "Give the option that `details` names, with a value of the type that the command's `--help` states."
        }
        Reason::InvalidValue => {
            "Give the option a value of the type that the command's `--help` states for it."
        }
        Reason::InvalidUsage => {
            "Call the command as its template shows (`--help`). With `option`: leave it out, or send to each address alone. With `words` or `characters`: use fewer, shorter words; give a long list in a file with `send --to-file`."
        }
        Reason::UnknownName => {
            "Run a command that the next actions give: a description of the nearest valid names or, where none is near, the command that lists what exists."
        }
        Reason::TimedOut => {
            "Run the same command again: the next actions give it, as it was called."
        }
        Reason::InvalidSetting => {
            "Set the setting to one of the values that `expected` gives, or unset it."
        }
        Reason::InternalError => {
            "Run the same command again, once; if the refusal repeats, report it with the note of its fault: the one the program wrote on its standard error, or a server's `call.failed` line in its log."
        }
        Reason::IdConflict => {
            "Make each act under an id of its own, and send a retry exactly as the act was first sent."
        }
        Reason::Pair => {
            "Send again once the pair's window holds fewer exchanges, or end the loop. No `until` is given: the count can hold a gated send this seat may not read. The owner may set another limit by a `rule`."
        }
        Reason::TurnEnded => {
            "Give an `attend` or a pull up. Make a `send` again, under a new id, with `turn` stated as `none`."
        }
        Reason::Repeat => {
            "Do not send again where this seat's same message waits unattended or gated: `count` of this send's addresses hold one, `address` the first. Leave it out and send again, or wait on an earlier send's message: it lists its addresses."
        }
        Reason::NotHolder => {
            "Read the seat the act was made as, as that seat: if it shows nothing and is yours, take it once and act again; else, or as `owner`, give up. Read a space's health or `/metrics` as its owner."
        }
        Reason::Unauthenticated => {
            "Send the token from the server's `server.ready` line as `authorization: Bearer <token>`, and make the call again."
        }
        Reason::ForeignHost => {
            "Call the server at `127.0.0.1` or `localhost`, on the port that its `server.ready` line gives."
        }
        Reason::UnknownRoute => {
            "Call a route of the API's version 1: `/v1/spaces/<space>/` then `acts`, `signals`, `reads`, `waits` or `health`; or `/metrics`, `/livez` or `/readyz`."
        }
        Reason::WrongMethod => {
            "Make the call again with the method that the answer's `Allow` header names."
        }
        Reason::TooLarge => {
            "Send a body of at most `bound` bytes; put a long content where its reader can fetch it, and send its address instead."
        }
        Reason::Malformed => "Correct the call where `said` points, then send it again.",
        Reason::UnknownSpace => "Call the space that the server's `server.ready` line names.",
        Reason::NotBuilt => {
            "Give the call up: made again, it meets the same stop until a version of `munus` builds what `stop` names."
        }
        Reason::Unavailable => {
            "Make the same call again, unchanged, after a pause: an act sent again under its id is answered as it was recorded."
        }
        Reason::Busy => {
            "Wait again after the seconds the answer's `Retry-After` gives: one where the server is full, and what is left of its drain where it is stopping, so that the server that serves next holds the wait."
        }
        Reason::NotCustodian => {
            "Give the act up. Where it is a `send` that may only join a task, send it again only as one of that task's two seats, to the other."
        }
        Reason::NotOwed => "Give the act up.",
        Reason::NoSuchTurn => {
            "Give an `attend` up. Make a `send` again, under a new id, with `turn` stated as `none`."
        }
        Reason::NotHeld => {
            "Make the pull again, in the same turn, a task at a time, giving up each that is refused, except one whose bell was just answered `taken`: pull that one again a moment later, a few times at most."
        }
        Reason::FetchUnnamed => "Give the pull up.",
        Reason::BuiltIn => "Give the act up: made again, under any id, by anyone, it never lands.",
        Reason::PortTaken => {
            "Start again naming another port in the setting that `setting` names, `listen.port`, which `--port` gives, or `a2a.port`, or `0` there for one that the system chooses, which `server.ready` then gives."
        }
        Reason::DataUnusable => {
            "Keep this directory, which may hold what was served: `munus describe data_unusable` lists the causes to mend. Or, where the store is a directory, run the command again with `--data` naming another, or a path where nothing is."
        }
        Reason::StoreUnopened => {
            "Keep this directory, which may hold what was served. Where the store is a directory, start again with `--data` naming another. Where this one's anchor is lost or lacks the space, `munus backup` the store, then `munus restore` the copy."
        }
        Reason::VolumeFull => {
            "Free space on the volume that holds the data directory, leaving the directory itself as it is, or start again with `--data` naming a directory on another volume."
        }
        Reason::NoSession => {
            "Run the same command again in the session's own worktree, with `MUNUS_KEY` as its start set it; if no session is kept there either, give the act up and tell the person who runs the session."
        }
        Reason::NothingToWaitOn => {
            "Wait on the id the send's receipt names in `opened`: its task, or its message where it stated a list. An answer or reply opened no task: wait on the task its `about` names, as `munus read` shows it."
        }
        Reason::NothingToSendAgain => {
            "Send again only an act whose answer was lost, which the session lists under `unsure`; an act that landed is done: read what it opened."
        }
        Reason::NotRunning => {
            "Give the act up, and tell the person who runs munus that no server answers at the session's address."
        }
        Reason::Unsure => {
            "Run `munus again <id>`, which sends the same act again under its id: the server answers it as it was recorded, or, where it never landed, decides it now, and may refuse it."
        }
        Reason::TokenUnreadable => {
            "Give the act up, and tell the person who runs munus that the token at that path is missing or unreadable to this user."
        }
        Reason::KeyUnusable => {
            "Give the act up, and tell the person who runs the session that no session can be kept at the key that its worktree's name gives."
        }
        Reason::Closed => {
            "Give the act up: what it names has ended, and no act on it lands. Read it where how it ended matters, as a task a take found answered. A `send` about it without `joins` opens a new task."
        }
        Reason::NotEligible => charter::NOT_ELIGIBLE_FIX,
        Reason::Undeclared => charter::UNDECLARED_FIX,
        Reason::NoPower => charter::NO_POWER_FIX,
        Reason::Chartered => charter::CHARTERED_FIX,
        Reason::LimitChartered => charter::LIMIT_CHARTERED_FIX,
        Reason::SettingsRefused => {
            "Give the start up, and tell the person who runs the server which setting is refused and the change its details name; `munus config show` gives each setting and where its value came from."
        }
        Reason::DoorUnreachable => call::DOOR_UNREACHABLE_FIX,
        Reason::TokenRefused => call::TOKEN_REFUSED_FIX,
        Reason::KeysUnavailable => call::KEYS_UNAVAILABLE_FIX,
        Reason::Superseded => charter::SUPERSEDED_FIX,
        Reason::StoreUntrusted => start::STORE_UNTRUSTED_FIX,
        Reason::SchemaUnmigrated => start::SCHEMA_UNMIGRATED_FIX,
        Reason::SchemaLocked => start::SCHEMA_LOCKED_FIX,
        Reason::DatabaseRefused => start::DATABASE_REFUSED_FIX,
        Reason::AnchorUnmatched => start::ANCHOR_UNMATCHED_FIX,
        Reason::AnchorBehind => start::ANCHOR_BEHIND_FIX,
        Reason::EraBehind => start::ERA_BEHIND_FIX,
        Reason::CharterRefused => start::CHARTER_REFUSED_FIX,
        Reason::LimitRefused => start::LIMIT_REFUSED_FIX,
        Reason::Rate => guards::RATE_FIX,
        Reason::Burst => guards::BURST_FIX,
        Reason::Hops => guards::HOPS_FIX,
        Reason::Cap => guards::CAP_FIX,
        Reason::Share => guards::SHARE_FIX,
        Reason::SelectionCap => guards::SELECTION_CAP_FIX,
        Reason::SelectionRepeats => guards::SELECTION_REPEATS_FIX,
        Reason::EmptySelection => guards::EMPTY_SELECTION_FIX,
        Reason::AboutOnASelection => guards::ABOUT_ON_A_SELECTION_FIX,
        Reason::CopiesOnASelection => guards::COPIES_ON_A_SELECTION_FIX,
        Reason::LineBelowOne => guards::LINE_BELOW_ONE_FIX,
        Reason::LineOverOneCopy => guards::LINE_OVER_ONE_COPY_FIX,
        Reason::LinePastCopies => guards::LINE_PAST_COPIES_FIX,
        Reason::MoreCopiesThanPlaces => guards::MORE_COPIES_THAN_PLACES_FIX,
        Reason::Full => acts::FULL_FIX,
        Reason::Gated => acts::GATED_FIX,
        Reason::Taken => acts::TAKEN_FIX,
        Reason::Revoked => acts::REVOKED_FIX,
        Reason::OneCopyEach => acts::ONE_COPY_EACH_FIX,
        Reason::NotARegistration => acts::NOT_A_REGISTRATION_FIX,
        Reason::CapacityEnded => acts::CAPACITY_ENDED_FIX,
        Reason::NoSuchFact => acts::NO_SUCH_FACT_FIX,
        Reason::PlanDigest => acts::PLAN_DIGEST_FIX,
        Reason::PlanEnded => acts::PLAN_ENDED_FIX,
        Reason::NoChange => acts::NO_CHANGE_FIX,
        Reason::NoOffer => acts::NO_OFFER_FIX,
        Reason::CancelTheRoot => acts::CANCEL_THE_ROOT_FIX,
        Reason::NotSetAside => acts::NOT_SET_ASIDE_FIX,
        Reason::ReasonClass => acts::REASON_CLASS_FIX,
        Reason::AnswerACopy => acts::ANSWER_A_COPY_FIX,
        Reason::NotAnAsk => acts::NOT_AN_ASK_FIX,
        Reason::NotAsked => acts::NOT_ASKED_FIX,
        Reason::NotDistinct => acts::NOT_DISTINCT_FIX,
        Reason::TurnUnnamed => acts::TURN_UNNAMED_FIX,
        Reason::ParentWithoutTurn => acts::PARENT_WITHOUT_TURN_FIX,
        Reason::NotFetched => acts::NOT_FETCHED_FIX,
        Reason::ParentUnnamed => acts::PARENT_UNNAMED_FIX,
        Reason::OverBudget => acts::OVER_BUDGET_FIX,
        Reason::Overrun => acts::OVERRUN_FIX,
        Reason::BudgetWithoutTask => acts::BUDGET_WITHOUT_TASK_FIX,
        Reason::UndeclaredMeter => acts::UNDECLARED_METER_FIX,
        Reason::NegativeCost => acts::NEGATIVE_COST_FIX,
        Reason::NoServer => reach::NO_SERVER_FIX,
        Reason::ServerUntrusted => reach::SERVER_UNTRUSTED_FIX,
        Reason::ServerNotPlain => reach::SERVER_NOT_PLAIN_FIX,
        Reason::NoCredential => reach::NO_CREDENTIAL_FIX,
        Reason::CredentialUnusable => reach::CREDENTIAL_UNUSABLE_FIX,
        Reason::AgentUnfit => reach::AGENT_UNFIT_FIX,
        Reason::CredentialRefused => reach::CREDENTIAL_REFUSED_FIX,
        Reason::StoreAhead => start::STORE_AHEAD_FIX,
        Reason::CopyUnwritten => start::COPY_UNWRITTEN_FIX,
        Reason::StoreUncopied => start::STORE_UNCOPIED_FIX,
        Reason::RestoreMoved => restore::RESTORE_MOVED_FIX,
        Reason::CopyUnfit => restore::COPY_UNFIT_FIX,
        Reason::StoreUnrestored => restore::STORE_UNRESTORED_FIX,
    }
}
