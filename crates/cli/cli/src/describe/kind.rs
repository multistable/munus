// SPDX-License-Identifier: Apache-2.0
//! What a key of `describe` names, and every name of each kind.

use wire::{Code, Description, Reason};

use crate::Tree;
use crate::words::WORDS;

/// What a key names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// A leaf, by its path.
    Leaf,
    /// The leaves at or under a path.
    Tree,
    /// A word of the specification.
    Word,
    /// A reason of the registry.
    Reason,
    /// A code.
    Code,
}

impl Kind {
    /// What a name may name, in the order a name with no key is answered.
    pub(super) const ANSWERED: [Self; 4] = [Self::Leaf, Self::Reason, Self::Code, Self::Word];

    /// Returns the key that names the kind, which its description carries.
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Leaf => Description::LEAF,
            Self::Tree => Description::TREE,
            Self::Word => Description::WORD,
            Self::Reason => Description::REASON,
            Self::Code => Description::CODE,
        }
    }

    /// Returns the kind that `key` names.
    pub(super) fn named(key: &str) -> Option<Self> {
        [Self::Leaf, Self::Tree, Self::Word, Self::Reason, Self::Code]
            .into_iter()
            .find(|kind| kind.key() == key)
    }

    /// Returns every name of the kind on `tree`, in order.
    pub(super) fn names(self, tree: &Tree) -> Vec<&str> {
        match self {
            Self::Leaf | Self::Tree => tree
                .commands()
                .iter()
                .map(|command| command.leaf().path.as_str())
                .collect(),
            Self::Word => WORDS.iter().map(|(word, _)| *word).collect(),
            Self::Reason => Reason::ALL.iter().map(|reason| reason.name()).collect(),
            Self::Code => Code::ALL.iter().map(|code| code.name()).collect(),
        }
    }
}
