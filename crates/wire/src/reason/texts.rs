// SPDX-License-Identifier: Apache-2.0
//! What each reason says, in the plane's own words: its message, its usual causes and its fix, one
//! text of each for a reason. A fix never repeats its message. It is safe to follow in every case its
//! reason covers, since who follows it may not know which of them it met: it speaks of what was
//! refused alone, and branches only on what one read shows and on the refused act's own kind, which
//! its maker made and so knows, never on what it remembers of other state. What may have gone wrong
//! is the message's and the causes' to say.

mod charter;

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
            "The principal does not attend the seat the act is made as, or may not make the act as `owner`; or the hold the act names has ended, or is not that seat's; or the task the act would take is neither at that seat nor at one that seat holds."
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
        Reason::Busy => "The server holds as many waits as it takes, so it did not hold this one.",
        Reason::BuiltIn => {
            "The act would declare or amend a role named `owner`, the scope's built-in role, or take or offer one of its seats."
        }
        Reason::PortTaken => {
            "The server could not listen at the port that its start names on `127.0.0.1`."
        }
        Reason::DataUnusable => {
            "The start cannot serve the data directory that `--data` names, as the directory stands."
        }
        Reason::StoreUnopened => {
            "The start could not open the store or the anchor that its data directory keeps, or make its space there."
        }
        Reason::VolumeFull => {
            "The volume that holds the data directory, or this user's quota on it, has no room left for what the start keeps there."
        }
        Reason::NoSession => {
            "No session is kept at the command's key, so it knows no server or seat to call."
        }
        Reason::NotRunning => "No server answers at the address that the session names.",
        Reason::Unsure => "The act's answer was lost, so the act may or may not have landed.",
        Reason::TokenUnreadable => {
            "The token at the path that the session names is missing, or this user cannot read it."
        }
        Reason::KeyUnusable => {
            "No session can be kept at the key that the worktree's name gives: the file system holds no file of that name."
        }
        Reason::Closed => "What the act is on has ended.",
        Reason::NotEligible => "The role does not admit the principal that would take its seat.",
        Reason::Undeclared => {
            "The act names a role, or a seat of one, that the space does not declare."
        }
        Reason::NoPower => "The principal has no power to make the act.",
        Reason::SettingsRefused => start::SETTINGS_REFUSED_MESSAGE,
        Reason::DoorUnreachable => "The door names a URL at which the plane never rings a bell.",
        Reason::StoreUntrusted => start::STORE_UNTRUSTED_MESSAGE,
    }
}

/// The usual causes of `built_in`, kept apart so that [`causes`] stays one screen.
const BUILT_IN: &str = "A `rule` named its role `owner`, whether or not the space holds one; the first registration in an empty charter, a `take` of a seat made as that seat, was at `owner/<key>`; or a `take` or an `assign` named a seat of a role `owner` that the space already holds, as a store written by an earlier version of `munus` may. The client may have meant to act as the space's owner, which the owner does as `owner`, with no seat.";

