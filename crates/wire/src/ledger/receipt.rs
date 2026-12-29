// SPDX-License-Identifier: Apache-2.0
//! A receipt: what a write returns, and answers a retry under its id with.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    Act, ActOutcome, Digest, Ending, Error, Fact, Natural, Open, PlanSeen, Text, WakeDecision,
    expect,
};

/// What a write returns: its outcome, what it opened or holds, a wake's decision, whether it came too late and, for an `apply`, how its plan ended where its pass failed; and what a retry under its id is answered with (§13, Observations).
///
/// Its outcome is that of a send to one seat, for the task or the set of
/// copies it opened, or of the gated act it made; none for what a selection
/// opened, a plan, an ask, a joined message or a copy under a line (§13, the
/// read `{receipt}`). A plan's receipt names the gated act it made in
/// `opened`, and what the plan is in `plan` (§5). Its signature awaits the model (§10), and is not yet a
/// field. An `answer`, or a `report` that completes, of a task that had
/// already ended is recorded as late and counts for nothing (§4.5): its
/// receipt says how the task ended, as `late`. An `apply` whose plan's pass
/// failed is admitted, opens nothing and ends the plan (§5): its receipt says
/// how, as `ended`.
///
/// # Examples
///
/// ```
/// use munus_wire::{Act, ActName, ActOutcome, Fact, FactKind, MadeAs, Open, Receipt, Text};
///
/// let act = Act::new(Text::new("a1")?, ActName::Send, MadeAs::Seat(Text::new("agent/bo")?));
/// let mut receipt = Receipt::new(&act)?;
/// receipt.outcome = Some(Open::Known(ActOutcome::Admitted));
/// receipt.opened.push(Fact::new(FactKind::Task, Text::new("t1")?));
/// let line = serde_json::to_string(&receipt)?;
/// assert_eq!(serde_json::from_str::<Receipt>(&line)?, receipt);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Receipt {
    /// The act's id (§9, clause 3).
    pub id: Text,
    /// The act's digest, a fingerprint by which the server tells a retry from another act of the same author under the same id: `sha256:` and 64 hexadecimal digits, made from what the act says, but not from its id, whether it asks for a wake, or the hold it is made `under`.
    /// The same act sent again under its id has the same digest: it records nothing new, and is answered with what the first opened, where the server can read that again. An act with other content has another digest: under that id it is refused, as `id_conflict` where the first opened a task (§9, clause 3).
    pub digest: Digest<Act>,
    /// The outcome recorded with what it opened, `admitted` or `gated`, where it has one (§13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Open<ActOutcome>")]
    pub outcome: Option<Open<ActOutcome>>,
    /// What it opened or holds, by its kind and its id: one fact at most, the message where it
    /// opened a copy at each of several addresses, with no set, which a wait on that message lists
    /// (§4.7, §13).
    pub opened: Vec<Fact>,
    /// The decision on a wake, for a send that decided one (§13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Wake")]
    pub wake: Option<Wake>,
    /// For a take of a seat, the incarnation of its registration that the take began or joined, which its runtime says in each act it makes `under` that hold (§3.3).
    /// Absent from a retry's answer once a newer start, or the hold's end, has come since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub incarnation: Option<Natural>,
    /// How its task had already ended, for an act that came too late: recorded, and counting for nothing (§4.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Open<Ending>")]
    pub late: Option<Open<Ending>>,
    /// For a `send` made as a plan, what the plan is: its digest, which its author's `apply` names, how many tasks it would open, its selection's digest, the epoch it was made against and when it expires (§5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "PlanSeen")]
    pub plan: Option<Box<PlanSeen>>,
    /// For an `apply` whose plan's pass failed, so that nothing the plan held was sent: the gated act the plan waited as, how it ended and the failed check's values (§5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Ended")]
    pub ended: Option<Box<Ended>>,
    /// The addresses that no live hold covers when the send is answered and at which a task the send opened is still open, in the order the send names them; left out where there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unheld: Vec<Text>,
}

/// How a receipt's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Receipt")]
struct ReceiptFields {
    /// The act's id.
    id: Text,
    /// The act's digest.
    digest: Digest<Act>,
    /// The outcome, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    outcome: Option<Open<ActOutcome>>,
    /// What it opened or holds, from a list.
    #[serde(deserialize_with = "expect::list")]
    opened: Vec<Fact>,
    /// The decision on a wake, where one was decided.
    #[serde(default, deserialize_with = "expect::present")]
    wake: Option<Wake>,
    /// The incarnation, where its act took a seat.
    #[serde(default, deserialize_with = "expect::present")]
    incarnation: Option<Natural>,
    /// How its task had already ended, where it came too late.
    #[serde(default, deserialize_with = "expect::present")]
    late: Option<Open<Ending>>,
    /// What the plan is, where its act made one.
    #[serde(default, deserialize_with = "expect::present")]
    plan: Option<Box<PlanSeen>>,
    /// How the plan ended, where its apply's pass failed.
    #[serde(default, deserialize_with = "expect::present")]
    ended: Option<Box<Ended>>,
    /// The addresses nobody holds, from a list; none where it is not given.
    #[serde(default, deserialize_with = "expect::list")]
    unheld: Vec<Text>,
}

