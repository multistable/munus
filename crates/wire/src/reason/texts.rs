// SPDX-License-Identifier: Apache-2.0
//! What each reason says, in the plane's own words: its message, its usual causes and its fix, one
//! text of each for a reason. A fix never repeats its message. It is safe to follow in every case its
//! reason covers, since who follows it may not know which of them it met: it speaks of what was
//! refused alone, and branches only on what one read shows and on the refused act's own kind, which
//! its maker made and so knows, never on what it remembers of other state. What may have gone wrong
//! is the message's and the causes' to say.

mod acts;
mod call;
mod charter;
mod fix;
mod guards;
mod reach;
mod restore;
mod start;

use self::fix::fix;
use super::Reason;

/// What a reason says, read from the reason: its message, its causes and its fix, each the text
/// of its arm below.
impl Reason {
    /// Returns what happened, as a refusal for this reason says it; it is also what the reason means.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(
    ///     munus_wire::Reason::MissingOption.message(),
    ///     "An option that the command requires is not given.",
    /// );
    /// ```
    #[must_use]
    pub const fn message(self) -> &'static str {
        message(self)
    }

    /// Returns the usual causes of the reason, for its reference page.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Reason::UnknownOption.causes().ends_with('.'));
    /// ```
    #[must_use]
    pub const fn causes(self) -> &'static str {
        causes(self)
    }

    /// Returns what to do, as an instruction; the fix of a refusal for this reason.
    ///
    /// # Examples
    ///
    /// ```
    /// let reason = munus_wire::Reason::InvalidValue;
    /// assert_ne!(reason.fix(), reason.message());
    /// ```
    #[must_use]
    pub const fn fix(self) -> &'static str {
        fix(self)
    }
}