/// The usual causes of `closed`, kept apart so that [`causes`] stays one screen.
const CLOSED: &str = "The task that a `take`, a `cancel` or an `amend` names was answered, refused, cancelled or expired, or every copy of a message a `cancel` names has ended; the hold that a `revoke` names has ended; the gated act that an approval names has passed or ended; or the ask that an addition names has closed. Another may have ended it first, as when two sessions race for one task.";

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
            "Two options that exclude each other are given together, an option is given twice, or a value is given where the command takes none."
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
            "The registration at the seat was never taken, was released, or ran out, by its term or its lease; the act was made as `owner` by another principal, or by the owner where only a seat makes it, as a `send`; the hold was released or ran out before the act; or the seat, the hold or the task was mistyped, and names another's."
        }
        Reason::NotCustodian => {
            "The task has ended, as by a `cancel` or its deadline; it was released, or the hold it was taken under ended, and it is another's to act on since; another principal took it, or the same one as another seat; it is at a seat that the act's seat neither is nor holds; a `refuse` came before its take, at a seat that parties hold; or its id was mistyped, and names another's."
        }
        Reason::NotOwed => {
            "The act is a `cancel` by the party the task was sent to, by a principal that took the sender's seat since, by a third party, or by the space's owner as `owner`; or the task's id was mistyped, and names another's."
        }
        Reason::NoSuchTurn => {
            "The turn was attended before, under another act's id; the seat was taken again since the pull, as by a session that started anew, which ends every turn open there; the turn was pulled as another seat, or by another principal; its pull was never made, or was refused; or its name was mistyped."
        }
        Reason::NotHeld => {
            "The task was never taken; it has ended, as by a `cancel` since an earlier pull whose answer was lost; it was released, or the hold it was taken under ended; the plane set it aside, telling the puller nothing, at an earlier pull that named it once three turns in a row, by default, had fetched it and ended unfinished; another has it, or the puller took it as another seat; it is at another seat than the one pulled at; or its id was mistyped."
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
        Reason::DataUnusable => start::DATA_UNUSABLE,
        Reason::StoreUnopened => start::STORE_UNOPENED,
        Reason::VolumeFull => start::VOLUME_FULL,
        Reason::NoSession => session::NO_SESSION,
        Reason::NotRunning => session::NOT_RUNNING,
        Reason::Unsure => session::UNSURE,
        Reason::TokenUnreadable => session::TOKEN_UNREADABLE,
        Reason::KeyUnusable => session::KEY_UNUSABLE,
        Reason::Closed => CLOSED,
        Reason::NotEligible => charter::NOT_ELIGIBLE,
        Reason::Undeclared => charter::UNDECLARED,
        Reason::NoPower => charter::NO_POWER,
        Reason::SettingsRefused => start::SETTINGS_REFUSED,
        Reason::DoorUnreachable => call::DOOR_UNREACHABLE,
        Reason::StoreUntrusted => start::STORE_UNTRUSTED,
    }
}

/// Returns what to do, as an instruction: the fix of a refusal for `reason`.
#[expect(
    clippy::too_many_lines,
    reason = "one arm for each reason of the registry, each its whole fix, so the fixes read as one list"
)]
pub(super) const fn fix(reason: Reason) -> &'static str {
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
            "Call the command in the form that its template shows, which its `--help` prints."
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
            "Send again once the window holds fewer exchanges, or end the loop; the space's owner may set another limit for a pair."
        }
        Reason::TurnEnded => {
            "Give an `attend` or a pull up. Make a `send` again, under a new id, with `turn` stated as `none`."
        }
        Reason::Repeat => {
            "Retry under the first message's id, exactly as it was first sent, which is answered as recorded; or wait until it is attended, or say something else."
        }
        Reason::NotHolder => {
            "Read the seat the act is made as, as that seat. If that shows nothing and the seat is your own, take it once, then make the act again. Otherwise, or if made as `owner`, give the act up."
        }
        Reason::Unauthenticated => {
            "Send the token from the server's `server.ready` line as `authorization: Bearer <token>`, and make the call again."
        }
        Reason::ForeignHost => {
            "Call the server at `127.0.0.1` or `localhost`, on the port that its `server.ready` line gives."
        }
        Reason::UnknownRoute => {
            "Call a route of the API's version 1: `/v1/spaces/<space>/` then `acts`, `signals`, `reads` or `waits`; or `/livez` or `/readyz`."
        }
        Reason::WrongMethod => {
            "Make the call again with the method that the answer's `Allow` header names."
        }
        Reason::TooLarge => {
            "Send a body of at most `bound` bytes; for a long content, send where its reader can fetch it instead."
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
            "Wait again after a pause; the answer's `Retry-After` gives one in seconds."
        }
        Reason::NotCustodian | Reason::NotOwed => "Give the act up.",
        Reason::NoSuchTurn => {
            "Give an `attend` up. Make a `send` again, under a new id, with `turn` stated as `none`."
        }
        Reason::NotHeld => {
            "Make the pull again, in the same turn, a task at a time, giving up each that is refused."
        }
        Reason::FetchUnnamed => "Give the pull up.",
        Reason::BuiltIn => "Give the act up: made again, under any id, by anyone, it never lands.",
        Reason::PortTaken => {
            "Start again with `--port` naming another port, or `0` for one that the system chooses, which `server.ready` then gives."
        }
        Reason::DataUnusable => {
            "Start again with `--data` naming another directory, or a path where nothing is, which the start makes."
        }
        Reason::StoreUnopened => {
            "Start again with `--data` naming another directory, or a path where nothing is, which the start makes; leave this one as it is, since it may keep what was served."
        }
        Reason::VolumeFull => {
            "Free space on the volume that holds the data directory, leaving the directory itself as it is, or start again with `--data` naming a directory on another volume."
        }
        Reason::NoSession => {
            "Run the same command again in the session's own worktree, with `MUNUS_KEY` as its start set it; if no session is kept there either, give the act up and tell the person who runs the session."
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
            "Give the act up: what it names has ended, and no act on it lands. Read it where how it ended matters, as a task a take found answered."
        }
        Reason::NotEligible => charter::NOT_ELIGIBLE_FIX,
        Reason::Undeclared => charter::UNDECLARED_FIX,
        Reason::NoPower => charter::NO_POWER_FIX,
        Reason::SettingsRefused => {
            "Give the start up, and tell the person who runs the server which setting is refused and the change its details name; `munus config show` gives each setting and where its value came from."
        }
        Reason::DoorUnreachable => call::DOOR_UNREACHABLE_FIX,
        Reason::StoreUntrusted => start::STORE_UNTRUSTED_FIX,
    }
}

