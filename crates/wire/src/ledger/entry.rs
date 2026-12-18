// SPDX-License-Identifier: Apache-2.0
//! An entry of the ledger, and a fact as an entry or a receipt names it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ledger::digest::check_numbers;
use crate::{
    Act, ActName, ActOutcome, Author, Content, Digest, FactKind, Natural, Open, Text, expect,
};

/// A fact, by its kind and its id, as an entry's `effects` and a receipt name it (§1.1).
///
/// # Examples
///
/// ```
/// use munus_wire::{Fact, FactKind, Open, Text};
///
/// let fact = Fact::new(FactKind::Task, Text::new("t1")?);
/// assert_eq!(serde_json::to_string(&fact)?, r#"{"kind":"task","fact":"t1"}"#);
/// assert_eq!(fact.kind, Open::Known(FactKind::Task));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Fact {
    /// The fact's kind.
    pub kind: Open<FactKind>,
    /// The fact's id.
    pub fact: Text,
}

/// How a fact's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Fact")]
struct FactFields {
    /// The fact's kind.
    kind: Open<FactKind>,
    /// The fact's id.
    fact: Text,
}

expect::own_object!(Fact, fields FactFields, "a fact, which is a JSON object");

impl Fact {
    /// Returns the fact of kind `kind` with the id `fact`.
    ///
    /// # Examples
    ///
    /// ```
    /// let fact = munus_wire::Fact::new(munus_wire::FactKind::Set, munus_wire::Text::new("s1")?);
    /// assert_eq!(fact.fact.as_str(), "s1");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(kind: FactKind, fact: Text) -> Self {
        Self {
            kind: Open::Known(kind),
            fact,
        }
    }
}

/// One entry of the ledger: one admitted act, one gated act, one reaction of the plane, or a gated act's taking effect at its pass (§1.1).
///
/// Its fields are §1.1's, in its order: the space's generation, the entry's
/// revision and the ledger's time, each a [`Natural`], the time in seconds;
/// its author; the act; what the author stated; the id and the act's
/// digest, with the content's digest where the act had content; the outcome,
/// with the time at which a reaction was due; and every fact it made or
/// changed. An entry never changes. Every value of `declared` is free: each
/// whole number of 64 bits in it lies within ±9007199254740991.
///
/// # Examples
///
/// ```
/// use munus_wire::{Entry, Open, ActOutcome};
///
/// let line = r#"{"generation":"1","revision":"12","time":"30","author":"plane","act":"end","declared":["expired"],"id":"r4","digest":"sha256:5b1d5c2bb3eb2f4b47cfa8bd1e1bcd2e4a0a1c4bc84a5ed1d5f2bc8ff06bb0f3","outcome":"applied","due":"30","effects":[{"kind":"task","fact":"t1"}]}"#;
/// let entry: Entry = serde_json::from_str(line)?;
/// assert_eq!(entry.outcome, Open::Known(ActOutcome::Applied));
/// assert_eq!(entry.revision.get(), 12);
/// assert_eq!(serde_json::to_string(&entry)?, line);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(try_from = "EntryLine")]
#[non_exhaustive]
pub struct Entry {
    /// The space's own generation (§1.1).
    pub generation: Natural,
    /// The entry's place in the order, within one generation of the space (§1.1).
    pub revision: Natural,
    /// The ledger's time, in seconds (§1.1).
    pub time: Natural,
    /// A principal, the seat it acted as and the capacity it named; the scope's owner, acting with no seat; or the plane (§1.1).
    pub author: Author,
    /// The act, as one word of §7's closed set, or of §8.2's closed sum for a reaction (§1.1).
    pub act: Open<ActName>,
    /// What its author stated, in order, then by name (§1.1).
    pub declared: Vec<Value>,
    /// The id that its author's client made before it sent the act (§1.1, §9, clause 3).
    pub id: Text,
    /// The digest of the act (§1.1, §9, clause 3).
    pub digest: Digest<Act>,
    /// The digest of the act's content, where it had content (§6.7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_digest: Option<Digest<Content>>,
    /// Admitted or gated; for a reaction of the plane, applied (§1.1).
    pub outcome: Open<ActOutcome>,
    /// For a reaction of the plane, when it fell due, in seconds (§1.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<Natural>,
    /// Every fact the entry made or changed, each as its kind and its id (§1.1).
    pub effects: Vec<Fact>,
}