expect::own_object!(Receipt, fields ReceiptFields, "a receipt, which is a JSON object");

impl Receipt {
    /// Returns the receipt of `act`: its id and its digest, with no outcome, nothing opened, no wake, no incarnation, not late, no plan, no plan ended, and no address said to be unheld.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] when the act's `declared` or content holds a whole number of 64 bits past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Act, ActName, MadeAs, Receipt, Text};
    ///
    /// let act = Act::new(Text::new("a1")?, ActName::Release, MadeAs::Seat(Text::new("agent/bo")?));
    /// assert_eq!(Receipt::new(&act)?.digest, act.digest()?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(act: &Act) -> Result<Self, Error> {
        Ok(Self {
            id: act.id.clone(),
            digest: act.digest()?,
            outcome: None,
            opened: Vec::new(),
            wake: None,
            incarnation: None,
            late: None,
            plan: None,
            ended: None,
            unheld: Vec::new(),
        })
    }
}

/// How the plan an `apply` named ended at its pass, where a check failed there (§5): the gated act
/// the plan waited as, the word a read of that act shows as its `ending`, and the failed check's
/// values, as the refusal of that check's reason carries them, without the time a rate or burst
/// line next admits: at a pass that time would be when the ended plan's own count leaves the line,
/// which no act can use, and a plan made again is told its own at its making.
///
/// # Examples
///
/// ```
/// use munus_wire::{Ended, Text};
///
/// let ended = Ended::new(Text::new("gated-act-1")?, Text::new("selection_cap")?);
/// let line = serde_json::to_string(&ended)?;
/// assert_eq!(line, r#"{"gated":"gated-act-1","ending":"selection_cap","details":{}}"#);
/// assert_eq!(serde_json::from_str::<Ended>(&line)?, ended);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Ended {
    /// The gated act the plan waited as, by its id, which a read of a gated act takes (§5).
    pub gated: Text,
    /// How it ended: the code of the check that failed at its pass, as a read of the gated act shows it in `ending` (§1.1).
    pub ending: Text,
    /// The failed check's values, by name, as the refusal of that check's reason carries them in its `details`; `{}` where it carries none (§8.1).
    pub details: Map<String, Value>,
}

/// How the fields of a plan's end are read.
#[derive(Deserialize)]
#[serde(remote = "Ended")]
struct EndedFields {
    /// The gated act.
    gated: Text,
    /// How it ended.
    ending: Text,
    /// The failed check's values, from an object.
    #[serde(deserialize_with = "expect::object")]
    details: Map<String, Value>,
}

expect::own_object!(Ended, fields EndedFields, "how a plan ended, which is a JSON object");

impl Ended {
    /// Returns how the plan that waited as the gated act `gated` ended, by `ending`, with no
    /// values; a check's values go in `details`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Ended, Text};
    ///
    /// let ended = Ended::new(Text::new("gated-act-1")?, Text::new("selection_cap")?);
    /// assert!(ended.details.is_empty());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn new(gated: Text, ending: Text) -> Self {
        Self {
            gated,
            ending,
            details: Map::new(),
        }
    }
}

/// The decision on a wake, with its reason (§13, the read `{receipt}` `wake`).
///
/// # Examples
///
/// ```
/// use munus_wire::{Wake, WakeDecision};
///
/// let wake = Wake::new(WakeDecision::Granted);
/// assert_eq!(serde_json::to_string(&wake)?, r#"{"decision":"granted"}"#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Wake {
    /// The decision.
    pub decision: Open<WakeDecision>,
    /// Its reason, where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub why: Option<Text>,
}

/// How a wake's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Wake")]
struct WakeFields {
    /// The decision.
    decision: Open<WakeDecision>,
    /// Its reason, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    why: Option<Text>,
}

expect::own_object!(Wake, fields WakeFields, "a wake, which is a JSON object");

impl Wake {
    /// Returns the wake decided as `decision`, with no reason.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Wake::new(munus_wire::WakeDecision::Deferred).why.is_none());
    /// ```
    #[must_use]
    pub const fn new(decision: WakeDecision) -> Self {
        Self {
            decision: Open::Known(decision),
            why: None,
        }
    }
}
