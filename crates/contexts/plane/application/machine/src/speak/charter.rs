// SPDX-License-Identifier: Apache-2.0
//! The roles a server's settings declare, its charter, made to stand in the space it serves
//! before it listens ([`Machine::chartered`]), each by the owner's own `rule` as the wire carries
//! it, which the plane admits as it admits any: the kernel decides each, and the machine reads
//! the roles the space holds to know which to make.
//!
//! A role of the charter stands where the space holds it as the settings say it ([`Said`]): its
//! seats its keys or not, its match, who may take it, compared as a set, and no lease. A role the
//! space lacks is declared, and one it holds otherwise is amended, where its `rule` can make it
//! stand: a role whose seats are its keys keeps that scope whatever a `rule` says, since a `rule`
//! states `scope` `key` and no other, and is refused before any `rule` is made, as is a `rule` the
//! machine does not read, so that such a start writes nothing.
//!
//! Each `rule` is made under the id `charter:<digest>:<role>:<revision>`: the charter's digest's
//! 64 digits, the role, and the revision of the space at which the start read its roles. The
//! ledger keeps which charter made each change; a start that made its rules and was not answered
//! makes the same ones again, under the same ids, and is answered as it was recorded; and a
//! charter applied again after another changed the role is read at a later revision, so its
//! `rule` is made anew, never answered as the first was. Once every `rule` is answered, the roles
//! are read again, and each must stand as the settings say, not as its `rule` says, so that a
//! fault between the two is a refusal. What keeps a role from standing, the plane's refusal or
//! the machine's failure, is the charter's refusal, naming the role and the cause.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use kernel::shape::ledger::Name;
use kernel::shape::seats::{Eligible, Match, Role};
use store::{Anchor, Beside, By, Ledger};
use wire::{Act, Open, Text};

use super::{Acted, made};
use crate::answer::as_role;
use crate::converse::{Halt, UNASSERTED, overtaken};
use crate::machine::{CHARTER, Failed, Machine, Refuses};
use crate::spell;

/// A role as a charter's settings say it is to stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// Its name.
    pub role: Text,
    /// Whether its seats are its keys: `scope = "key"`.
    pub keys: bool,
    /// How the regions of its seats match: `exact` or `prefix`.
    pub matching: Text,
    /// Who may take its seats.
    pub eligible: Admits,
}

/// Who a role of a charter admits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admits {
    /// Every principal: `any`.
    Any,
    /// These principals, in any order.
    Principals(Vec<Text>),
}

/// What a start's charter came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Charted {
    /// Every role of the charter stands as it says.
    Stood {
        /// Each role that a `rule` of the start declared or amended, in the charter's order.
        changed: Vec<Changed>,
        /// Each role the space holds that the charter leaves out, by its name, in the order of
        /// their names: kept as it stands.
        extra: Vec<Text>,
    },
    /// A role could not be made to stand as the charter says.
    Refused {
        /// The role.
        role: Text,
        /// What kept it from standing: the code the plane refused its `rule` with, the words of
        /// a field no `rule` takes back, or what the machine failed with.
        cause: Text,
    },
}

/// A role of the charter that a `rule` of the start made stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    /// The role.
    pub role: Text,
    /// Whether the space lacked it or held it otherwise.
    pub change: Change,
    /// The id the `rule` was made under.
    pub id: Text,
}

/// What a start's `rule` did to a role of its charter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The space held no role of its name, and the `rule` declared it.
    Declared,
    /// The space held it otherwise than the charter says, and the `rule` amended it.
    Amended,
}