/// An entry, as it travels: read here, then checked.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "Entry")]
struct EntryLine {
    /// The space's own generation (§1.1).
    generation: Natural,
    /// The entry's place in the order, within one generation of the space (§1.1).
    revision: Natural,
    /// The ledger's time, in seconds (§1.1).
    time: Natural,
    /// A principal, the seat it acted as and the capacity it named; the scope's owner, acting with no seat; or the plane (§1.1).
    author: Author,
    /// The act, as one word of §7's closed set, or of §8.2's closed sum for a reaction (§1.1).
    act: Open<ActName>,
    /// What its author stated, in order, then by name (§1.1).
    #[serde(deserialize_with = "expect::list")]
    declared: Vec<Value>,
    /// The id that its author's client made before it sent the act (§1.1, §9, clause 3).
    id: Text,
    /// The digest of the act (§1.1, §9, clause 3).
    digest: Digest<Act>,
    /// The digest of the act's content, where it had content (§6.7).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Digest<Content>")]
    content_digest: Option<Digest<Content>>,
    /// Admitted or gated; for a reaction of the plane, applied (§1.1).
    outcome: Open<ActOutcome>,
    /// For a reaction of the plane, when it fell due, in seconds (§1.1).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Natural")]
    due: Option<Natural>,
    /// Every fact the entry made or changed, each as its kind and its id (§1.1).
    #[serde(deserialize_with = "expect::list")]
    effects: Vec<Fact>,
}

expect::own_object!(Entry, checked EntryLine, "an entry, which is a JSON object");

impl Entry {
    /// Returns the entry that records `act`, by `author`, at the space's `generation`, the `revision` and the `time`, with `outcome`: its word, what it stated, its id, its digest and its content's digest are the act's; it names no fact yet, and no time at which it was due.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`](crate::Error::NotHashable) when the act's `declared` or content holds a whole number of 64 bits past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Act, ActName, ActOutcome, Author, Entry, MadeAs, Natural, Text};
    ///
    /// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Seat(Text::new("agent/bo")?));
    /// let author = Author::Party { principal: Text::new("bo")?, seat: Text::new("agent/bo")?, capacity: None };
    /// let entry = Entry::new(&act, author, Natural::from(1), Natural::from(4), Natural::from(30), ActOutcome::Admitted)?;
    /// assert_eq!(entry.digest, act.digest()?);
    /// assert!(entry.effects.is_empty() && entry.due.is_none());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(
        act: &Act,
        author: Author,
        generation: Natural,
        revision: Natural,
        time: Natural,
        outcome: ActOutcome,
    ) -> Result<Self, crate::Error> {
        Ok(Self {
            generation,
            revision,
            time,
            author,
            act: act.act.clone(),
            declared: act.declared.clone(),
            id: act.id.clone(),
            digest: act.digest()?,
            content_digest: act.content.as_ref().map(Content::digest).transpose()?,
            outcome: Open::Known(outcome),
            due: None,
            effects: Vec::new(),
        })
    }
}

impl TryFrom<EntryLine> for Entry {
    type Error = String;

    fn try_from(line: EntryLine) -> Result<Self, String> {
        line.declared.iter().try_for_each(check_numbers)?;
        Ok(Self {
            generation: line.generation,
            revision: line.revision,
            time: line.time,
            author: line.author,
            act: line.act,
            declared: line.declared,
            id: line.id,
            digest: line.digest,
            content_digest: line.content_digest,
            outcome: line.outcome,
            due: line.due,
            effects: line.effects,
        })
    }
}
