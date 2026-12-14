// SPDX-License-Identifier: Apache-2.0
//! The roles a server's settings declare, its charter, made to stand in the space it serves
//! before it listens ([`Machine::chartered`]), each by the owner's own `rule` as the wire carries
//! it, which the plane admits as it admits any: the kernel decides each, and the machine reads
//! the roles the space holds to know which to make.
//!
//! A role of the charter stands where the space holds it with the scope, the eligibility and the
//! match the charter says, and no lease: the fields of the role that a `rule` states, which it
//! leaves as they are otherwise ([`declare::amended`]). A role the space lacks is declared, and
//! one it holds otherwise is amended, where its `rule` can make it stand: a role whose seats are
//! its keys keeps that scope whatever a `rule` says, since a `rule` states `scope` `key` and no
//! other, and so does a lease, which a `rule` states none of. Such a role is refused before any
//! `rule` is made, so that a refused start writes nothing.
//!
//! Each `rule` is made under the id `charter:<digest>:<role>:<revision>`: the charter's digest's
//! 64 digits, the role, and the revision of the space at which the start read its roles. The
//! ledger keeps which charter made each change; a start that made its rules and was not answered
//! makes the same ones again, under the same ids, and is answered as it was recorded; and a
//! charter applied again after another changed the role is read at a later revision, so its
//! `rule` is made anew, never answered as the first was. Once every `rule` is answered, the roles
//! are read again, and each must stand.

use std::collections::BTreeMap;

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::seats::declare::{self, Declaration};
use kernel::shape::ledger::Name;
use kernel::shape::seats::Role;
use store::{Anchor, Beside, By, Ledger};
use wire::{Act, Open, Text};

use super::{Acted, made};
use crate::answer::as_role;
use crate::converse::{Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::spell;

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
        /// What kept it from standing: the code the plane refused its `rule` with, or the words of
        /// a field no `rule` takes back.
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

/// The words of a role that stands with a lease, which a charter says it has none of.
const LEASED: &str = "the role stands with a lease, which no `rule` takes back";

/// The words of a role that a landed `rule` did not make stand.
const UNMADE: &str = "the role does not stand as the charter says once its `rule` was answered";

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Makes each role that `rules` declares stand in the space it serves, as the space's owner:
    /// `rules` are the charter's `rule`s as the wire carries them, made as the owner, in the
    /// charter's order, and `digest` is the charter's, `sha256:` and 64 lowercase hexadecimal
    /// digits. It reads the roles the space holds, makes each `rule` whose role it lacks or holds
    /// otherwise under the id this module names, reads the roles again, and answers what came of
    /// it: each role it declared or amended, and each the charter leaves out; or the first role
    /// that could not be made to stand, where none was written but those before it, and none at
    /// all where its field is one no `rule` takes back.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: a fault, where `digest` is not a charter's or a `rule` declares no role;
    /// not built, where the machine does not read a `rule`, as [`made`] says; and whatever
    /// reading the roles and [`Machine::act`] fail with.
    pub async fn chartered(&self, digest: &str, rules: &[Act]) -> Result<Charted, Failed> {
        let digits = (digest.strip_prefix("sha256:"))
            .filter(|digits| {
                digits.len() == 64 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            .ok_or_else(|| Failed::Fault(format!("a charter's digest `{digest}`")))?;
        let owner = text(&self.setting.owner.0.0)?;
        let (held, revision) = self.standing().await?;
        let mut steps = Vec::with_capacity(rules.len());
        for act in rules {
            let (name, declaration) = declared(&made(&self.setting.space, &owner, act)?)?;
            let role = text(&name.0)?;
            match step(held.get(&name), &declaration) {
                Step::Kept => {}
                Step::Made(change) => steps.push((role, change, act)),
                Step::Unstated(cause) => {
                    return Ok(Charted::Refused {
                        role,
                        cause: text(cause)?,
                    });
                }
            }
        }
        let mut changed = Vec::with_capacity(steps.len());
        for (role, change, act) in steps {
            let id = text(&format!("charter:{digits}:{}:{revision}", role.as_str()))?;
            let mut act = act.clone();
            act.id = id.clone();
            match self.act(&owner, &BTreeMap::new(), &act).await? {
                Acted::Receipt(_) => changed.push(Changed { role, change, id }),
                Acted::Refused { refusal, .. } => {
                    let cause = match refusal.reason() {
                        Open::Known(reason) => text(reason.name())?,
                        Open::Unknown(unknown) => text(unknown.as_str())?,
                    };
                    return Ok(Charted::Refused { role, cause });
                }
            }
        }
        self.stood(rules, changed).await
    }

    /// Reads the roles again once every `rule` of `rules` was answered, which `changed` says: each
    /// must stand as the charter says, and those it leaves out are its extras.
    async fn stood(&self, rules: &[Act], changed: Vec<Changed>) -> Result<Charted, Failed> {
        let owner = text(&self.setting.owner.0.0)?;
        let (held, _) = self.standing().await?;
        let mut named = Vec::with_capacity(rules.len());
        for act in rules {
            let (name, declaration) = declared(&made(&self.setting.space, &owner, act)?)?;
            if !held
                .get(&name)
                .is_some_and(|role| stands(role, &declaration))
            {
                return Ok(Charted::Refused {
                    role: text(&name.0)?,
                    cause: text(UNMADE)?,
                });
            }
            named.push(name);
        }
        let extra = (held.keys())
            .filter(|name| !named.contains(name))
            .map(|name| text(&name.0))
            .collect::<Result<_, _>>()?;
        Ok(Charted::Stood { changed, extra })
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

/// Returns the role a charter's `rule`, read as `made`, declares, and what it states of it.
fn declared(made: &kernel::acts::Made) -> Result<(Name, Declaration), Failed> {
    let Stated::Rule(Rule::Role { name, declaration }) = &made.stated else {
        return Err(Failed::Fault(
            "a charter's act that declares no role".to_owned(),
        ));
    };
    Ok((name.clone(), declaration.clone()))
}

/// Returns what the start does with `role`, the role the space holds of the name a `rule` that
/// states `declaration` declares, where it holds one.
fn step(role: Option<&Role>, declaration: &Declaration) -> Step {
    let Some(role) = role else {
        return Step::Made(Change::Declared);
    };
    if stands(role, declaration) {
        return Step::Kept;
    }
    match declare::amended(role, declaration) {
        Ok(after) if !stands(&after, declaration) && after.keys && declaration.keys.is_none() => {
            Step::Unstated(KEYED)
        }
        Ok(after) if !stands(&after, declaration) => Step::Unstated(LEASED),
        Ok(_) | Err(_) => Step::Made(Change::Amended),
    }
}

/// Whether `role` stands as a charter's `rule` that states `declaration` says: with no lease, and
/// as the `rule` leaves it, its scope `key` only where the `rule` states it.
fn stands(role: &Role, declaration: &Declaration) -> bool {
    let said = Declaration {
        keys: Some(declaration.keys.unwrap_or(false)),
        ..declaration.clone()
    };
    role.lease.is_none() && declare::amended(role, &said).is_ok_and(|after| after == *role)
}

/// Returns `words` as a text of the wire, which a role's name, a code and the module's words
/// always are.
fn text(words: &str) -> Result<Text, Failed> {
    Text::new(words).map_err(|error| Failed::Fault(format!("`{words}`: {error}")))
}

/// Returns what a read of the roles that halted fails with: one whose head moved is overtaken,
/// which its first read, which pins the head, never is.
fn halted(halt: Halt) -> Failed {
    match halt {
        Halt::Moved => overtaken(),
        Halt::Failed(failed) => failed,
    }
}
