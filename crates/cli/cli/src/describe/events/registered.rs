// SPDX-License-Identifier: Apache-2.0
//! The registry's table: for each name of the log, in the order of `serve::Event::NAMES`, what it
//! tells, the level of its line and each field its line may carry after `event` and `level`, with
//! its meaning, written here once. `Event::level` decides each line's level; this table describes
//! it, and a test of `serve::event` holds the two together, as it holds each line's fields to its
//! name's.

use wire::Level;

/// A name of the log, as the registry describes it.
pub(crate) struct Registered {
    /// The name.
    pub(crate) name: &'static str,
    /// The level of its line.
    pub(crate) level: Level,
    /// What it tells.
    pub(crate) meaning: &'static str,
    /// The key of each field its line may carry after `event` and `level`, with its meaning, in
    /// the line's order.
    pub(crate) fields: &'static [(&'static str, &'static str)],
}

/// The space an event is in.
const SPACE: (&str, &str) = ("space", "The space the event is in.");

/// The task an event is about.
const TASK: (&str, &str) = ("task", "The task, by its id, as the plane names it.");

/// An entry's place in a ledger.
const REVISION: (&str, &str) = (
    "revision",
    "The revision of the entry: its place in the space's ledger, a whole number written as a string.",
);

/// What a failure's line says after where it failed: its kind, the program's words, and how often.
const FAILURE: [(&str, &str); 3] = [
    (
        "kind",
        "What failed: `store`, the store did not answer; `fault`, a fault of the program; `not_built`, what the program does not build yet; `unsure`, whether the call's commit was made cannot be said; `refused`, what the call would have sent was refused before it left.",
    ),
    (
        "note",
        "The program's own words of what failed: ids, counts and states, never what a message says.",
    ),
    (
        "repeated",
        "How many times the same failure came again since the log last said it, a whole number written as a string; absent where the line says it for the first time.",
    ),
];

/// A failure's fields, in a space.
const FAILED: [(&str, &str); 4] = [SPACE, FAILURE[0], FAILURE[1], FAILURE[2]];

/// Why a front stopped.
const WHY: (&str, &str) = (
    "why",
    "Why it stopped: `interrupted`, as by `SIGINT`, or `terminated`, as by `SIGTERM`.",
);

/// Why a server stopped.
const STOPPED: (&str, &str) = (
    "why",
    "Why it stopped: `interrupted`, as by `SIGINT`; `terminated`, as by `SIGTERM`; or `store_moved`, where it found its store put back under it, by a restore beside it, and ended itself as `SIGTERM` ends it, exiting `1`.",
);

/// The act a line is of.
const ACT: (&str, &str) = ("act", "The act's word, as the wire spells it.");