/// Returns what happened, as a refusal for `reason` says it; it is also what the reason means.
#[expect(
    clippy::too_many_lines,
    reason = "one arm for each reason of the registry, each its message, so the messages read as one list"
)]
pub(super) const fn message(reason: Reason) -> &'static str {
    match reason {
        Reason::UnknownCommand => "No command of the tree has this path.",
        Reason::UnknownOption => "The command takes no option of this name.",
        Reason::MissingOption => "An option that the command requires is not given.",
        Reason::InvalidValue => "An option's value is not of the type that the option takes.",
        Reason::InvalidUsage => "The command was called in a form that it does not take.",
        Reason::UnknownName => {
            "No path of the tree and no registered name is the one that was asked about."
        }
        Reason::TimedOut => "The command did not finish within the time that its leaf allows.",
        Reason::InvalidSetting => "A setting's value is not one that the setting takes.",
        Reason::InternalError => {
            "The program met a fault of its own, and what was asked may or may not have been done."
        }
        Reason::IdConflict => "Another act of the author is recorded under the act's id.",
        Reason::Pair => "A message would pass the limit on exchanges between two parties.",
        Reason::TurnEnded => "The act or the pull named a turn that has ended.",
        Reason::Repeat => {
            "A message would repeat one from the same seat to the same address that is still unattended."
        }
        Reason::NotHolder => {
            "The principal does not hold the seat, the hold or the task that the act needs, or may not act as `owner`."
        }
        Reason::NotCustodian => {
            "The principal does not have the task in custody as the seat the act is made as."
        }
        Reason::NotOwed => "The principal did not send the task that the act would cancel.",
        Reason::NoSuchTurn => {
            "The act names a turn that the principal has not pulled, as the seat the act is made as, since it last took that seat, or that it has already attended."
        }
        Reason::NotHeld => {
            "The pull names a task that the puller does not have in custody at the seat it pulls at, so it fetched nothing."
        }
        Reason::FetchUnnamed => "The pull names no task.",
        Reason::Unauthenticated => "The server did not let the call in.",
        Reason::ForeignHost => "The call named a host other than `127.0.0.1` or `localhost`.",
        Reason::UnknownRoute => "No route of the API has this path.",
        Reason::WrongMethod => "The route takes no call of this method.",
        Reason::TooLarge => "The call's body is longer than the server takes.",
        Reason::Malformed => "The call is not in the form that its route takes.",
        Reason::UnknownSpace => "The server serves no space of this name.",
        Reason::NotBuilt => "The plane has not built what the call asks for.",
        Reason::Unavailable => call::UNAVAILABLE_MESSAGE,
        Reason::Busy => {
            "The server holds as many waits as it takes, or is stopping and holds none, so it did not hold this one."
        }
        Reason::BuiltIn => {
            "The act would declare or amend a role named `owner`, the scope's built-in role, or take or offer one of its seats."
        }
        Reason::PortTaken => start::PORT_TAKEN_MESSAGE,
        Reason::DataUnusable => start::DATA_UNUSABLE_MESSAGE,
        Reason::StoreUnopened => start::STORE_UNOPENED_MESSAGE,
        Reason::VolumeFull => start::VOLUME_FULL_MESSAGE,
        Reason::NoSession => {
            "No session is kept at the command's key, so it knows no server or seat to call."
        }
        Reason::NotRunning => "No server answers at the address that the session names.",
        Reason::NothingToWaitOn => {
            "The wait's id names no task that the session sees, and no message it sees that opened one."
        }
        Reason::NothingToSendAgain => {
            "The session keeps no act under this id whose answer was lost."
        }
        Reason::Unsure => "The act's answer was lost, so the act may or may not have landed.",
        Reason::TokenUnreadable => {
            "The token at the path that the session names is missing, or this user cannot read it."
        }
        Reason::KeyUnusable => {
            "No session can be kept at the key that the worktree's name gives: spelt as a file's name, it is longer than a file's name may be."
        }
        Reason::Closed => "What the act is on has ended.",
        Reason::NotEligible => "The role does not admit the principal that would take its seat.",
        Reason::Undeclared => charter::UNDECLARED_MESSAGE,
        Reason::NoPower => "The principal has no power to make the act.",
        Reason::Chartered => charter::CHARTERED_MESSAGE,
        Reason::LimitChartered => charter::LIMIT_CHARTERED_MESSAGE,
        Reason::SettingsRefused => start::SETTINGS_REFUSED_MESSAGE,
        Reason::DoorUnreachable => "The door names a URL at which the plane never rings a bell.",
        Reason::TokenRefused => call::TOKEN_REFUSED_MESSAGE,
        Reason::KeysUnavailable => call::KEYS_UNAVAILABLE_MESSAGE,
        Reason::Superseded => charter::SUPERSEDED_MESSAGE,
        Reason::StoreUntrusted => start::STORE_UNTRUSTED_MESSAGE,
        Reason::SchemaUnmigrated => start::SCHEMA_UNMIGRATED_MESSAGE,
        Reason::SchemaLocked => start::SCHEMA_LOCKED_MESSAGE,
        Reason::DatabaseRefused => start::DATABASE_REFUSED_MESSAGE,
        Reason::AnchorUnmatched => start::ANCHOR_UNMATCHED_MESSAGE,
        Reason::AnchorBehind => start::ANCHOR_BEHIND_MESSAGE,
        Reason::EraBehind => start::ERA_BEHIND_MESSAGE,
        Reason::CharterRefused => start::CHARTER_REFUSED_MESSAGE,
        Reason::LimitRefused => start::LIMIT_REFUSED_MESSAGE,
        Reason::Rate => guards::RATE_MESSAGE,
        Reason::Burst => guards::BURST_MESSAGE,
        Reason::Hops => guards::HOPS_MESSAGE,
        Reason::Cap => guards::CAP_MESSAGE,
        Reason::Share => guards::SHARE_MESSAGE,
        Reason::SelectionCap => guards::SELECTION_CAP_MESSAGE,
        Reason::SelectionRepeats => guards::SELECTION_REPEATS_MESSAGE,
        Reason::EmptySelection => guards::EMPTY_SELECTION_MESSAGE,
        Reason::AboutOnASelection => guards::ABOUT_ON_A_SELECTION_MESSAGE,
        Reason::CopiesOnASelection => guards::COPIES_ON_A_SELECTION_MESSAGE,
        Reason::LineBelowOne => guards::LINE_BELOW_ONE_MESSAGE,
        Reason::LineOverOneCopy => guards::LINE_OVER_ONE_COPY_MESSAGE,
        Reason::LinePastCopies => guards::LINE_PAST_COPIES_MESSAGE,
        Reason::MoreCopiesThanPlaces => guards::MORE_COPIES_THAN_PLACES_MESSAGE,
        Reason::Full => acts::FULL_MESSAGE,
        Reason::Gated => acts::GATED_MESSAGE,
        Reason::Taken => acts::TAKEN_MESSAGE,
        Reason::Revoked => acts::REVOKED_MESSAGE,
        Reason::OneCopyEach => acts::ONE_COPY_EACH_MESSAGE,
        Reason::NotARegistration => acts::NOT_A_REGISTRATION_MESSAGE,
        Reason::CapacityEnded => acts::CAPACITY_ENDED_MESSAGE,
        Reason::NoSuchFact => acts::NO_SUCH_FACT_MESSAGE,
        Reason::PlanDigest => acts::PLAN_DIGEST_MESSAGE,
        Reason::PlanEnded => acts::PLAN_ENDED_MESSAGE,
        Reason::NoChange => acts::NO_CHANGE_MESSAGE,
        Reason::NoOffer => acts::NO_OFFER_MESSAGE,
        Reason::CancelTheRoot => acts::CANCEL_THE_ROOT_MESSAGE,
        Reason::NotSetAside => acts::NOT_SET_ASIDE_MESSAGE,
        Reason::ReasonClass => acts::REASON_CLASS_MESSAGE,
        Reason::AnswerACopy => acts::ANSWER_A_COPY_MESSAGE,
        Reason::NotAnAsk => acts::NOT_AN_ASK_MESSAGE,
        Reason::NotAsked => acts::NOT_ASKED_MESSAGE,
        Reason::NotDistinct => acts::NOT_DISTINCT_MESSAGE,
        Reason::TurnUnnamed => acts::TURN_UNNAMED_MESSAGE,
        Reason::ParentWithoutTurn => acts::PARENT_WITHOUT_TURN_MESSAGE,
        Reason::NotFetched => acts::NOT_FETCHED_MESSAGE,
        Reason::ParentUnnamed => acts::PARENT_UNNAMED_MESSAGE,
        Reason::OverBudget => acts::OVER_BUDGET_MESSAGE,
        Reason::Overrun => acts::OVERRUN_MESSAGE,
        Reason::BudgetWithoutTask => acts::BUDGET_WITHOUT_TASK_MESSAGE,
        Reason::UndeclaredMeter => acts::UNDECLARED_METER_MESSAGE,
        Reason::NegativeCost => acts::NEGATIVE_COST_MESSAGE,
        Reason::NoServer => reach::NO_SERVER_MESSAGE,
        Reason::ServerUntrusted => reach::SERVER_UNTRUSTED_MESSAGE,
        Reason::ServerNotPlain => reach::SERVER_NOT_PLAIN_MESSAGE,
        Reason::CopyUnwritten => start::COPY_UNWRITTEN_MESSAGE,
        Reason::StoreUncopied => start::STORE_UNCOPIED_MESSAGE,
        Reason::RestoreMoved => restore::RESTORE_MOVED_MESSAGE,
        Reason::CopyUnfit => restore::COPY_UNFIT_MESSAGE,
        Reason::StoreUnrestored => restore::STORE_UNRESTORED_MESSAGE,
        Reason::NoCredential => reach::NO_CREDENTIAL_MESSAGE,
        Reason::CredentialUnusable => reach::CREDENTIAL_UNUSABLE_MESSAGE,
        Reason::AgentUnfit => reach::AGENT_UNFIT_MESSAGE,
        Reason::CredentialRefused => reach::CREDENTIAL_REFUSED_MESSAGE,
        Reason::StoreAhead => start::STORE_AHEAD_MESSAGE,
    }
}

