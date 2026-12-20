// SPDX-License-Identifier: Apache-2.0
//! A plan's form, the one value its digest is made of; what a plan's answer and a read of it say
//! of it; and what its author sees of a gated act.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::ledger::digest;
use crate::{Content, Digest, Error, MadeAs, Natural, Open, Selection, Text, expect};

/// What a plan's digest covers, its form (§5): the seat it is made as, its seats in the order
/// stated, the digest of its content, the epoch of the rules it is made against, and each other
/// pair it states, by its name and its value, in the order of their names; so that the same send
/// stating any of them otherwise is another plan.
///
/// Its digest is SHA-256 of its hashed form, the form under the one key `plan`, so that a plan
/// differs from another in anything its form holds, and no act's, content's or selection's digest
/// is a plan's. Its act's id, its turn, its parent and its expiry are not in it, so a plan made
/// again after it stopped waiting has the same digest. The kernel compares it and never makes it.
///
/// # Examples
///
/// ```
/// use munus_wire::{Digest, MadeAs, Natural, Plan, Text};
///
/// let text = |word: &str| Text::new(word);
/// let content = Digest::new("sha256:0000000000000000000000000000000000000000000000000000000000000000")?;
/// let plan = Plan::new(MadeAs::Seat(text("person/ana")?), vec![text("agent/bo")?, text("agent/cy")?], content, Natural::from(1))
///     .stated(vec![(text("context")?, text("carrier-x")?)]);
/// assert_eq!(
///     plan.hashed()?,
///     r#"{"plan":{"as":{"seat":"person/ana"},"content":"sha256:0000000000000000000000000000000000000000000000000000000000000000","epoch":"1","stated":[["context","carrier-x"]],"to":["agent/bo","agent/cy"]}}"#
/// );
/// let line = serde_json::to_string(&plan)?;
/// assert_eq!(serde_json::from_str::<Plan>(&line)?, plan);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Plan {
    /// The seat it is made as.
    #[serde(rename = "as")]
    pub made_as: MadeAs,
    /// Its seats, in the order stated: one seat's plan is a plan of a selection of that seat (§5).
    pub to: Vec<Text>,
    /// The digest of its content, which the plane compares and never reads.
    pub content: Digest<Content>,
    /// The epoch of the rules it is made against (§5, §6.1).
    pub epoch: Natural,
    /// Each other pair it states, each a name and a text, in the order of their names: `about`, the fact it is about, by its id; `context`, the name its author gives the conversation; `deadline`, an instant of the ledger's time in seconds. None where it states none of them, and never a pair at its default.
    pub stated: Vec<(Text, Text)>,
}

/// How a plan's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Plan")]
struct PlanFields {
    /// The seat it is made as.
    #[serde(rename = "as")]
    made_as: MadeAs,
    /// Its seats.
    to: Vec<Text>,
    /// Its content's digest.
    content: Digest<Content>,
    /// Its epoch.
    epoch: Natural,
    /// The other pairs it states.
    stated: Vec<(Text, Text)>,
}

expect::own_object!(Plan, fields PlanFields, "a plan's form, which is a JSON object");

/// A plan's hashed form, before it is written: its form under its one key.
#[derive(Serialize)]
struct Wrapped<'a> {
    /// The form.
    plan: &'a Plan,
}

impl Plan {
    /// Returns the form of a plan made as `made_as` to `to`, in their order, of the content of
    /// digest `content`, against the epoch `epoch`, stating nothing else.
    #[must_use]
    pub const fn new(
        made_as: MadeAs,
        to: Vec<Text>,
        content: Digest<Content>,
        epoch: Natural,
    ) -> Self {
        Self {
            made_as,
            to,
            content,
            epoch,
            stated: Vec::new(),
        }
    }

    /// Returns the form, stating the pairs `stated`, in the order given.
    #[must_use]
    pub fn stated(mut self, stated: Vec<(Text, Text)>) -> Self {
        self.stated = stated;
        self
    }

    /// Returns its hashed form: `{"plan":` and its form in the form of RFC 8785, then `}`.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] where the form cannot be written, which a form of texts and whole
    /// numbers never meets.
    pub fn hashed(&self) -> Result<String, Error> {
        digest::hashed(&Wrapped { plan: self })
    }

    /// Returns its digest, which its author's `apply` names (§5).
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] where its hashed form cannot be written, as [`Plan::hashed`].
    pub fn digest(&self) -> Result<Digest<Self>, Error> {
        self.hashed().map(|hashed| Digest::of(&hashed))
    }
}

/// What a plan's answer and a read of the plan say of it (§5): its digest, how many tasks it would
/// open, its selection's digest and the epoch it was made against; with when it expires on its
/// answer, and the very form its digest is made of on a read.
///
/// # Examples
///
/// ```
/// use munus_wire::{Digest, Natural, PlanSeen};
///
/// let zero = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
/// let mut seen = PlanSeen::new(Digest::new(zero)?, Natural::from(3), Digest::new(zero)?, Natural::from(1));
/// seen.expires = Some(Natural::from(3600));
/// let line = serde_json::to_string(&seen)?;
/// assert!(line.ends_with(r#""count":"3","selection":"sha256:0000000000000000000000000000000000000000000000000000000000000000","epoch":"1","expires":"3600"}"#));
/// assert_eq!(serde_json::from_str::<PlanSeen>(&line)?, seen);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct PlanSeen {
    /// Its digest, which its author's `apply` names.
    pub digest: Digest<Plan>,
    /// How many tasks it would open, one at each of its seats.
    pub count: Natural,
    /// Its selection's digest: its seats, in their order (§4.7).
    pub selection: Digest<Selection>,
    /// The epoch of the rules it was made against.
    pub epoch: Natural,
    /// When it expires, an instant of the ledger's time in seconds: present on the answer to the `send` that made it, absent on a read of it, which states it beside it as the gated act's own `expires`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub expires: Option<Natural>,
    /// The very form its digest is made of, whose hashed form any reader may make and hash again: present on a read of it, absent on the answer to the `send` that made it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Plan")]
    pub form: Option<Plan>,
}

