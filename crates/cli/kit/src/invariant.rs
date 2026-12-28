// SPDX-License-Identifier: Apache-2.0
//! The invariants a journey holds, each named in the kit's own words, said in one sentence, and
//! mapped to what the specification states of it: a property of §11, or the section that states
//! the rule. [`FIRST_RUNG`] is the one list of those the first rung must hold, and how much of
//! each.

/// A property of an implementation that a journey holds, pass or fail, under injected faults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Invariant {
    /// `nothing-lost`.
    NothingLost,
    /// `one-act-per-id`.
    OneActPerId,
    /// `shown-before-done`.
    ShownBeforeDone,
    /// `endings-reach-the-sender`.
    EndingsReachTheSender,
    /// `canceled-stays-canceled`.
    CanceledStaysCanceled,
    /// `loops-are-cut-off`.
    LoopsAreCutOff,
    /// `wakes-within-budget`.
    WakesWithinBudget,
    /// `audience-only`.
    AudienceOnly,
    /// `explained-on-one-read`.
    ExplainedOnOneRead,
    /// `one-close-per-set`.
    OneClosePerSet,
    /// `no-place-overfilled`.
    NoPlaceOverfilled,
    /// `ended-holds-are-powerless`.
    EndedHoldsArePowerless,
    /// `addresses-stay-with-their-holder`.
    AddressesStayWithTheirHolder,
    /// `tells-are-free`.
    TellsAreFree,
    /// `tampering-is-found`.
    TamperingIsFound,
}

/// Every invariant, in the kit's order.
pub const ALL: [Invariant; 15] = [
    Invariant::NothingLost,
    Invariant::OneActPerId,
    Invariant::ShownBeforeDone,
    Invariant::EndingsReachTheSender,
    Invariant::CanceledStaysCanceled,
    Invariant::LoopsAreCutOff,
    Invariant::WakesWithinBudget,
    Invariant::AudienceOnly,
    Invariant::ExplainedOnOneRead,
    Invariant::OneClosePerSet,
    Invariant::NoPlaceOverfilled,
    Invariant::EndedHoldsArePowerless,
    Invariant::AddressesStayWithTheirHolder,
    Invariant::TellsAreFree,
    Invariant::TamperingIsFound,
];

/// How much of an invariant a rung must hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// All of it.
    Whole,
    /// The part this names.
    Only(&'static str),
}

/// The invariants the first rung must hold, through a running program and under faults, and how
/// much of each: one list, in one place.
pub const FIRST_RUNG: [(Invariant, Part); 12] = [
    (
        Invariant::NothingLost,
        Part::Only("until a restore, whose brief to each author is not built"),
    ),
    (Invariant::OneActPerId, Part::Whole),
    (Invariant::ShownBeforeDone, Part::Whole),
    (Invariant::EndingsReachTheSender, Part::Whole),
    (Invariant::CanceledStaysCanceled, Part::Whole),
    (Invariant::LoopsAreCutOff, Part::Whole),
    (Invariant::WakesWithinBudget, Part::Whole),
    (Invariant::ExplainedOnOneRead, Part::Whole),
    (
        Invariant::EndedHoldsArePowerless,
        Part::Only("inside the ledger"),
    ),
    (Invariant::AddressesStayWithTheirHolder, Part::Whole),
    (Invariant::TellsAreFree, Part::Whole),
    (Invariant::TamperingIsFound, Part::Only("by the hash chain")),
];