/// The usual causes of `built_in`, kept apart so that [`causes`] stays one screen.
const BUILT_IN: &str = "A `rule` named its role `owner`, whether or not the space holds one; a `register` that would declare its role, where the space's owner has declared none and its principal none, was at `owner/<key>`; or a `take` or an `assign` named a seat of a role `owner` that the space already holds, as a store written by an earlier version of `munus` may. The client may have meant to act as the space's owner, which the owner does as `owner`, with no seat.";

/// The usual causes of `closed`, kept apart so that [`causes`] stays one screen.
const CLOSED: &str = "The task that a `take`, a `cancel` or an `amend` names, or that a `send` may only join, was answered, refused, canceled or expired, or every copy of a message a `cancel` names has ended; the hold that a `revoke` names has ended; the gated act that an approval names has passed or ended; or the ask that an addition names has closed. Another may have ended it first, as when two sessions race for one task.";

/// Returns the usual causes of `reason`, for its reference page.
#[expect(
    clippy::too_many_lines,
    reason = "one arm for each reason of the registry, each naming its causes, so the causes read as one list"
)]
pub(super) const fn causes(reason: Reason) -> &'static str {
    match reason {
        Reason::UnknownCommand => {
            "A word of the path is misspelt, or the command belongs to another version of `munus`."
        }
        Reason::UnknownOption => {
            "The option is misspelt, or it belongs to another command or another version of `munus`."
        }
        Reason::MissingOption => {
            "The command was called without one of the options that its template requires."
        }
        Reason::InvalidValue => {
            "The value has another type, lies outside the option's range, or is not one of the values that the option allows."
        }
        Reason::InvalidUsage => {
            "Two options that exclude each other are given together, an option is given twice, a value is given where the command takes none, a send to a list of addresses is given an option that names what one address is owed, such as `--wake`, or the line holds more words than a line may, or a word longer than one may, as a list of many addresses given word by word does."
        }
        Reason::UnknownName => {
            "The name or the path is misspelt, or it belongs to another version of `munus`."
        }
        Reason::TimedOut => {
            "The plane, or a part of it that the command waits on, answered slowly, or the work asked for takes longer than the leaf's `timeout_seconds`."
        }
        Reason::InvalidSetting => {
            "The variable or the settings file gives a value that is misspelt, or that belongs to another version of `munus`."
        }
        Reason::InternalError => {
            "A fault of the program: a result that it could not write, or work that it could not start."
        }
        Reason::IdConflict => {
            "The client made a second act under the id of an earlier one, or sent an earlier act again with a field changed."
        }
        Reason::Pair => {
            "The seat the act is made as and the party it is sent to have exchanged, in either direction, as many messages as the limit for a pair allows in its window, twenty in a day by default: two agents that always reply to each other meet it."
        }
        Reason::TurnEnded => {
            "The turn stayed open past its time, one hour by default from its first pull; or a pull, or an act made in it such as a `send`, named it after its `attend` ended it."
        }
        Reason::Repeat => {
            "The client sent a message again under another id, after an answer it did not get or in a loop, while the first, with content of the same digest about the same fact, or about none, still waits unattended at the address, within the window of the guard on repeats, a day by default."
        }
        Reason::NotHolder => {
            "The registration at the seat was never taken, was released, or ran out, by its term or its lease. The act was made as `owner` by another principal, or by the owner where only a seat may make it, as a `send`. The hold was released or ran out before the act. The task the act would take is at neither the seat nor one it holds. Or the seat, the hold or the task was mistyped, and names another's."
        }
        Reason::NotCustodian => {
            "The task has ended, as by a `cancel` or its deadline. It was released, or the hold it was taken under ended, and another may have taken it since. Another principal took it, or the same principal as another seat. It is at a seat that the act's seat neither is nor holds. A `refuse` came before its take, at a seat that parties hold. A `send` that may only join it is made as neither of its two seats, the one that sent it and the one it is at, or to another seat than the other of the two. Or its id was mistyped, and names another's."
        }
        Reason::NotOwed => {
            "The act is a `cancel` by the party the task was sent to, by a principal that took the sender's seat since, by a third party, or by the space's owner as `owner`; or the task's id was mistyped, and names another's."
        }
        Reason::NoSuchTurn => {
            "The turn was attended before, under another act's id; the seat was taken again since the pull, as by a session that started anew, which ends every turn open there; the turn was pulled as another seat, or by another principal; its pull was never made, or was refused; or its name was mistyped."
        }
        Reason::NotHeld => {
            "The runtime pulled right after it answered the task's bell `taken`, before munus had recorded that reply: the task is its own a moment later. The task was never taken. It has ended, as by a `cancel` since an earlier pull whose answer was lost. It was released, or the hold it was taken under ended. Three turns in a row, by default, fetched it and ended with it unfinished, so at the pull that named it next the plane set it aside (§4.5). The plane tells the puller nothing of that. Another principal has it, or the puller took it as another seat. It is at another seat than the one pulled at. Or its id was mistyped."
        }
        Reason::FetchUnnamed => {
            "The list of tasks is empty: the client found no task to show, or expected a pull to fetch whatever waits at the seat, which a pull never does."
        }
        Reason::Unauthenticated => call::UNAUTHENTICATED,
        Reason::ForeignHost => call::FOREIGN_HOST,
        Reason::UnknownRoute => call::UNKNOWN_ROUTE,
        Reason::WrongMethod => call::WRONG_METHOD,
        Reason::TooLarge => call::TOO_LARGE,
        Reason::Malformed => call::MALFORMED,
        Reason::UnknownSpace => call::UNKNOWN_SPACE,
        Reason::NotBuilt => call::NOT_BUILT,
        Reason::Unavailable => call::UNAVAILABLE,
        Reason::Busy => call::BUSY,
        Reason::BuiltIn => BUILT_IN,
        Reason::PortTaken => start::PORT_TAKEN,
        Reason::DataUnusable => super::unusable::CAUSES,
        Reason::StoreUnopened => start::STORE_UNOPENED,
        Reason::VolumeFull => start::VOLUME_FULL,
        Reason::NoSession => session::NO_SESSION,
        Reason::NotRunning => session::NOT_RUNNING,
        Reason::NothingToWaitOn => session::NOTHING_TO_WAIT_ON,
        Reason::NothingToSendAgain => session::NOTHING_TO_SEND_AGAIN,
        Reason::Unsure => session::UNSURE,
        Reason::TokenUnreadable => session::TOKEN_UNREADABLE,
        Reason::KeyUnusable => session::KEY_UNUSABLE,
        Reason::Closed => CLOSED,
        Reason::NotEligible => charter::NOT_ELIGIBLE,
        Reason::Undeclared => charter::UNDECLARED,
        Reason::NoPower => charter::NO_POWER,
        Reason::Chartered => charter::CHARTERED,
        Reason::LimitChartered => charter::LIMIT_CHARTERED,
        Reason::SettingsRefused => start::SETTINGS_REFUSED,
        Reason::DoorUnreachable => call::DOOR_UNREACHABLE,
        Reason::TokenRefused => call::TOKEN_REFUSED,
        Reason::KeysUnavailable => call::KEYS_UNAVAILABLE,
        Reason::Superseded => charter::SUPERSEDED,
        Reason::StoreUntrusted => start::STORE_UNTRUSTED,
        Reason::SchemaUnmigrated => start::SCHEMA_UNMIGRATED,
        Reason::SchemaLocked => start::SCHEMA_LOCKED,
        Reason::DatabaseRefused => start::DATABASE_REFUSED,
        Reason::AnchorUnmatched => start::ANCHOR_UNMATCHED,
        Reason::AnchorBehind => start::ANCHOR_BEHIND,
        Reason::EraBehind => start::ERA_BEHIND,
        Reason::CharterRefused => start::CHARTER_REFUSED,
        Reason::LimitRefused => start::LIMIT_REFUSED,
        Reason::Rate => guards::RATE,
        Reason::Burst => guards::BURST,
        Reason::Hops => guards::HOPS,
        Reason::Cap => guards::CAP,
        Reason::Share => guards::SHARE,
        Reason::SelectionCap => guards::SELECTION_CAP,
        Reason::SelectionRepeats => guards::SELECTION_REPEATS,
        Reason::EmptySelection => guards::EMPTY_SELECTION,
        Reason::AboutOnASelection => guards::ABOUT_ON_A_SELECTION,
        Reason::CopiesOnASelection => guards::COPIES_ON_A_SELECTION,
        Reason::LineBelowOne => guards::LINE_BELOW_ONE,
        Reason::LineOverOneCopy => guards::LINE_OVER_ONE_COPY,
        Reason::LinePastCopies => guards::LINE_PAST_COPIES,
        Reason::MoreCopiesThanPlaces => guards::MORE_COPIES_THAN_PLACES,
        Reason::Full => acts::FULL,
        Reason::Gated => acts::GATED,
        Reason::Taken => acts::TAKEN,
        Reason::Revoked => acts::REVOKED,
        Reason::OneCopyEach => acts::ONE_COPY_EACH,
        Reason::NotARegistration => acts::NOT_A_REGISTRATION,
        Reason::CapacityEnded => acts::CAPACITY_ENDED,
        Reason::NoSuchFact => acts::NO_SUCH_FACT,
        Reason::PlanDigest => acts::PLAN_DIGEST,
        Reason::PlanEnded => acts::PLAN_ENDED,
        Reason::NoChange => acts::NO_CHANGE,
        Reason::NoOffer => acts::NO_OFFER,
        Reason::CancelTheRoot => acts::CANCEL_THE_ROOT,
        Reason::NotSetAside => acts::NOT_SET_ASIDE,
        Reason::ReasonClass => acts::REASON_CLASS,
        Reason::AnswerACopy => acts::ANSWER_A_COPY,
        Reason::NotAnAsk => acts::NOT_AN_ASK,
        Reason::NotAsked => acts::NOT_ASKED,
        Reason::NotDistinct => acts::NOT_DISTINCT,
        Reason::TurnUnnamed => acts::TURN_UNNAMED,
        Reason::ParentWithoutTurn => acts::PARENT_WITHOUT_TURN,
        Reason::NotFetched => acts::NOT_FETCHED,
        Reason::ParentUnnamed => acts::PARENT_UNNAMED,
        Reason::OverBudget => acts::OVER_BUDGET,
        Reason::Overrun => acts::OVERRUN,
        Reason::BudgetWithoutTask => acts::BUDGET_WITHOUT_TASK,
        Reason::UndeclaredMeter => acts::UNDECLARED_METER,
        Reason::NegativeCost => acts::NEGATIVE_COST,
        Reason::NoServer => reach::NO_SERVER,
        Reason::ServerUntrusted => reach::SERVER_UNTRUSTED,
        Reason::ServerNotPlain => reach::SERVER_NOT_PLAIN,
        Reason::CopyUnwritten => start::COPY_UNWRITTEN,
        Reason::StoreUncopied => start::STORE_UNCOPIED,
        Reason::RestoreMoved => restore::RESTORE_MOVED,
        Reason::CopyUnfit => restore::COPY_UNFIT,
        Reason::StoreUnrestored => restore::STORE_UNRESTORED,
        Reason::NoCredential => reach::NO_CREDENTIAL,
        Reason::CredentialUnusable => reach::CREDENTIAL_UNUSABLE,
        Reason::AgentUnfit => reach::AGENT_UNFIT,
        Reason::CredentialRefused => reach::CREDENTIAL_REFUSED,
        Reason::StoreAhead => start::STORE_AHEAD,
    }
}