/// What the start does with one role of its charter.
enum Step {
    /// The role stands as the charter says: nothing.
    Kept,
    /// Its `rule` declares or amends it.
    Made(Change),
    /// It stands with a field that no `rule` takes back, which the words say.
    Unstated(&'static str),
}

/// The words of a role whose seats are its keys, which a charter says are not.
const KEYED: &str =
    "the role stands with `scope = \"key\"`, its seats its keys, which no `rule` takes back";

/// The words of a role that a landed `rule` did not make stand.
const UNMADE: &str = "the role does not stand as the charter says once its `rule` was answered";

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Makes each role that `said` declares stand in the space it serves, as the space's owner,
    /// each by its `rule` among `rules`, the one at its place, as the wire carries it, made as the
    /// owner; `digest` is the charter's, `sha256:` and 64 lowercase hexadecimal digits. It reads
    /// the roles the space holds, makes each `rule` whose role it lacks or holds otherwise under
    /// the id this module names, reads the roles again, and answers what came of it: each role it
    /// declared or amended, and each the charter leaves out; or the first role that could not be
    /// made to stand, and why, where none was written but those before it, and none at all where
    /// its field is one no `rule` takes back or its `rule` is not read. A failure of a read of the
    /// roles is the first role's.
    ///
    /// # Errors
    ///
    /// A fault, where `digest` is not a charter's, or `rules` are not as many as `said`.
    pub async fn chartered(
        &self,
        digest: &str,
        said: &[Said],
        rules: &[Act],
    ) -> Result<Charted, Failed> {
        let digits = digits(digest)?;
        paired(said.len(), rules.len(), "roles")?;
        let Some(first) = said.first() else {
            return Ok(Charted::Stood {
                changed: Vec::new(),
                extra: Vec::new(),
            });
        };
        let owner = text(&self.setting.owner.0.0)?;
        let (held, revision) = match self.standing().await {
            Ok(standing) => standing,
            Err(failed) => return refused(&first.role, &failed),
        };
        let mut steps = Vec::with_capacity(rules.len());
        for (said, act) in said.iter().zip(rules) {
            if let Err(failed) = made(&self.setting.space, &owner, act) {
                return refused(&said.role, &failed);
            }
            match step(held.get(&Name(said.role.as_str().to_owned())), said) {
                Step::Kept => {}
                Step::Made(change) => steps.push((&said.role, change, act)),
                Step::Unstated(cause) => return refused_for(&said.role, cause),
            }
        }
        let mut changed = Vec::with_capacity(steps.len());
        for (role, change, act) in steps {
            let id = text(&format!("{CHARTER}{digits}:{}:{revision}", role.as_str()))?;
            let mut act = act.clone();
            act.id = id.clone();
            match self.act(&owner, &BTreeMap::new(), &act).await {
                Ok(Acted::Receipt(_)) => changed.push(Changed {
                    role: role.clone(),
                    change,
                    id,
                }),
                Ok(Acted::Refused { refusal, .. }) => {
                    return match refusal.reason() {
                        Open::Known(reason) => refused_for(role, reason.name()),
                        Open::Unknown(unknown) => refused_for(role, unknown.as_str()),
                    };
                }
                Err(failed) => return refused(role, &failed),
            }
        }
        match self.standing().await {
            Ok((held, _)) => stood(&held, said, changed),
            Err(failed) => refused(&first.role, &failed),
        }
    }

    /// Reads the roles the space holds, by name, and the revision of the head it read them at.
    async fn standing(&self) -> Result<(BTreeMap<Name, Role>, u64), Failed> {
        let now = self.store.time().await.map_err(Failed::Store)?;
        let owner = &self.setting.owner;
        let mut asking = (self.asking(owner, &UNASSERTED, now).await).map_err(halted)?;
        let facts = (self
            .facts(&mut asking, By::Begins(spell::ROLES.to_owned()))
            .await)
            .map_err(halted)?;
        let revision = asking.pinned.map_or(0, |(_, head)| head.revision.0);
        let roles = (facts.into_iter().filter_map(as_role))
            .map(|role| (role.name.clone(), role))
            .collect();
        Ok((roles, revision))
    }
}

/// Returns what came of a charter whose `rule`s were each answered, `changed` saying which
/// declared or amended a role, once the space holds the roles `held`: each role `said` declares
/// must stand as the settings say, and those it leaves out are its extras.
fn stood(
    held: &BTreeMap<Name, Role>,
    said: &[Said],
    changed: Vec<Changed>,
) -> Result<Charted, Failed> {
    let named: Vec<Name> = (said.iter())
        .map(|said| Name(said.role.as_str().to_owned()))
        .collect();
    for (said, name) in said.iter().zip(&named) {
        if !held.get(name).is_some_and(|role| stands(role, said)) {
            return refused_for(&said.role, UNMADE);
        }
    }
    let extra = (held.keys())
        .filter(|name| !named.contains(name))
        .map(|name| text(&name.0))
        .collect::<Result<_, _>>()?;
    Ok(Charted::Stood { changed, extra })
}