impl Invariant {
    /// Returns its name in the kit's words, as the scoreboard writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::NothingLost => "nothing-lost",
            Self::OneActPerId => "one-act-per-id",
            Self::ShownBeforeDone => "shown-before-done",
            Self::EndingsReachTheSender => "endings-reach-the-sender",
            Self::CanceledStaysCanceled => "canceled-stays-canceled",
            Self::LoopsAreCutOff => "loops-are-cut-off",
            Self::WakesWithinBudget => "wakes-within-budget",
            Self::AudienceOnly => "audience-only",
            Self::ExplainedOnOneRead => "explained-on-one-read",
            Self::OneClosePerSet => "one-close-per-set",
            Self::NoPlaceOverfilled => "no-place-overfilled",
            Self::EndedHoldsArePowerless => "ended-holds-are-powerless",
            Self::AddressesStayWithTheirHolder => "addresses-stay-with-their-holder",
            Self::TellsAreFree => "tells-are-free",
            Self::TamperingIsFound => "tampering-is-found",
        }
    }

    /// Returns the part of it that counts, where [`FIRST_RUNG`] names one; none where it is whole,
    /// or is not on the list.
    #[must_use]
    pub fn part(self) -> Option<&'static str> {
        FIRST_RUNG.iter().find_map(|(listed, part)| match part {
            Part::Only(named) if *listed == self => Some(*named),
            Part::Only(_) | Part::Whole => None,
        })
    }

    /// Returns what it says, in one sentence.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::NothingLost => {
                "Every open task is with the plane or with one custodian, and every task that is not open ended exactly once; where a restore loses entries, each author's brief names the last bookmark that survived, so that it can make the lost acts again under their ids."
            }
            Self::OneActPerId => {
                "An act made again under its id is recorded once, and answered with its recorded outcome and what has become of it since."
            }
            Self::ShownBeforeDone => {
                "Only a turn that shows a task to its agent delivers it: a task that a runtime took and never showed ends or is put aside, and its sender hears of it; where a seat has several holders, each holder's turn counts for that holder alone."
            }
            Self::EndingsReachTheSender => {
                "However a task ends, its sender is served that ending, a sender that was away when it happened included."
            }
            Self::CanceledStaysCanceled => "A canceled task is handed to no one afterwards.",
            Self::LoopsAreCutOff => {
                "An exchange that would go on for ever is cut off by a stated line, and each side's refusal names that line."
            }
            Self::WakesWithinBudget => {
                "A sleeping agent is woken once for arrivals that come close together, and within its daily budget of wakes."
            }
            Self::AudienceOnly => "What a message says reaches its audience and no one else.",
            Self::ExplainedOnOneRead => {
                "A task's history is one read away, and every refusal carries the rule behind it and the way to clear it."
            }
            Self::OneClosePerSet => {
                "A set closes at most once, counts each principal once, and counts nothing after its close."
            }
            Self::NoPlaceOverfilled => {
                "A place is never held twice at once, and a count never goes past the line set for it."
            }
            Self::EndedHoldsArePowerless => "Once a hold has ended, nothing is accepted under it.",
            Self::AddressesStayWithTheirHolder => {
                "An address held by one runtime is not taken by another party, and of two runtimes of one principal one acts while the other is fenced and hears of it."
            }
            Self::TellsAreFree => {
                "A message that asks for nothing ends completed once it is seen, and costs its recipient no turn."
            }
            Self::TamperingIsFound => {
                "The ledger shows it when someone edits or adds an entry without going through the plane."
            }
        }
    }

    /// Returns what the specification states of it: properties of §11, then sections.
    #[must_use]
    pub const fn stated(self) -> &'static [&'static str] {
        match self {
            Self::NothingLost => &["P2", "P4", "L1", "P7", "§1.1"],
            Self::OneActPerId => &["P7"],
            Self::ShownBeforeDone => &["P16", "L1"],
            Self::EndingsReachTheSender => &["P4", "L1"],
            Self::CanceledStaysCanceled => &["P4"],
            Self::LoopsAreCutOff => &["§6.7"],
            Self::WakesWithinBudget => &["L4", "§6.7"],
            Self::AudienceOnly => &["P9", "P15"],
            Self::ExplainedOnOneRead => &["§8.1"],
            Self::OneClosePerSet => &["P6", "L3"],
            Self::NoPlaceOverfilled => &["P1"],
            Self::EndedHoldsArePowerless => &["P3", "P10"],
            Self::AddressesStayWithTheirHolder => &["P14", "L5"],
            Self::TellsAreFree => &["P11", "P12"],
            Self::TamperingIsFound => &["P8"],
        }
    }
}
