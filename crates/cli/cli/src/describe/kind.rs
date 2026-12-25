// SPDX-License-Identifier: Apache-2.0
//! What a key of `describe` names, and every name of each kind.

use std::borrow::Cow;

use wire::{Code, Description, Reason};

use super::events::REGISTERED;
use super::output;
use crate::words::WORDS;
use crate::{Error, Tree};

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
    /// A name an output holds.
    Output,
    /// A skill the program carries.
    Skill,
    /// The program's own version, which takes no name.
    Version,
}

impl Kind {
    /// What a name may name, in the order a name with no key is answered: a leaf, a reason, a
    /// code, a word, an event, a setting, a name an output holds, then a skill, after every other
    /// kind, so that a skill's name never shadows another's. An answer offers each other kind of
    /// the same name as a next action.
    pub(super) const ANSWERED: [Self; 8] = [
        Self::Leaf,
        Self::Reason,
        Self::Code,
        Self::Word,
        Self::Event,
        Self::Setting,
        Self::Output,
        Self::Skill,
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
            Self::Output => Description::OUTPUT,
            Self::Skill => Description::SKILL,
            Self::Version => Description::VERSION,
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
            Self::Output,
            Self::Skill,
            Self::Version,
        ]
        .into_iter()
        .find(|kind| kind.key() == key)
    }

    /// Returns every name of the kind on `tree`, in order: none for the version, which takes none.
    ///
    /// # Errors
    ///
    /// [`Error`] when the output's schema cannot be read, a fault of the program.
    pub(super) fn names(self, tree: &Tree) -> Result<Vec<Cow<'_, str>>, Error> {
        let borrowed = |names: Vec<&'static str>| names.into_iter().map(Cow::Borrowed).collect();
        Ok(match self {
            Self::Leaf | Self::Tree => (tree.commands().iter())
                .map(|command| Cow::Borrowed(command.leaf().path.as_str()))
                .collect(),
            Self::Word => borrowed(WORDS.iter().map(|(word, _)| *word).collect()),
            Self::Reason => borrowed(Reason::ALL.iter().map(|reason| reason.name()).collect()),
            Self::Code => borrowed(Code::ALL.iter().map(|code| code.name()).collect()),
            Self::Event => borrowed(
                REGISTERED
                    .iter()
                    .map(|registered| registered.name)
                    .collect(),
            ),
            Self::Setting => (tree.settings().iter())
                .map(|setting| Cow::Borrowed(setting.name()))
                .collect(),
            Self::Output => output::names(tree)?.into_iter().map(Cow::Owned).collect(),
            Self::Skill => (tree.skills().iter())
                .map(|skill| Cow::Borrowed(skill.name()))
                .collect(),
            Self::Version => Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Kind;

    /// A name with no key is answered as a leaf, a reason, a code, a word, an event, a setting, a
    /// name an output holds, then a skill.
    ///
    /// Scenario: the kinds a name with no key may name, in the order they are tried.
    ///
    /// Expected behavior:
    /// - their keys are, in order, `leaf`, `reason`, `code`, `word`, `event`, `setting`, `output`
    ///   and `skill`.
    #[test]
    fn a_name_with_no_key_is_answered_in_the_order_the_kinds_are_declared() {
        let keys: Vec<&str> = Kind::ANSWERED.iter().map(|kind| kind.key()).collect();

        assert_eq!(
            keys,
            [
                "leaf", "reason", "code", "word", "event", "setting", "output", "skill"
            ]
        );
    }
}
