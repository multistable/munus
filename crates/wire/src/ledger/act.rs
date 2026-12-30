// SPDX-License-Identifier: Apache-2.0
//! An act, as a client sends it, and the act's digest.

use schemars::{JsonSchema, Schema};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ledger::digest::{self, Digest, check_numbers};
use crate::ledger::party::FORMS;
use crate::{ActName, Capacity, Content, Error, MadeAs, Natural, Open, Text, expect};

mod limit;
mod under;

pub use limit::{
    LARGEST, LINE_DEFAULTS, LINES, LineForm, LineValue, UNENFORCED, UNENFORCED_LINES, line_form,
};
pub use under::Under;

/// An act, as its author's client sends it (§7, §8.1).
///
/// Its fields are the id its client made before it sent it, the word of
/// the act, what it is made as, `as`, the capacity it names, the generation it
/// read of the fact it moves, what it states, in order and then by name, and
/// its content. Every value of `declared` is free, as is `content`: each
/// whole number of 64 bits in them lies within ±9007199254740991, one past 64
/// bits is read as the nearest double, and a number of 64 bits, a typed
/// field's value among them, travels as a string. An act that
/// does not say what it is made as is refused when it is read, and never read
/// as the owner's.
///
/// # Examples
///
/// ```
/// use munus_wire::{Act, ActName, Content, MadeAs, Text};
/// use serde_json::json;
///
/// let mut act = Act::new(Text::new("a1")?, ActName::Send, MadeAs::Seat(Text::new("agent/bo")?));
/// act.declared = vec![json!("agent/cy"), json!(["deadline", "1209600"])];
/// act.content = Some(Content::new(json!("A quote, please.")));
/// let line = serde_json::to_string(&act)?;
/// assert_eq!(line, r#"{"id":"a1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/cy",["deadline","1209600"]],"content":"A quote, please."}"#);
/// assert_eq!(serde_json::from_str::<Act>(&line)?, act);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(try_from = "ActLine")]
#[non_exhaustive]
pub struct Act {
    /// The id its author's client made before it sent the act, scoped to its author (§9, clause 3).
    pub id: Text,
    /// The act: one word of §7's closed set.
    pub act: Open<ActName>,
    /// What it is made as: an agent's seat, or no seat, for the scope's owner (§2, §1.1).
    #[serde(rename = "as")]
    pub made_as: MadeAs,
    /// The capacity it names, where it names one (§2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: Option<Capacity>,
    /// The generation it read of the fact it moves, where it moves one (§7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation: Option<Natural>,
    /// What it states: each value it stated, in the act's own order, then each pair of a name and its value, in the order of the names, each name once (§1.1).
    /// A fact it names is the pair of its kind and its id, as `["task","task-1"]`; a time is an instant of the ledger's time in seconds, as an entry's `time` is, a whole number written as a string, as `["deadline","7200"]`.
    /// The plane reads a `rule` as the role it declares, then `eligible`, which is `any` or the list of the principals it admits, `lease`, which is `none`, `match`, which is `exact` or `prefix`, and `scope`, which is `key`, each where it states one, or as the pair `limit` alone, a list of pairs of a line of §6.7 that an owner sets, `hops`, `repeats`, `rate`, `burst`, `limit for a pair`, `unattended`, `gated`, `share`, `selections`, `wakes`, `fold` or `wakes share`, and its value, a text in the line's form, a count, a count in a window, a length or a share, as `["limit",[["limit for a pair","200/24h"]]]`; a `take` as the seat it takes, then `incarnation`, the live one a replica presents, where it states one, or the pair `task` alone; a `send` as the seat it is to, then `about`, the pair of `task` or `message` and its id, as `["about",["task","task-1"]]`, `context`, its author's own name for the conversation it starts, a text of 1 to 256 characters, never beside `about`, `deadline`, never beside `joins`, `expires`, a time, when a plan expires unapplied, beside `plan` alone, `joins`, which is `true`, for a send that may only join its task, beside a task alone, `parent`, the pair of `task` and its id, the one of the tasks its turn fetched that the send is for, as `["parent",["task","task-7"]]`, never beside `joins`, `plan`, which is `true`, for a plan, which is recorded and changes nothing until its author's `apply` of its digest, `reply_by`, a time, beside a task alone, and `turn`, which names a turn or is `none`, each where it states one, with its content; an `apply` as the pair `plan` alone, the digest of a plan of its author's own, as `["plan","sha256:…"]`, with no content, since what it sends is what its plan holds; an `answer`, a `cancel` and an `assign` as the pair `task` alone; an `attend` as the turn it ends alone; a `release` as the pair `hold` or the pair `task` alone; a `report` as `completion`, where it is one, then the pair `task`; and a `refuse` as the pair `reason`, where it gives one, then `task`.
    /// A `send` to a selection states first, in place of its seat, the list of the seats it is to, each a text in its order, as `[["agent/ana","agent/bo"],["turn","none"]]`: an array there is a list for a `send` alone, and a pair for every other act.
    /// It answers any other act, and any other form, as not built.
    pub declared: Vec<Value>,
    /// Its content, which the plane never interprets, where it has one (§1.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Content>,
    /// Whether a `send` asks for a wake at its address (§8.4, rule 7): false where it is absent.
    /// It is no field the entry declares, and the act's digest leaves it out, as the reference
    /// model's digest of a send does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wake: bool,
    /// The hold its author's runtime makes it under, by which an act of a runtime that a newer start replaced is refused (§3.3, rule 3), where it says which.
    /// As `wake`, it is no field the entry declares, and the act's digest leaves it out, so that a retry under its id is answered whatever hold it names.
    /// The plane reads it of a `send`, a `take` of a task, an `answer`, a `report`, a `refuse`, a `release`, an `attend`, a `cancel`, an `apply` and an `assign` of a task, each made as a seat, and answers any other act that says it as not built.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub under: Option<Under>,
}

