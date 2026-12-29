// SPDX-License-Identifier: Apache-2.0
//! The nouns: one type for each word of the specification, and the form the kernel is asked in.
//!
//! Types only, each citing the section that defines it.
//!
//! The words of the table of words (§12) each have exactly one type, named in [`WORDS`] and
//! nowhere else: a type is a word's by [`Word`], which only the table below implements. A word
//! enters the specification first; the test of the words, in `tests.rs` beside this module,
//! reads the table from `docs/spec/kernel.md` and fails on a word with no type, a word with two, and a type whose
//! word the table lacks.
//!
//! A position is a case of a closed sum that carries only its own fields: an act's, in
//! [`act::Gated`]; a task's, in [`task::Task`]; a hold's, in [`seats::Hold`]; a turn's, in
//! [`turn::Turn`]; a hand's, in [`hand::Hand`]; a set's, in [`saying::Set`]. A transition takes the case it leaves by
//! value and names every field of it.

pub mod act;
pub mod ask;
pub mod envelope;
pub mod hand;
pub mod heard;
pub mod ledger;
pub mod machine;
pub mod parties;
pub mod rules;
pub mod saying;
pub mod seats;
pub mod task;
pub mod turn;
pub mod verdict;

#[cfg(test)]
mod tests;

/// A word of the specification's table of words (§12): the type that is its one meaning.
pub trait Word {
    /// The word, as the table writes it.
    const WORD: &'static str;
}

/// Gives each type its word, and lists them: one row for each word of §12, in the table's
/// order. A row is the only way a type becomes a word's.
macro_rules! words {
    ($($word:literal => $module:ident::$ty:ident,)*) => {
        $(impl Word for $module::$ty {
            const WORD: &'static str = $word;
        })*

        /// Each word of the table of words (§12), with the type that is its one meaning, by
        /// name, in the table's order.
        pub const WORDS: &[(&str, &str)] = &[$((<$module::$ty as Word>::WORD, stringify!($ty)),)*];
    };
}

words! {
    "plane" => parties::Plane,
    "act" => act::Act,
    "installation" => rules::Installation,
    "compartment" => rules::Compartment,
    "enactment" => rules::Enactment,
    "protocol" => rules::Protocol,
    "rulebook" => rules::Rulebook,
    "owner" => rules::Owner,
    "attends" => parties::Attends,
    "seam" => parties::Seam,
    "credential" => parties::Credential,
    "card" => seats::Card,
    "door" => seats::Door,
    "runtime" => parties::Runtime,
    "turn" => turn::Turn,
    "footprint" => seats::Footprint,
    "audience" => machine::Audience,
    "effector" => machine::Effector,
    "witness" => rules::Witness,
    "judge" => rules::Judge,
    "objective" => rules::Objective,
    "power" => rules::Power,
    "grant" => rules::Grant,
    "subscription" => machine::Subscription,
    "budget" => ledger::Budget,
    "hand" => hand::Hand,
    "taken" => seats::Taken,
    "offer" => seats::Offer,
    "consequence" => rules::Consequence,
    "collision" => seats::Collision,
    "legal hold" => ledger::LegalHold,
}