/// The usual causes of the reasons a leaf gives about its session, before or around a call: no
/// session at its key, no server at the session's address, and an act whose answer was lost, each
/// named for its reason, so that [`causes`] keeps one line for each.
mod session {
    /// The usual causes of `no_session`.
    pub(super) const NO_SESSION: &str = "Where `MUNUS_KEY` is unset, the key is the worktree's name, and the command runs in another worktree than the session's. Or `MUNUS_KEY` differs from the one the session's start set. Or no session's start has run for this agent, or the session's file was removed.";
    /// The usual causes of `not_running`.
    pub(super) const NOT_RUNNING: &str = "The server the session was registered at has stopped, or was never started on this machine; or it listens at another port than the session names, as one started with another `--port` does; or the address's host has no address or no route to it, or answered no attempt to connect.";
    /// The usual causes of `nothing_to_wait_on`.
    pub(super) const NOTHING_TO_WAIT_ON: &str = "The id is a send's own, the receipt's `id`, which names the act and not the task it opened; it names a message that opened no task, as an answer or a reply, which joined the task its `about` names; it is misspelt; or it names a task or a message that the session may not see, which is answered alike, so that the session learns nothing of what it may not read (§8.3).";
    /// The usual causes of `nothing_to_send_again`.
    pub(super) const NOTHING_TO_SEND_AGAIN: &str = "The act's answer came, a receipt or a refusal, so the session keeps it no longer, as after an `again` that was answered; the id is another session's, whose file keeps its own acts, or a space's owner's, which `--owner` names; a start anew at the key dropped what the session before it left; or it is no act's id, such as a task's or a message's, or is misspelt.";
    /// The usual causes of `token_unreadable`.
    pub(super) const TOKEN_UNREADABLE: &str = "No token is kept where the command or its session reads it: no `munus serve --data` has kept one in that data directory; or it is the place kept for a server with no data directory, and one started since at that address with a data directory removed it. Or its file is another user's, open to group or others, a link, or holds no token.";
    /// The usual causes of `key_unusable`.
    pub(super) const KEY_UNUSABLE: &str = "`MUNUS_KEY` is unset, so the key is the worktree's name, and that name spells a file's name past what the file system holds: many capitals, or many letters beyond ASCII, each written in three characters.";
    /// The usual causes of `unsure`.
    pub(super) const UNSURE: &str = "Once the act was sent, the connection dropped, or no whole answer came before its deadline, so the server may have recorded it, or never heard it.";
}