/// The usual causes of the HTTP API's reasons, the refusals of a call before or around the plane,
/// each named for its reason, so that [`causes`] keeps one line for each.
mod call {
    /// The usual causes of `unauthenticated`.
    pub(super) const UNAUTHENTICATED: &str = "The call carried no `authorization` header, one not written `Bearer <token>`, or a token the server did not make: another server's, or one from before a restart in memory, which makes a new token.";
    /// The usual causes of `foreign_host`.
    pub(super) const FOREIGN_HOST: &str = "The call named no host, or came through another name for this machine, as a web page's own name does once its address is rebound here, or through a proxy that rewrote `Host`.";
    /// The usual causes of `unknown_route`.
    pub(super) const UNKNOWN_ROUTE: &str = "A word of the path is misspelt, its version `/v1/` is missing, or the route belongs to another version of `munus`.";
    /// The usual causes of `wrong_method`.
    pub(super) const WRONG_METHOD: &str = "The call was a `GET` of a route that takes `POST`, or of another method than the route takes.";
    /// The usual causes of `too_large`.
    pub(super) const TOO_LARGE: &str = "An act carries a whole file, a long log or a large result as its content, or the client sent more than the body it declared.";
    /// The usual causes of `malformed`.
    pub(super) const MALFORMED: &str = "The body is not JSON, or not the route's shape: a field missing or of another type, or an `as` that is neither a seat nor `owner`; the header `munus-principal` is missing or not text; or a parameter lies outside its range.";
    /// The usual causes of `unknown_space`.
    pub(super) const UNKNOWN_SPACE: &str = "The space is misspelt, or the server was started with another `--space`: a server serves one space.";
    /// The usual causes of `not_built`.
    pub(super) const NOT_BUILT: &str = "The call uses an act, a form, a value, a read or a thing that this version does not take yet, or the plane refused it for a reason that the registry does not hold yet; `stop` says which.";
    /// What `unavailable` says.
    pub(super) const UNAVAILABLE_MESSAGE: &str =
        "The plane's store did not answer, and what was asked may or may not have been done.";
    /// The usual causes of `unavailable`.
    pub(super) const UNAVAILABLE: &str = "The store was busy or stopped, the answer to a commit was lost, or the server was stopping.";
    /// The usual causes of `busy`.
    pub(super) const BUSY: &str = "Many agents wait at once on one server, each wait holding a connection until what it names ends or its seconds pass; the server keeps the rest of its connections for acts, signals and reads.";
    /// The usual causes of `door_unreachable`.
    pub(super) const DOOR_UNREACHABLE: &str = "The URL is in `https`, which this version does not ring yet, or in a scheme other than `http`; it names a user or a password, or no host; or its host is written as an address that is not public, such as this machine's, a private network's or a cloud's metadata service, which the server's `doors.allow` does not name.";
    /// What to do about `door_unreachable`.
    pub(super) const DOOR_UNREACHABLE_FIX: &str = "Open the door again at an `http` URL with no user or password, at a public address or one the server's `doors.allow` names; for a door inside the server's network, ask whoever runs the server to name its range there.";
}

