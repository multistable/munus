// SPDX-License-Identifier: Apache-2.0
//! What an act's `declared` states, read: its values, in the act's own order, then its pairs,
//! each name once and in the order of the names, with what reads one of each. A `send` alone may
//! state first, in place of its one value, the list of the seats of a selection (§4.7): an array
//! there is a list for a `send`, and a pair for every other act, as it always was.

use kernel::shape::ledger::{Id, Space, Time};
use serde_json::Value;
use wire::{Act, ActName, Natural};

use crate::machine::Failed;

/// What an act's `declared` states, read: its values, in the act's own order, then its pairs, by
/// name, with the act's space, its content, and the form the act is read in, for a stop.
pub(super) struct Said<'a> {
    /// The space the act is made in.
    pub(super) space: &'a Space,
    /// The act's word.
    pub(super) word: &'a str,
    /// The form the act is read in, in words.
    pub(super) form: &'static str,
    /// Each value it states, in its order.
    pub(super) values: Vec<&'a str>,
    /// The list it states first, in place of its one value, where it is an act that may: each
    /// seat of a selection, in its order.
    pub(super) list: Option<Vec<&'a str>>,
    /// Each pair of a name and its value, in the order of the names.
    pub(super) pairs: Vec<(&'a str, &'a Value)>,
    /// The act's content, where it has one.
    pub(super) content: Option<&'a wire::Content>,
    /// Whether it asks for a wake, which only a send does (§8.4, rule 7).
    pub(super) wake: bool,
}

impl<'a> Said<'a> {
    /// Reads `act`'s `declared`, an act of the word `known`: its values, then its pairs, each name
    /// once and in order; first, where it is a `send`, a list of texts in place of its one value.
    pub(super) fn read(
        space: &'a Space,
        (known, word): (ActName, &'a str),
        form: &'static str,
        act: &'a Act,
    ) -> Result<Self, Failed> {
        let mut said = Self {
            space,
            word,
            form,
            values: Vec::new(),
            list: None,
            pairs: Vec::new(),
            content: act.content.as_ref(),
            wake: act.wake,
        };
        let mut declared = act.declared.as_slice();
        if let ([Value::Array(items), rest @ ..], ActName::Send) = (declared, known) {
            let items: Option<Vec<&str>> = items.iter().map(Value::as_str).collect();
            said.list = Some(items.ok_or_else(|| said.unread())?);
            declared = rest;
        }
        for stated in declared {
            match stated {
                Value::String(value) if said.pairs.is_empty() => said.values.push(value),
                Value::Array(pair) => match pair.as_slice() {
                    [Value::String(name), value]
                        if said
                            .pairs
                            .last()
                            .is_none_or(|(last, _)| *last < name.as_str()) =>
                    {
                        said.pairs.push((name, value));
                    }
                    _ => return Err(said.unread()),
                },
                Value::String(_)
                | Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::Object(_) => return Err(said.unread()),
            }
        }
        Ok(said)
    }

    /// Returns the stop of a form the machine does not read, naming the one it reads.
    pub(super) fn unread(&self) -> Failed {
        Failed::NotBuilt(format!(
            "the machine reads a `{}` that states {}, each value before the pairs and the pairs in the order of their names; it reads no other form",
            self.word, self.form
        ))
    }

    /// Returns its values, where it states as many as `count` allows and no pair but those
    /// `names` lists; else the stop of a form the machine does not read.
    pub(super) fn shaped(
        &self,
        count: std::ops::RangeInclusive<usize>,
        names: &[&str],
    ) -> Result<&[&'a str], Failed> {
        let listed = (self.pairs.iter()).all(|(name, _)| names.contains(name));
        if count.contains(&self.values.len()) && listed {
            Ok(&self.values)
        } else {
            Err(self.unread())
        }
    }

    /// Returns the value of the pair `name`, where it states one.
    pub(super) fn value(&self, name: &str) -> Option<&'a Value> {
        (self.pairs.iter())
            .find(|(named, _)| *named == name)
            .map(|(_, value)| *value)
    }

    /// Returns the text of the pair `name`, where it states one; a value that is not a text is a
    /// form the machine does not read.
    pub(super) fn text(&self, name: &str) -> Result<Option<&'a str>, Failed> {
        match self.value(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(self.unread()),
        }
    }

    /// Returns the id of the fact the pair `kind` names, which it states.
    pub(super) fn fact(&self, kind: &str) -> Result<Id, Failed> {
        self.text(kind)?
            .map(|id| Id(id.to_owned()))
            .ok_or_else(|| self.unread())
    }

    /// Returns the whole number of the pair `name`, in a string, where it states one.
    pub(super) fn whole(&self, name: &str) -> Result<Option<u64>, Failed> {
        match self.value(name) {
            None => Ok(None),
            Some(value) => serde_json::from_value::<Natural>(value.clone())
                .map(|natural| Some(natural.get()))
                .map_err(|_| self.unread()),
        }
    }

    /// Returns the time of the pair `name`, the ledger's in seconds, where it states one.
    pub(super) fn time(&self, name: &str) -> Result<Option<Time>, Failed> {
        Ok(self.whole(name)?.map(Time))
    }
}
