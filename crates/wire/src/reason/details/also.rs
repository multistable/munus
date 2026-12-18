// SPDX-License-Identifier: Apache-2.0
//! The keys that some refusals carry beyond those their reason declares, each with its meaning.

use super::Reason;

/// What a refusal by a guard that counts messages in a window carries: the line, and from when the
/// guard admits the message. Each rests on what the act's author may read: its own principal's
/// messages, or those between its seat and the party it names.
const IN_A_WINDOW: &[(&str, &str)] = &[
    (
        "line",
        "The line in force, as `charter.limits` writes it, such as `10/1m`: a text, always carried.",
    ),
    (
        "until",
        "The instant of the ledger's time, in seconds, from which the guard would admit the same message, nothing more being said before then: a whole number as a text, left out where no wait is enough, the message alone counting more than the line allows.",
    ),
];

/// The keys that a refusal carries beyond those its reason declares, each with its meaning, for
/// the reasons that have any: a list or a null is never declared, since a declared key is a text
/// that is not empty, and a key is never declared after its reason is added.
pub(super) const ALSO: &[(Reason, &[(&str, &str)])] = &[
    (Reason::Rate, IN_A_WINDOW),
    (Reason::Burst, IN_A_WINDOW),
    (Reason::Pair, IN_A_WINDOW),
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
        &[(
            "nearest",
            "The declared names nearest the one the act named, nearest first: a list of texts, always carried, and empty where none is near.",
        )],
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