/// The usual causes of the reasons a server's start gives where it does not come to listen, each
/// named for its reason, so that [`causes`] keeps one line for each.
mod start {
    /// The usual causes of `port_taken`.
    pub(super) const PORT_TAKEN: &str = "Another program listens at that port on `127.0.0.1`, another `munus serve` among them, as at 7117 when no `--port` is given.";
    /// The usual causes of `data_unusable`.
    pub(super) const DATA_UNUSABLE: &str = "`--data` names something that is not a directory; group or others may write to the directory, or another user owns it; its `token` is a link, no regular file, another user's, open to group or others, unreadable to this user, or holds no token; the directory cannot be written, or its volume keeps no hard links; or the start is on the system's clock, and the directory keeps a time ahead of that clock, as one served with `--clock held` may.";
    /// The usual causes of `volume_full`.
    pub(super) const VOLUME_FULL: &str = "The disk or the partition that holds the directory has filled, as logs, builds and caches fill one, or this user has used the quota that the system grants it there: a start writes there a draft of its token, even where a token is kept, and a new store with its log and its anchor where none is.";
    /// What `store_untrusted` says.
    pub(super) const STORE_UNTRUSTED_MESSAGE: &str = "The start cannot trust the store's server as the store's address asks: the address names TLS the store does not speak, its CA bundle cannot be read, the server speaks no TLS, or its certificate does not verify against that bundle for the host the address names.";
    /// The usual causes of `store_untrusted`.
    pub(super) const STORE_UNTRUSTED: &str = "The address names an `sslmode` other than `verify-full` or `disable`, `verify-full` with no `sslrootcert`, `sslrootcert=system`, or `sslrootcert` with no `sslmode` or with `disable`; it names TLS in the form `key=value`, where the store reads TLS in the form `postgresql://…?sslmode=…` alone; the bundle that `sslrootcert` names is missing, unreadable or holds no certificate; the server was started without TLS; or its certificate was issued by a CA the bundle does not hold, for another host than the address names, or is outside the time it is valid in.";
    /// What `store_untrusted` asks.
    pub(super) const STORE_UNTRUSTED_FIX: &str = "Address the store as `postgresql://…?sslmode=verify-full&sslrootcert=<bundle>`, `<bundle>` the server's CA certificates; if still refused, give the start up and tell the person who runs the database: the server must speak TLS, with an in-date certificate naming the host.";
    /// What `settings_refused` says.
    pub(super) const SETTINGS_REFUSED_MESSAGE: &str =
        "The start's settings hold a value that its mode does not serve, or that no setting takes.";
    /// The usual causes of `settings_refused`.
    pub(super) const SETTINGS_REFUSED: &str = "The settings file that `--config` names is missing, unreadable, past its cap of 1 MiB or no TOML, or holds a key that no setting names; a value in it, or in a `MUNUS_*` variable, is not of the kind its setting takes; a store in a directory names no `store.data`, or a store in memory names one; a development server is asked to listen on another address than `127.0.0.1`; a production start is given what development alone serves: a held clock, the store in memory, or development's identity, whose principal each call states; or `doors.token` names a file this server cannot read, or one that holds no token.";
    /// The usual causes of `store_unopened`.
    pub(super) const STORE_UNOPENED: &str = "The directory holds a ledger with no anchor, or an anchor that holds the space with no ledger, as when a file was removed or restored alone; a file there is one that this version of `munus` cannot read, or that this user cannot open or lock; or the store failed as the space was made or read.";
}

/// The usual causes of the reasons a leaf gives about its session, before or around a call: no
/// session at its key, no server at the session's address, and an act whose answer was lost, each
/// named for its reason, so that [`causes`] keeps one line for each.
mod session {
    /// The usual causes of `no_session`.
    pub(super) const NO_SESSION: &str = "The command runs in another worktree than its session's, whose name is the key where `MUNUS_KEY` is unset, or under another `MUNUS_KEY` than the session's start set; no session's start has run for this agent; or the session's file was removed.";
    /// The usual causes of `not_running`.
    pub(super) const NOT_RUNNING: &str = "The server the session was registered at has stopped, or was never started on this machine; or it listens at another port than the session names, as one started with another `--port` does.";
    /// The usual causes of `token_unreadable`.
    pub(super) const TOKEN_UNREADABLE: &str = "No `munus serve --data` has kept a token in the data directory that the session names, as one served in memory keeps none; or its file is another user's, open to group or others, a link, or holds no token.";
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