/// How a plan seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "PlanSeen")]
struct PlanSeenFields {
    /// Its digest.
    digest: Digest<Plan>,
    /// How many tasks it would open.
    count: Natural,
    /// Its selection's digest.
    selection: Digest<Selection>,
    /// Its epoch.
    epoch: Natural,
    /// When it expires, on its answer.
    #[serde(default, deserialize_with = "expect::present")]
    expires: Option<Natural>,
    /// Its form, on a read.
    #[serde(default, deserialize_with = "expect::present")]
    form: Option<Plan>,
}

expect::own_object!(PlanSeen, fields PlanSeenFields, "a plan seen, which is a JSON object");

impl PlanSeen {
    /// Returns what is seen of the plan of digest `digest`, which would open `count` tasks, of the
    /// selection of digest `selection`, made against the epoch `epoch`; neither its expiry nor its
    /// form, which its answer and a read of it set.
    #[must_use]
    pub const fn new(
        digest: Digest<Plan>,
        count: Natural,
        selection: Digest<Selection>,
        epoch: Natural,
    ) -> Self {
        Self {
            digest,
            count,
            selection,
            epoch,
            expires: None,
            form: None,
        }
    }
}

/// Where a gated act stands (§5; §13, the read `{gated}` `state`).
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::GatedState::Waiting)?, r#""waiting""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum GatedState {
    /// It waits at its gate.
    Waiting,
    /// It passed, and took effect.
    Passed,
    /// It ended without passing, at its pass or otherwise, and not by its expiry.
    Ended,
    /// It expired without passing.
    Expired,
}

impl GatedState {
    /// Every state, in the order of §13.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::GatedState::ALL.len(), 4);
    /// ```
    pub const ALL: &'static [Self] = &[Self::Waiting, Self::Passed, Self::Ended, Self::Expired];
}

impl<'de> Deserialize<'de> for Open<GatedState> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

/// What a gated act's author sees of it (§5; §13, the read `{gated}`): where it stands, and how it
/// ended where it is `ended`, what it waits for, when it expires, and, for a plan, the plan with
/// the form its digest is made of and what its author said.
///
/// Until it passes, only its author sees it. Its `state` is a word of §13's, and a reader keeps a
/// word it does not know.
///
/// # Examples
///
/// ```
/// use munus_wire::{GatedSeen, GatedState, Natural, Open, Seen, Text};
///
/// let seen = GatedSeen::new(Open::Known(GatedState::Waiting), Text::new("apply")?, Natural::from(3600));
/// let line = serde_json::to_string(&Seen::Gated(seen.clone()))?;
/// assert_eq!(line, r#"{"gated":{"state":"waiting","waits":"apply","expires":"3600"}}"#);
/// assert_eq!(serde_json::from_str::<Seen>(&line)?, Seen::Gated(seen));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct GatedSeen {
    /// Where it stands: `waiting`, `passed`, `ended` or `expired`.
    #[schemars(with = "Open<GatedState>")]
    pub state: Open<GatedState>,
    /// How it ended, where its `state` is `ended`, and only there: the word its `end` states (§1.1), for a plan the code of the check that failed at its pass, or `capacity_gone`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub ending: Option<Text>,
    /// What it waits for, as its entry's `waits` writes it: `apply`, for a plan, its author's own `apply` of its digest.
    pub waits: Text,
    /// When it expires, or expired, an instant of the ledger's time in seconds.
    pub expires: Natural,
    /// The plan it is, where it is one: its digest, its count, its selection's digest, its epoch and the form its digest is made of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "PlanSeen")]
    pub plan: Option<Box<PlanSeen>>,
    /// What its author said in it, the content its act carried, which the plane never interprets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Content")]
    pub text: Option<Content>,
}

/// How a gated act seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "GatedSeen")]
struct GatedSeenFields {
    /// Where it stands.
    state: Open<GatedState>,
    /// How it ended, where it is `ended`.
    #[serde(default, deserialize_with = "expect::present")]
    ending: Option<Text>,
    /// What it waits for.
    waits: Text,
    /// When it expires.
    expires: Natural,
    /// The plan it is, where it is one.
    #[serde(default, deserialize_with = "expect::present")]
    plan: Option<Box<PlanSeen>>,
    /// What its author said in it.
    #[serde(default, deserialize_with = "expect::present")]
    text: Option<Content>,
}

expect::own_object!(GatedSeen, fields GatedSeenFields, "a gated act seen, which is a JSON object");

impl GatedSeen {
    /// Returns what is seen of a gated act that stands at `state`, waits for `waits` and expires at
    /// `expires`; neither how it ended, the plan it is, nor what its author said.
    #[must_use]
    pub const fn new(state: Open<GatedState>, waits: Text, expires: Natural) -> Self {
        Self {
            state,
            ending: None,
            waits,
            expires,
            plan: None,
            text: None,
        }
    }
}