/// An act, as it travels: read here, then checked.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "Act", transform = made_as_required)]
struct ActLine {
    /// The id its author's client made before it sent the act, scoped to its author (§9, clause 3); never one beginning `charter:`, the server's own.
    id: Text,
    /// The act: one word of §7's closed set.
    act: Open<ActName>,
    /// What it is made as: an agent's seat, or no seat, for the scope's owner (§2, §1.1).
    #[serde(
        rename = "as",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "MadeAs")]
    made_as: Option<MadeAs>,
    /// The capacity it names, where it names one (§2).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Capacity")]
    capacity: Option<Capacity>,
    /// The generation it read of the fact it moves, where it moves one (§7).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Natural")]
    generation: Option<Natural>,
    /// What it states: each value it stated, in the act's own order, then each pair of a name and its value, in the order of the names, each name once (§1.1).
    /// A fact it names is the pair of its kind and its id, as `["task","task-1"]`; a time is an instant of the ledger's time in seconds, as an entry's `time` is, a whole number written as a string, as `["deadline","7200"]`.
    /// The plane reads a `rule` as the role it declares, then `eligible`, which is `any` or the list of the principals it admits, `lease`, which is `none`, `match`, which is `exact` or `prefix`, and `scope`, which is `key`, each where it states one, or as the pair `limit` alone, a list of pairs of a line of §6.7 that an owner sets, `hops`, `repeats`, `rate`, `burst`, `limit for a pair`, `unattended`, `gated`, `share`, `selections`, `wakes`, `fold` or `wakes share`, and its value, a text in the line's form, a count, a count in a window, a length or a share, as `["limit",[["limit for a pair","200/24h"]]]`; a `take` as the seat it takes, then `incarnation`, the live one a replica presents, where it states one, or the pair `task` alone; a `send` as the seat it is to, then `about`, the pair of `task` or `message` and its id, as `["about",["task","task-1"]]`, `context`, its author's own name for the conversation it starts, a text of 1 to 256 characters, never beside `about`, `deadline`, never beside `joins`, `expires`, a time, when a plan expires unapplied, beside `plan` alone, `joins`, which is `true`, for a send that may only join its task, beside a task alone, `parent`, the pair of `task` and its id, the one of the tasks its turn fetched that the send is for, as `["parent",["task","task-7"]]`, never beside `joins`, `plan`, which is `true`, for a plan, which is recorded and changes nothing until its author's `apply` of its digest, `reply_by`, a time, beside a task alone, and `turn`, which names a turn or is `none`, each where it states one, with its content; an `apply` as the pair `plan` alone, the digest of a plan of its author's own, as `["plan","sha256:…"]`, with no content, since what it sends is what its plan holds; an `answer`, a `cancel` and an `assign` as the pair `task` alone; an `attend` as the turn it ends alone; a `release` as the pair `hold` or the pair `task` alone; a `report` as `completion`, where it is one, then the pair `task`; and a `refuse` as the pair `reason`, where it gives one, then `task`.
    /// A `send` to a selection states first, in place of its seat, the list of the seats it is to, each a text in its order, as `[["agent/ana","agent/bo"],["turn","none"]]`: an array there is a list for a `send` alone, and a pair for every other act.
    /// It answers any other act, and any other form, as not built.
    #[serde(deserialize_with = "expect::list")]
    declared: Vec<Value>,
    /// Its content, which the plane never interprets, where it has one (§1.2).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Content")]
    content: Option<Content>,
    /// Whether a `send` asks for a wake at its address (§8.4, rule 7): false where it is absent.
    /// It is no field the entry declares, and the act's digest leaves it out, as the reference
    /// model's digest of a send does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    wake: bool,
    /// The hold its author's runtime makes it under, by which an act of a runtime that a newer start replaced is refused (§3.3, rule 3), where it says which.
    /// As `wake`, it is no field the entry declares, and the act's digest leaves it out, so that a retry under its id is answered whatever hold it names.
    /// The plane reads it of a `send`, a `take` of a task, an `answer`, a `report`, a `refuse`, a `release`, an `attend`, a `cancel`, an `apply` and an `assign` of a task, each made as a seat, and answers any other act that says it as not built.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Under")]
    under: Option<Under>,
}

expect::own_object!(Act, checked ActLine, "an act, which is a JSON object");