#[cfg(test)]
mod tests {
    use super::Reason;

    /// Every fix is forty words at most, as an agent reads it whole before it acts (P21).
    ///
    /// Scenario: every reason of `Reason::ALL`, its fix's words counted between spaces.
    ///
    /// Expected behavior:
    /// - each fix holds at least one word and forty at most.
    #[test]
    fn every_fix_is_forty_words_at_most() {
        for reason in Reason::ALL {
            let words = reason.fix().split_whitespace().count();
            assert!((1..=40).contains(&words), "{reason:?}: {words} words");
        }
    }

    /// The fix of each reason a leaf gives about its session says what it must, and never has an
    /// agent register or start a server: a key may be another agent's, a session
    /// registered again ends its own open turn, and a server started without its data directory
    /// serves an empty store at the fleet's address.
    ///
    /// Scenario: the fixes of `no_session`, `not_running`, `unsure`, `token_unreadable` and
    /// `key_unusable`, each read for the commands it quotes and for its words.
    ///
    /// Expected behavior:
    /// - `unsure`'s quotes `munus again <id>`, which sends the same act again under its id, and no
    ///   other command;
    /// - `no_session`'s names the session's own worktree and `MUNUS_KEY`, and quotes no command;
    /// - `token_unreadable`'s and `key_unusable`'s quote no command;
    /// - none of `no_session`'s, `not_running`'s, `token_unreadable`'s and `key_unusable`'s holds
    ///   the word `register`, `serve` or `key` as a thing to set: `key_unusable`'s has no `MUNUS_KEY`.
    #[test]
    fn each_session_reason_s_fix_says_what_it_must_and_never_registers_or_serves() {
        let quoted = |reason: Reason| -> Vec<String> {
            reason
                .fix()
                .split('`')
                .skip(1)
                .step_by(2)
                .filter(|quoted| quoted.starts_with("munus "))
                .map(str::to_owned)
                .collect()
        };
        let words = |reason: Reason| -> Vec<String> {
            reason
                .fix()
                .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
                .map(str::to_lowercase)
                .collect()
        };

        assert_eq!(quoted(Reason::Unsure), ["munus again <id>"]);
        let no_session = Reason::NoSession.fix();
        assert!(
            no_session.contains("the session's own worktree") && no_session.contains("`MUNUS_KEY`"),
            "{no_session}"
        );
        assert!(quoted(Reason::NoSession).is_empty(), "{no_session}");
        assert_eq!(
            (quoted(Reason::TokenUnreadable), quoted(Reason::KeyUnusable)),
            (Vec::<String>::new(), Vec::<String>::new()),
            "token_unreadable, key_unusable"
        );
        assert!(!Reason::KeyUnusable.fix().contains("MUNUS_KEY"));
        for reason in [
            Reason::NoSession,
            Reason::NotRunning,
            Reason::TokenUnreadable,
            Reason::KeyUnusable,
        ] {
            let said = words(reason);
            assert!(
                !said
                    .iter()
                    .any(|word| word == "register" || word == "serve"),
                "{reason:?}: {}",
                reason.fix()
            );
        }
    }
}
