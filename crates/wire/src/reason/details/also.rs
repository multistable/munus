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
    (
        Reason::InvalidUsage,
        &[
            (
                "option",
                "The option the call gave that its form does not take beside the rest of the call, as the line spells it, such as `--wake` beside a list of addresses; of several, the first the command's template names: a text, carried where an option is the cause, and left out otherwise.",
            ),
            (
                "words",
                "The most words a line holds after the program's name, which the line passed, such as `64`: a whole number as a text, carried where that is the cause, and left out otherwise.",
            ),
            (
                "characters",
                "The most characters one word of the command's line holds, which a word of the line passed, such as `128`: a whole number as a text, carried where that is the cause, and left out otherwise, as where the line also passes `words`, which is counted first.",
            ),
        ],
    ),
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
        Reason::DataUnusable,
        &[(
            "cause",
            "What the command met: one of the causes that this reason's entry lists, word for word: a text, carried in every such refusal of `munus serve` and of `munus restore`.",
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
                "The first of the send's addresses, in the order it states them, to which the seat the send is made as already said the same, still unattended or still waiting at its gate, as `<role>/<key>`: a text, always carried.",
            ),
            (
                "count",
                "How many of the send's addresses that is true of, `address` among them, whether one earlier send or several said the same: a whole number as a text, always carried.",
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
        Reason::RestoreMoved,
        &[(
            "store",
            "The store as the plan made again reads it, in the form its digest covers: an object of `stands`, `false` where no store stands, and else `true` with `era`, a whole number as a text, and `heads`, each space's head as `space`, `generation` and `revision`, the two numbers as texts; always carried.",
        )],
    ),
    (
        Reason::CopyUnfit,
        &[
            (
                "holds",
                "The schema version of the copy's image, such as `12`: a whole number as a text, carried where `why` is `other_release`, and left out otherwise.",
            ),
            (
                "reads",
                "The schema version this release reads, such as `13`: a whole number as a text, carried where `why` is `other_release`, and left out otherwise.",
            ),
            (
                "copy",
                "The copy's time, the latest instant of the ledger's time it holds, in seconds: a whole number as a text, carried where `why` is `time_ahead`, and left out otherwise.",
            ),
            (
                "now",
                "This machine's clock as the restore read it, in seconds: a whole number as a text, carried where `why` is `time_ahead`, and left out otherwise.",
            ),
        ],
    ),
    (
        Reason::CapacityEnded,
        &[(
            "nearest",
            "The capacities its author holds at the seat it acts as, nearest the one named first: a list of texts, always carried, and empty where none is near.",
        )],
    ),
];
