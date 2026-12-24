// SPDX-License-Identifier: Apache-2.0
//! What a key of `describe` names, and every name of each kind.

use wire::{Code, Description, Reason, SettingEntry};

use super::events::REGISTERED;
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
    /// An event of a server's log.
    Event,
    /// A setting of a server.
    Setting,
}

impl Kind {
    /// What a name may name, in the order a name with no key is answered: a leaf, a reason, a
    /// code, a word, an event, then a setting. An answer offers each other kind of the same name as
    /// a next action.
    pub(super) const ANSWERED: [Self; 6] = [
        Self::Leaf,
        Self::Reason,
        Self::Code,
        Self::Word,
        Self::Event,
        Self::Setting,
    ];

    /// Returns the key that names the kind, which its description carries.
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Leaf => Description::LEAF,
            Self::Tree => Description::TREE,
            Self::Word => Description::WORD,
            Self::Reason => Description::REASON,
            Self::Code => Description::CODE,
            Self::Event => Description::EVENT,
            Self::Setting => Description::SETTING,
        }
    }

    /// Returns the kind that `key` names.
    pub(super) fn named(key: &str) -> Option<Self> {
        [
            Self::Leaf,
            Self::Tree,
            Self::Word,
            Self::Reason,
            Self::Code,
            Self::Event,
            Self::Setting,
        ]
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
            Self::Event => REGISTERED
                .iter()
                .map(|registered| registered.name)
                .collect(),
            Self::Setting => tree.settings().iter().map(SettingEntry::name).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Kind;

    /// A name with no key is answered as a leaf, a reason, a code, a word, an event, then a setting.
    ///
    /// Scenario: the kinds a name with no key may name, in the order they are tried.
    ///
    /// Expected behavior:
    /// - their keys are, in order, `leaf`, `reason`, `code`, `word`, `event` and `setting`.
    #[test]
    fn a_name_with_no_key_is_answered_in_the_order_the_kinds_are_declared() {
        let keys: Vec<&str> = Kind::ANSWERED.iter().map(|kind| kind.key()).collect();

        assert_eq!(keys, ["leaf", "reason", "code", "word", "event", "setting"]);
    }
}