/// Returns what the start does with `role`, the role the space holds of the name `said` declares,
/// where it holds one.
fn step(role: Option<&Role>, said: &Said) -> Step {
    let Some(role) = role else {
        return Step::Made(Change::Declared);
    };
    if stands(role, said) {
        Step::Kept
    } else if role.keys && !said.keys {
        Step::Unstated(KEYED)
    } else {
        Step::Made(Change::Amended)
    }
}

/// Whether `role` stands as `said` says: its seats its keys or not, its match, who may take it,
/// compared as a set, and no lease.
fn stands(role: &Role, said: &Said) -> bool {
    let matching = match said.matching.as_str() {
        "exact" => Some(Match::Exact),
        "prefix" => Some(Match::Prefix),
        _ => None,
    };
    role.lease.is_none()
        && role.keys == said.keys
        && Some(role.matching) == matching
        && admits(&role.eligible, &said.eligible)
}

/// Whether `eligible`, who may take a role the space holds, is who `said` admits, the principals
/// compared as a set.
fn admits(eligible: &Eligible, said: &Admits) -> bool {
    match (eligible, said) {
        (Eligible::Any, Admits::Any) => true,
        (Eligible::Principals(held), Admits::Principals(named)) => {
            let held: BTreeSet<&str> = held
                .iter()
                .map(|principal| principal.0.0.as_str())
                .collect();
            let named: BTreeSet<&str> = named.iter().map(Text::as_str).collect();
            held == named
        }
        (Eligible::Declarer | Eligible::Principals(_), Admits::Any)
        | (Eligible::Any | Eligible::Declarer, Admits::Principals(_)) => false,
    }
}

/// Returns the charter refused at `role` for `cause`.
fn refused_for(role: &Text, cause: &str) -> Result<Charted, Failed> {
    Ok(Charted::Refused {
        role: role.clone(),
        cause: text(cause)?,
    })
}

/// Returns the charter refused at `role` for what the machine failed with as it made it stand.
fn refused(role: &Text, failed: &Failed) -> Result<Charted, Failed> {
    refused_for(role, &failure(failed))
}

/// Returns the words of a charter's refusal for what the machine failed with as it made a role
/// stand, the cause a host names.
#[must_use]
pub fn failure(failed: &Failed) -> String {
    match failed {
        Failed::NotBuilt(words)
        | Failed::PutBack(words)
        | Failed::Refuses(Refuses { words, .. }) => {
            format!("not built: {words}")
        }
        Failed::Fault(words) => format!("a fault: {words}"),
        Failed::Store(error) => format!("the store failed: {error}"),
        Failed::Unsure(error) => format!(
            "the store did not answer whether a `rule` landed ({error}): start again, which makes it again under the same id"
        ),
    }
}

/// Returns a fault where a charter of `said` roles or lines, as `what` names them, comes with
/// another number of `rules`.
pub(super) fn paired(said: usize, rules: usize, what: &str) -> Result<(), Failed> {
    if said == rules {
        Ok(())
    } else {
        Err(Failed::Fault(format!(
            "a charter of {said} {what} and {rules} rules"
        )))
    }
}

/// Returns the 64 digits of `digest`, a charter's, `sha256:` and 64 hexadecimal digits.
pub(super) fn digits(digest: &str) -> Result<&str, Failed> {
    (digest.strip_prefix("sha256:"))
        .filter(|digits| digits.len() == 64 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| Failed::Fault(format!("a charter's digest `{digest}`")))
}

/// Returns `words` as a text of the wire, which a role's name, a code and the module's words
/// always are.
pub(super) fn text(words: &str) -> Result<Text, Failed> {
    Text::new(words).map_err(|error| Failed::Fault(format!("`{words}`: {error}")))
}

/// Returns what a read of the roles that halted fails with: one whose head moved is overtaken,
/// which its first read, which pins the head, never is.
pub(super) fn halted(halt: Halt) -> Failed {
    match halt {
        Halt::Moved => overtaken(),
        Halt::Failed(failed) => failed,
    }
}