/// Every name of the log, in the order of [`Event::NAMES`], as the registry describes it.
pub(crate) const REGISTERED: [Registered; 24] = [
    Registered {
        name: "server.ready",
        level: Level::Info,
        meaning: "The server listens: where a client calls it and how it was started. It is the first line of a server's log.",
        fields: &[
            (
                "mode",
                "The mode it runs in: `development` or `production`.",
            ),
            (
                "warning",
                "What the start warns of: in development, that the server is for this machine alone; in production, that A2A's clients call an address of plain HTTP. Absent where there is nothing to warn of.",
            ),
            ("api", "The address a client calls."),
            (
                "a2a",
                "The address A2A's clients call, where it serves A2A.",
            ),
            ("space", "The one space it serves."),
            (
                "owner",
                "The principal that holds the space's `owner` seat.",
            ),
            (
                "storage",
                "Where it keeps what it serves: `memory`, `directory` or `postgres`.",
            ),
            (
                "data",
                "The directory that keeps the store, where `storage` is `directory`; beside a store on Postgres, the directory that keeps its anchor, as `store.data` names it.",
            ),
            (
                "postgres",
                "The store on Postgres, where `storage` is `postgres`: its address and the one `munus migrate` uses, each as `munus config show` gives it; under `password_file`, the file `store.password_file` names, or under `password`, `MUNUS_STORE_PASSWORD`, where the password is given in the environment; its schema, its pool and its timeout.",
            ),
            (
                "clock",
                "What it takes its time from: `system`, or `held`, a clock only a call moves.",
            ),
            (
                "identity",
                "Who it takes a caller to be: the principal the call states, in development, or the one an issuer's token names, with `oidc`.",
            ),
            (
                "token",
                "The development credential a session presents, in development alone: the one value of the log that is a credential.",
            ),
            (
                "issuers",
                "The issuers whose tokens it takes, with `oidc`, their addresses as `munus config show` gives them.",
            ),
            (
                "charter",
                "The digest of the charter its settings declare, where they declare one.",
            ),
            (
                "next_actions",
                "In development, the commands that may follow, each written to run as it is: where the server keeps its token, the start of a session at this server, at the first of the roles its settings declare whose seats are its keys, in the order of their names, or at `agent`, for an agent to put its own role in its place, where they declare none, and `munus register --help` where they declare roles and none of that kind; where it keeps it nowhere, `munus serve --help`, which shows how to start a server that keeps it. Absent in production.",
            ),
        ],
    },
    Registered {
        name: "restore.recorded",
        level: Level::Info,
        meaning: "A start recorded a restore of the space's store before it listened: the restore's own entry, one generation on and past every revision issued before it, then the end of each hold the copy held live. It comes before the charter's lines, and a later start of the same store says none.",
        fields: &[
            SPACE,
            (
                "generation",
                "The generation the restore's own entry begins, a whole number written as a string.",
            ),
            REVISION,
            (
                "ended",
                "How many holds the restore ended, each by an entry of its own after the restore's, a whole number written as a string.",
            ),
        ],
    },
    Registered {
        name: "charter.applied",
        level: Level::Info,
        meaning: "A start's `rule`, made as the space's owner before it listened, made a role or a line of §6.7 of its charter stand as the settings say.",
        fields: &[
            ("role", "The role, where the line is of a role."),
            (
                "limit",
                "The line of §6.7, by its name, where the line is of a line of the charter.",
            ),
            (
                "value",
                "The line's value, in its form, where the line is of a line of the charter.",
            ),
            (
                "change",
                "`declared`, where the store lacked it or held no owner's value of it, or `amended`, where it held it otherwise.",
            ),
            (
                "id",
                "The id of the `rule`, which carries the charter's digest and the revision the start read.",
            ),
        ],
    },
    Registered {
        name: "charter.extra",
        level: Level::Info,
        meaning: "A role or a line of §6.7 that the store holds and the start's charter leaves out, kept as it stands.",
        fields: &[
            ("role", "The role, where the line is of a role."),
            (
                "limit",
                "The line of §6.7, by its name, where the line is of a line of the charter.",
            ),
            (
                "value",
                "The value the store holds of the line, where the line is of a line of the charter.",
            ),
        ],
    },
    Registered {
        name: "charter.unread",
        level: Level::Info,
        meaning: "The lines of §6.7 that the store holds and the settings leave out could not be read as the server started, so none is named; the server serves as it is, and a later start names each, as `charter.extra`.",
        fields: &[
            ("cause", "What kept them from being read."),
            ("note", "What the line means, in the program's words."),
        ],
    },
    Registered {
        name: "issuer.unchecked",
        level: Level::Info,
        meaning: "An issuer the start trusts is named with no `org`: its tokens are taken as a workload's, and the claims `unchecked` names are not checked. Said once, at the start.",
        fields: &[
            ("prefix", "The issuer's prefix, which names it."),
            (
                "unchecked",
                "The claims that an issuer named with an `org` holds its tokens to, and this one does not.",
            ),
        ],
    },
    Registered {
        name: "courier.failed",
        level: Level::Info,
        meaning: "The courier's loop, or its pass of a space, failed; the loop goes on, or starts again.",
        fields: &FAILED,
    },
    Registered {
        name: "courier.held",
        level: Level::Error,
        meaning: "The courier's pass of a space met a reaction the program does not build yet, which stays due until a release builds it, a wake for 24 hours at most, and went on without it. The line's `note` names the reaction; the move is a later release of munus that builds it.",
        fields: &FAILED,
    },
    Registered {
        name: "follower.failed",
        level: Level::Info,
        meaning: "A space's follower failed, and starts again.",
        fields: &FAILED,
    },
    Registered {
        name: "teller.failed",
        level: Level::Info,
        meaning: "What tells the log what lands failed, and goes on from its last line.",
        fields: &FAILED,
    },
    Registered {
        name: "bell.refused",
        level: Level::Error,
        meaning: "A bell the server never sent, refused before it left: an address that `doors.allow` does not allow, plain HTTP to an address it does not name, a URL or a certificate the server cannot take, or the workload token's file, which `doors.token` names, unreadable or holding a token that no header can carry. The line's `note` names the case and the door: allow the address in `doors.allow`, make the file `doors.token` names readable, holding a token a header can carry, or mend the registration's door.",
        fields: &FAILED,
    },
    Registered {
        name: "bell.unanswered",
        level: Level::Info,
        meaning: "A bell got no reply: an answer that is none, none in time, or a bell not rung before its time passed. Its hand runs out, and its key is tried again.",
        fields: &[
            SPACE,
            (
                "registration",
                "The registration whose door the bell was rung at, by its id, as `munus read door` names it.",
            ),
            ("task", "The task the bell handed, by its id."),
            (
                "attempt",
                "The attempt it belongs to, counted at its key since the last reply, a whole number written as a string.",
            ),
            (
                "why",
                "Why no reply came: `status`, the door answered with another status than 200; `timed_out`, no whole answer came in time; `unreached`, no connection was made; `too_large`, the answer was past the cap; `broken`, the connection broke or no HTTP answer came; `garbled`, the door answered 200 with no reply; `late`, its time had passed before it was rung.",
            ),
            (
                "status",
                "The status the door answered with, written as a string, where `why` is `status`.",
            ),
            (
                "next",
                "When its key's next attempt falls due, in seconds of the store's time since 1970, written as a string, unless an act takes or ends the task first.",
            ),
        ],
    },
    Registered {
        name: "wake.refused",
        level: Level::Error,
        meaning: "A wake's call the server never sent, refused before it left as `bell.refused` tells of a bell. The line's `note` names the case and the door: allow the address in `doors.allow`, make the file `doors.token` names readable, holding a token a header can carry, or mend the registration's door.",
        fields: &FAILED,
    },
    Registered {
        name: "call.failed",
        level: Level::Error,
        meaning: "A call on a space that the server answered `internal_error` or `unavailable`, with no word of what failed: the line gives its words. The line's `note` names the case: with `kind` `store` or `unsure`, the store did not answer, and the call made again once it answers is answered; with `fault`, a fault of the program, which a later release of munus mends.",
        fields: &FAILED,
    },
    Registered {
        name: "caller.unseated",
        level: Level::Error,
        meaning: "A call over A2A refused, since its principal has no address to act as, or since the role of the seat it would act as is one the space does not declare or one that does not admit the principal: its answer names no setting, and this line does. The line's `note` names the case and the change: name the principal in `a2a.callers`, or declare the role in `charter.roles`, or admit the principal in its `eligible`.",
        fields: &FAILED,
    },
    Registered {
        name: "act.landed",
        level: Level::Info,
        meaning: "The ledger took an act, or a reaction of the plane: a line for each entry of a space's ledger, in its order.",
        fields: &[
            SPACE,
            ACT,
            (
                "id",
                "The digest of the act's id, as of a content that is the id's text, since a caller chose the id; absent where the plane made the id, which `revision` then names.",
            ),
            REVISION,
            (
                "as",
                "The role of the seat it was made as, `owner` for the space's owner; absent for the plane's own.",
            ),
            (
                "task",
                "The task the act is on, where it is on one; absent where it is on none or on several.",
            ),
            (
                "to",
                "The role of each address a send is to, in its order; absent for another act.",
            ),
            (
                "opened",
                "The ids of what the act opened or holds, as its receipt names them; absent where there are none.",
            ),
        ],
    },
    Registered {
        name: "act.refused",
        level: Level::Info,
        meaning: "The plane refused an act, and its caller was answered. It is no entry of the ledger, and has no revision.",
        fields: &[
            SPACE,
            ACT,
            (
                "id",
                "The digest of the act's id, as of a content that is the id's text.",
            ),
            ("code", "The refusal's code, as its caller was told it."),
            ("reason", "The refusal's reason, as its caller was told it."),
            (
                "answers",
                "Who can clear the refusal, as its caller was told it: `caller`, `owner` or `operator`.",
            ),
        ],
    },
    Registered {
        name: "task.ended",
        level: Level::Info,
        meaning: "An entry of the ledger ended a task. The line follows the entry's `act.landed`.",
        fields: &[
            SPACE,
            TASK,
            ("ending", "How the task ended."),
            ("detail", "The ending's detail, where it has one."),
            REVISION,
            (
                "seconds",
                "How many seconds the task was open, from its start to its end, a whole number written as a string.",
            ),
        ],
    },
    Registered {
        name: "log.dropped",
        level: Level::Info,
        meaning: "The log had no room for this many lines, told while its reader took none, and wrote them nowhere.",
        fields: &[(
            "lines",
            "How many lines were dropped, a whole number written as a string.",
        )],
    },
    Registered {
        name: "server.stopped",
        level: Level::Info,
        meaning: "The server stopped, its held calls dropped.",
        fields: &[STOPPED],
    },
    Registered {
        name: "front.ready",
        level: Level::Info,
        meaning: "A front read its agent's card and attends its seat.",
        fields: &[
            ("card", "The agent's name, as its card gives it."),
            (
                "binding",
                "The binding its interface is called in, as the card names it.",
            ),
            ("seat", "The seat it attends."),
            (
                "at_once",
                "How many of its tasks the front holds at the agent at once, a whole number written as a string.",
            ),
        ],
    },
    Registered {
        name: "front.failed",
        level: Level::Info,
        meaning: "A front could not carry a task, or a call of its loop failed, and it goes on.",
        fields: &[
            ("seat", "The seat the front attends."),
            FAILURE[0],
            FAILURE[1],
            FAILURE[2],
        ],
    },
    Registered {
        name: "front.through",
        level: Level::Info,
        meaning: "munus took an act of a front's that one of its limits had held back, the act going through at last.",
        fields: &[
            ("seat", "The seat the front attends."),
            (
                "note",
                "The front's own words of what went through: the task and the act, never what the act says.",
            ),
        ],
    },
    Registered {
        name: "front.stopped",
        level: Level::Info,
        meaning: "A front stopped, after a signal.",
        fields: &[WHY],
    },
];
