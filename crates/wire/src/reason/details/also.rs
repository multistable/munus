// SPDX-License-Identifier: Apache-2.0
//! The keys that some refusals carry beyond those their reason declares, each with its meaning.

use super::Reason;

/// The line in force of a guard that counts messages in a window.
const LINE: (&str, &str) = (
    "line",
    "The line in force, as `charter.limits` writes it, such as `10/1m`: a text, always carried.",
);

/// What a refusal by the rate or the burst carries: the line, and from when the guard that refused
/// admits the message. Each rests on its own principal's messages, which the act's author may read.
const IN_A_WINDOW: &[(&str, &str)] = &[
    LINE,
    (
        "until",
        "The instant of the ledger's time, in seconds, from which the guard that refused would admit the same message, nothing more being said before then; another guard may still refuse it then, with its own `until`: a whole number as a text, left out where no wait is enough, the message alone counting more than the line allows.",
    ),
];

/// What a refusal by the limit for a pair carries: the line alone. Its count can hold a gated send
/// to the author's seat by the party it names, which the author may not read while it waits, and
/// the second the window frees would tell when that send was made.
const OF_A_PAIR: &[(&str, &str)] = &[LINE];

/// The keys that a refusal carries beyond those its reason declares, each with its meaning, for
/// the reasons that have any: a list or a null is never declared, since a declared key is a text
/// that is not empty, and a key is never declared after its reason is added.
pub(super) const ALSO: &[(Reason, &[(&str, &str)])] = &[
    (Reason::Rate, IN_A_WINDOW),
    (Reason::Burst, IN_A_WINDOW),
    (Reason::Pair, OF_A_PAIR),
    (
        Reason::IdConflict,
        &[(
            "recorded",
            "The id of the fact that the act recorded under the id opened or holds, as its receipt named it: a text, always carried, or null where that act opened and holds nothing.",
        )],
    ),
    (
        Reason::PortTaken,
        &[(
            "setting",
            "The path of the setting that names the port, `listen.port` or `a2a.port`: a text, carried where the start names the setting, as every start of `munus serve` does.",
        )],
    ),
    (
        Reason::Undeclared,
        &[
            (
                "nearest",
                "The declared names nearest the one the act named, nearest first: a list of texts, always carried, and empty where none is near.",
            ),
            (
                "address",
                "The first address of a send whose role the space does not declare, in the order the send states its addresses, as `<role>/<key>`: a text, carried for a send, and left out for any other act.",
            ),
        ],
    ),
    (
        Reason::SelectionRepeats,
        &[(
            "address",
            "The first address the act names twice: of those it names more than once, the one whose second mention comes first in the order it states them, as `<role>/<key>`: a text, always carried.",
        )],
    ),
    (
        Reason::SelectionCap,
        &[(
            "line",
            "The line in force, the most addresses one act may name, as `charter.limits` writes it under `selections`, such as `10000`: a whole number as a text, always carried.",
        )],
    ),
    (
        Reason::Repeat,
        &[
            (
                "address",
                "The first of the send's addresses, in the order it states them, that holds an unattended copy of the same message from the seat the send is made as, as `<role>/<key>`: a text, always carried.",
            ),
            (
                "count",
                "How many of the send's addresses hold such a copy, `address` among them: a whole number as a text, always carried. Where it is every address the send names, the send is the earlier one again.",
            ),
        ],
    ),
    (
        Reason::Full,
        &[(
            "holders",
            "Who holds the seat's places, as the role's `listed` lets the taker read: a list of texts, each a principal for a registration or the agent's seat its taker acted as for a binding, always carried.",
        )],
    ),
    (
        Reason::CapacityEnded,
        &[(
            "nearest",
            "The capacities its author holds at the seat it acts as, nearest the one named first: a list of texts, always carried, and empty where none is near.",
        )],
    ),
];