/// Lists `as` among the fields an act requires, after `act`: the reader takes the field as optional only to refuse its absence in its own words, which name the two forms.
fn made_as_required(schema: &mut Schema) {
    if let Some(Value::Array(required)) = schema.get_mut("required") {
        let at = required
            .iter()
            .position(|name| name == "act")
            .map_or(0, |act| act + 1);
        required.insert(at, Value::from("as"));
    }
}

impl TryFrom<ActLine> for Act {
    type Error = String;

    fn try_from(line: ActLine) -> Result<Self, String> {
        let made_as = line
            .made_as
            .ok_or_else(|| format!("missing field `as`: an act is made as {FORMS}"))?;
        line.declared.iter().try_for_each(check_numbers)?;
        if line.id.as_str().starts_with(crate::CHARTER) {
            return Err(format!(
                "an id beginning `{}` is the server's own, which its charter's `rule`s are made under: an act names another",
                crate::CHARTER
            ));
        }
        Ok(Self {
            id: line.id,
            act: line.act,
            made_as,
            capacity: line.capacity,
            generation: line.generation,
            declared: line.declared,
            content: line.content,
            wake: line.wake,
            under: line.under,
        })
    }
}

/// What an act's digest is taken of: the act under the one key `act`.
#[derive(Serialize)]
struct Wrapped<'a> {
    /// The act, without its id.
    act: Parts<'a>,
}

/// Every field of an act but its id, with its content by its digest.
#[derive(Serialize)]
struct Parts<'a> {
    /// The word of the act.
    act: &'a Open<ActName>,
    /// What it is made as.
    #[serde(rename = "as")]
    made_as: &'a MadeAs,
    /// The capacity it names.
    #[serde(skip_serializing_if = "Option::is_none")]
    capacity: Option<&'a Capacity>,
    /// The generation it read.
    #[serde(skip_serializing_if = "Option::is_none")]
    generation: Option<&'a Natural>,
    /// What it states.
    declared: &'a [Value],
    /// The digest of its content.
    #[serde(skip_serializing_if = "Option::is_none")]
    content_digest: Option<Digest<Content>>,
}

impl Act {
    /// The most characters of the name a `send` gives the conversation it starts, its `context`.
    pub const CONTEXT: usize = 256;

    /// Returns the act `act`, with the id `id`, made as `made_as`, that names no capacity, read no generation, states nothing, has no content, asks for no wake and says no hold it is made under.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Act, ActName, MadeAs, Text};
    ///
    /// let act = Act::new(Text::new("a1")?, ActName::Rule, MadeAs::Owner);
    /// assert!(act.declared.is_empty() && act.content.is_none());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn new(id: Text, act: ActName, made_as: MadeAs) -> Self {
        Self {
            id,
            act: Open::Known(act),
            made_as,
            capacity: None,
            generation: None,
            declared: Vec::new(),
            content: None,
            wake: false,
            under: None,
        }
    }

    /// Returns the act's hashed form: `{"act":` and every field of the act but its id, its content replaced by `content_digest`, the content's digest, in the form of RFC 8785, then `}`.
    ///
    /// The digest covers what admission compares for a second act under one
    /// id: "If `p`, as `a`, has an entry under this id with the same digest,
    /// return its recorded outcome […] If the digest differs, refuse"
    /// (§8.1, step 2). The reference model compares every input that the
    /// act's author stated but the id, the principal being part of the key:
    /// `_with_id` of `models/reference/kernel/surface.py` for every act, and
    /// `act_digest` of `judge_send` in `models/reference/kernel/tasks.py` for
    /// a send, which leaves out whether it asks for a wake, as this does, and with it the hold the act is made `under`. What the act is made as enters as `as` is written, so that an
    /// act made as a seat and the same act made as the owner differ. The
    /// content enters by its digest, so that the act's digest still holds once
    /// `redact` has removed the content.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] when `declared` or the content holds a whole number of 64 bits past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Act, ActName, MadeAs, Text};
    ///
    /// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Seat(Text::new("agent/bo")?));
    /// assert_eq!(act.hashed()?, r#"{"act":{"act":"attend","as":{"seat":"agent/bo"},"declared":[]}}"#);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn hashed(&self) -> Result<String, Error> {
        let content_digest = self.content.as_ref().map(Content::digest).transpose()?;
        digest::hashed(&Wrapped {
            act: Parts {
                act: &self.act,
                made_as: &self.made_as,
                capacity: self.capacity.as_ref(),
                generation: self.generation.as_ref(),
                declared: &self.declared,
                content_digest,
            },
        })
    }

    /// Returns the act's digest, to which its id is bound (§9, clause 3).
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] when `declared` or the content holds a whole number of 64 bits past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Act, ActName, MadeAs, Text};
    ///
    /// let seat = MadeAs::Seat(Text::new("agent/bo")?);
    /// let first = Act::new(Text::new("a1")?, ActName::Attend, seat.clone());
    /// let retry = Act::new(Text::new("a2")?, ActName::Attend, seat);
    /// assert_eq!(first.digest()?, retry.digest()?);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn digest(&self) -> Result<Digest<Self>, Error> {
        self.hashed().map(|hashed| Digest::of(&hashed))
    }
}
