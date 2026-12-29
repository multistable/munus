// SPDX-License-Identifier: Apache-2.0
//! The roles the settings declare, `charter.roles` ([`Charter`]): what each of its tables names,
//! the rules a list of them is held to, the charter's digest, and each role's `rule` in the
//! wire's words, which a start applies as the space's owner before it listens, where the role
//! stands otherwise than the charter says.
//!
//! A table names each of a role's five fields, so that what the role is to be is said whole:
//! `name`, a lowercase letter then up to 31 lowercase letters, digits, `-` and `_`, never
//! `owner`, the scope's built-in role; `match`, `exact` or `prefix`; `lease`, `none`, the one
//! lease a `rule` states; `scope`, `key` or `none`; and `eligible`, `any` or a list of the
//! principals it admits, each once. No two tables name one role.
//!
//! The digest is of the charter's own form, its roles in the order of their names and each list
//! of principals in the order of theirs, so that the same roles have the same digest whichever
//! layer gave them, in whatever order, and whatever else the settings hold. Each role's `rule`
//! carries it in its id, which the ledger keeps.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use wire::{Act, ActName, Content, MadeAs, Text};

use crate::Error;
use crate::bound::ARGUMENT;
use crate::describe::told::{self, Told, described, words};

/// The most roles a charter declares.
pub const ROLES: usize = 32;

/// The longest name of a role, in characters: so that a role's `rule`'s id, `charter:`, the
/// digest's 64 digits, the name and a revision of 20 digits, three `:` apart, is at most
/// [`ARGUMENT`] characters, as every word of a line is.
pub const NAME: usize = 32;

/// The most principals a role's `eligible` names.
pub const PRINCIPALS: usize = 32;

/// The keys of a role's table, each named once.
pub const KEYS: [&str; 5] = ["name", "match", "lease", "scope", "eligible"];

/// The words of `match`, each with what it says, as `munus rule --match` says it.
pub const MATCHES: &[Told] = &[
    ("exact", "A take's seat covers that seat alone."),
    (
        "prefix",
        "A take's seat covers that seat and every seat under its key by whole segments, so that one registration of `<role>/<key>` covers every `<role>/<key>/...`.",
    ),
];

/// The words of `lease`: `none` alone, the one lease a `rule` states, with what it says, as
/// `munus rule --lease` says it.
pub const LEASES: &[Told] = &[(
    "none",
    "A hold of the role never lapses by silence and ends only by its release.",
)];

/// The words of `scope`, each with what it says: `key` as `munus rule --scope` says it, and
/// `none`, which the role's `rule` leaves unstated.
pub const SCOPES: &[Told] = &[
    (
        "key",
        "The role's seats are named one for each key, as a session's start takes `<role>/<key>`.",
    ),
    (
        "none",
        "The role's `rule` states no scope, so the role is declared with none: a message sent to `<role>/<key>` is accepted and waits there, but no session can register there, `munus register` being refused `not_eligible`, until the role is declared with `key`.",
    ),
];

/// What the word [`ANY`] of `eligible` says, as `munus rule --eligible` says it.
const ANY_TOLD: &str = "Every principal may take the role's seats.";

/// The word of `eligible` that admits every principal.
pub const ANY: &str = "any";

/// The id a role's `rule` is made under before the start gives it its own, which carries the
/// charter's digest, the role and the revision the start read.
const UNNAMED: &str = "charter";

/// Who may take a chartered role's seats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Eligible {
    /// Every principal: `any`.
    Any,
    /// These principals, each once, in the order of their names.
    Principals(Vec<String>),
}

/// One role of the charter, its five fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Role {
    /// Its name.
    pub name: String,
    /// How the regions of its seats match: `exact` or `prefix`.
    pub matching: String,
    /// Its lease: `none`.
    pub lease: String,
    /// Where its seats exist: `key`, one for each key, or `none`.
    pub scope: String,
    /// Who may take its seats.
    pub eligible: Eligible,
}

/// The roles the settings declare, in the order of their names; none where `charter.roles`
/// names none.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::settings::Charter;
///
/// let roles = serde_json::json!([
///     { "name": "runner", "match": "prefix", "lease": "none", "scope": "key", "eligible": "any" },
///     { "name": "agent", "match": "exact", "lease": "none", "scope": "key", "eligible": ["app:a", "app:b"] },
/// ]);
/// let charter = Charter::read(Some(&roles));
/// assert_eq!(charter.names(), ["agent", "runner"]);
/// assert!(charter.digest().starts_with("sha256:"));
/// assert_eq!(charter.rules()?[1].declared[1], serde_json::json!(["eligible", "any"]));
/// # Ok::<(), munus_cli::Error>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Charter {
    /// Each role, in the order of their names.
    roles: Vec<Role>,
    /// Each line of §6.7 that `charter.limits` sets, and its value, in the order of their names.
    limits: Vec<(String, String)>,
}

impl Charter {
    /// Returns the charter that `value`, the value of `charter.roles` its kind took, names; an
    /// empty one where it is none, or names no role.
    #[must_use]
    pub fn read(value: Option<&Value>) -> Self {
        let mut roles: Vec<Role> = (value.and_then(Value::as_array))
            .map_or_else(Vec::new, |tables| tables.iter().filter_map(role).collect());
        roles.sort_by(|one, other| one.name.cmp(&other.name));
        Self {
            roles,
            limits: Vec::new(),
        }
    }

    /// Returns the same charter, with the lines that `value`, the value of `charter.limits` its
    /// kind took, sets; none where it is none.
    #[must_use]
    pub fn limiting(mut self, value: Option<&Value>) -> Self {
        let mut limits: Vec<(String, String)> =
            (value.and_then(Value::as_object)).map_or_else(Vec::new, |lines| {
                (lines.iter())
                    .filter_map(|(line, value)| Some((line.clone(), value.as_str()?.to_owned())))
                    .collect()
            });
        limits.sort();
        self.limits = limits;
        self
    }

    /// Returns the charter that the start's value writes under `charter`, where it writes one: an
    /// empty one where it writes none.
    ///
    /// # Errors
    ///
    /// [`Error::Json`] where the start's value writes one that is not the start's shape, which
    /// the leaf's run never gives: a fault of the program.
    pub(in crate::serve) fn shown(value: Option<&Value>) -> Result<Self, Error> {
        let Some(written) = value else {
            return Ok(Self::default());
        };
        let roles = written.get("roles").and_then(listed).ok_or(Error::Json)?;
        let limits = match written.get("limits") {
            Some(limits) => Some(super::limits::listed(limits).ok_or(Error::Json)?),
            None => None,
        };
        let charter = Self::read(Some(&roles)).limiting(limits.as_ref());
        if written.get("digest").and_then(Value::as_str) == Some(charter.digest().as_str()) {
            Ok(charter)
        } else {
            Err(Error::Json)
        }
    }

    /// Whether it declares no role and sets no line.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.roles.is_empty() && self.limits.is_empty()
    }

    /// Returns each line it sets and its value, in the order of their names.
    #[must_use]
    pub fn limits(&self) -> &[(String, String)] {
        &self.limits
    }

    /// Returns the name of each line it sets, in their order.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.limits.iter().map(|(line, _)| line.clone()).collect()
    }

    /// Returns each role, in the order of their names.
    #[must_use]
    pub fn roles(&self) -> &[Role] {
        &self.roles
    }

    /// Returns the name of each role, in their order.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.roles.iter().map(|role| role.name.clone()).collect()
    }

    /// Returns its digest, `sha256:` and 64 lowercase hexadecimal digits: of its roles, in the
    /// order of their names, as [`Charter::tables`] writes them, and of its lines, where it sets
    /// any, so that a charter of roles alone has the digest it had before a charter set lines.
    #[must_use]
    pub fn digest(&self) -> String {
        let mut charter = Map::new();
        charter.insert("charter".to_owned(), self.tables());
        if !self.limits.is_empty() {
            charter.insert("limits".to_owned(), self.limited());
        }
        Content::new(Value::Object(charter))
            .digest()
            .map_or_else(|_| String::new(), |digest| digest.as_str().to_owned())
    }

    /// Returns its roles as `charter.roles` writes them, in the order of their names.
    #[must_use]
    pub fn tables(&self) -> Value {
        Value::Array(self.roles.iter().map(table).collect())
    }

    /// Returns its lines as `charter.limits` writes them, a table from each line to its value.
    #[must_use]
    pub fn limited(&self) -> Value {
        Value::Object(
            (self.limits.iter())
                .map(|(line, value)| (line.clone(), Value::from(value.as_str())))
                .collect(),
        )
    }

    /// Returns it as the start's value writes it: its digest and its roles, and its lines where
    /// it sets any.
    pub(in crate::serve) fn value(&self) -> Value {
        let mut value = Map::new();
        value.insert("digest".to_owned(), Value::from(self.digest()));
        value.insert("roles".to_owned(), self.tables());
        if !self.limits.is_empty() {
            value.insert("limits".to_owned(), self.limited());
        }
        Value::Object(value)
    }

    /// Returns each line's `rule`, made as the owner, in the order of the lines: the pair `limit`
    /// alone, of the one line and its value. Its id is a placeholder, which the start replaces
    /// with its own.
    ///
    /// # Errors
    ///
    /// [`Error::Wire`] where the placeholder is no text the wire takes: a fault of the program.
    pub fn limit_rules(&self) -> Result<Vec<Act>, Error> {
        (self.limits.iter())
            .map(|(line, value)| {
                let mut act = Act::new(Text::new(UNNAMED)?, ActName::Rule, MadeAs::Owner);
                act.declared = vec![json!(["limit", [[line, value]]])];
                Ok(act)
            })
            .collect()
    }

    /// Returns each role's `rule`, made as the owner, in the order of the roles: the role, then
    /// `eligible`, `lease` and `match`, and `scope` where it is `key`, the one scope a `rule`
    /// states, so that a `rule` that states none declares a role with no scope. Its id is a
    /// placeholder, which the start replaces with its own.
    ///
    /// # Errors
    ///
    /// [`Error::Wire`] where the placeholder is no text the wire takes: a fault of the program.
    pub fn rules(&self) -> Result<Vec<Act>, Error> {
        self.roles
            .iter()
            .map(|role| {
                let mut act = Act::new(Text::new(UNNAMED)?, ActName::Rule, MadeAs::Owner);
                let eligible = match &role.eligible {
                    Eligible::Any => json!(ANY),
                    Eligible::Principals(principals) => json!(principals),
                };
                act.declared = vec![
                    Value::from(role.name.as_str()),
                    json!(["eligible", eligible]),
                    json!(["lease", role.lease]),
                    json!(["match", role.matching]),
                ];
                if role.scope == "key" {
                    act.declared.push(json!(["scope", "key"]));
                }
                Ok(act)
            })
            .collect()
    }

    /// Returns the schema of the start's value of it: its digest, its roles and its lines; the
    /// start's result gives the last two the settings' own sentences.
    pub(in crate::serve) fn schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "digest": { "type": "string", "pattern": "^sha256:[0-9a-f]{64}$", "description": "Its digest, `sha256:` and 64 lowercase hexadecimal digits, of its roles and its lines, which each role's `rule` carries in its id, which the ledger keeps." },
                "roles": schema(),
                "limits": super::limits::schema()
            },
            "required": ["digest", "roles"]
        })
    }
}

/// Returns the role that `table`, a table of `charter.roles` its kind took, names.
fn role(table: &Value) -> Option<Role> {
    let text = |key: &str| table.get(key)?.as_str().map(str::to_owned);
    let eligible = match table.get("eligible")? {
        Value::String(any) if any == ANY => Eligible::Any,
        Value::Array(principals) => {
            let mut principals = (principals.iter())
                .map(|principal| principal.as_str().map(str::to_owned))
                .collect::<Option<Vec<String>>>()?;
            principals.sort();
            Eligible::Principals(principals)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
            return None;
        }
    };
    Some(Role {
        name: text("name")?,
        matching: text("match")?,
        lease: text("lease")?,
        scope: text("scope")?,
        eligible,
    })
}

/// Returns `role` as a table of `charter.roles` writes it.
fn table(role: &Role) -> Value {
    let eligible = match &role.eligible {
        Eligible::Any => json!(ANY),
        Eligible::Principals(principals) => json!(principals),
    };
    json!({
        "name": role.name,
        "match": role.matching,
        "lease": role.lease,
        "scope": role.scope,
        "eligible": eligible
    })
}

/// Whether `name` is a role's name a charter takes: a lowercase letter, then up to `NAME - 1`
/// lowercase letters, digits, `-` and `_`; and not `owner`, the scope's built-in role.
fn named(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= NAME
        && name != "owner"
        && bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}

/// Whether `value` is a role's `eligible`: `any`, or a list of 1 to [`PRINCIPALS`] principals,
/// each a text of 1 to [`ARGUMENT`] characters, and each once.
fn admits(value: &Value) -> bool {
    match value {
        Value::String(any) => any == ANY,
        Value::Array(principals) => {
            let texts: Option<Vec<&str>> = principals.iter().map(Value::as_str).collect();
            texts.is_some_and(|texts| {
                (1..=PRINCIPALS).contains(&texts.len())
                    && (texts.iter()).all(|text| (1..=ARGUMENT).contains(&text.chars().count()))
                    && (texts.iter().collect::<BTreeSet<_>>().len() == texts.len())
            })
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => false,
    }
}

/// Returns `value` where it is a value of `charter.roles`: a list of at most [`ROLES`] tables,
/// each of the five [`KEYS`] and no other, each as its field takes it, no two naming one role.
pub(super) fn listed(value: &Value) -> Option<Value> {
    let tables = value.as_array().filter(|tables| tables.len() <= ROLES)?;
    let word = |table: &serde_json::Map<String, Value>, key: &str, told: &[Told]| {
        (table.get(key).and_then(Value::as_str)).is_some_and(|word| words(told).contains(&word))
    };
    let mut names: Vec<&str> = Vec::with_capacity(tables.len());
    for table in tables {
        let table = table.as_object()?;
        let name = table.get("name").and_then(Value::as_str)?;
        let held = table.len() == KEYS.len()
            && named(name)
            && !names.contains(&name)
            && word(table, "match", MATCHES)
            && word(table, "lease", LEASES)
            && word(table, "scope", SCOPES)
            && table.get("eligible").is_some_and(admits);
        if !held {
            return None;
        }
        names.push(name);
    }
    Some(value.clone())
}

/// Returns what `charter.roles` takes, as a refusal's change says it.
pub(super) fn takes() -> String {
    format!(
        "a list of at most {ROLES} tables, each giving each of `name`, `match`, `lease`, `scope` and `eligible` once: `name` a lowercase letter then up to {} lowercase letters, digits, `-` and `_`, not `owner`, and named by no other table; `match` one of `exact`, `prefix`; `lease` `none`; `scope` one of `key`, `none`; and `eligible` `any`, or a list of 1 to {PRINCIPALS} principals, each a text of 1 to {ARGUMENT} characters, and each once",
        NAME - 1
    )
}

/// Returns the schema of `charter.roles`.
pub(super) fn schema() -> Value {
    let principal = json!({ "type": "string", "minLength": 1, "maxLength": ARGUMENT });
    json!({
        "type": "array",
        "maxItems": ROLES,
        "items": {
            "type": "object",
            "properties": {
                "name": { "type": "string", "minLength": 1, "maxLength": NAME, "pattern": "^[a-z][a-z0-9_-]*$", "not": { "const": "owner" }, "description": "The role it declares." },
                "match": described(told::listed(MATCHES), "How a take's seat covers the role's seats: `exact`, that seat alone; or `prefix`, that seat and every seat under its key by whole segments."),
                "lease": described(told::listed(LEASES), "The silence after which a hold of the role lapses: `none`, so that it never lapses by silence and ends only by its release."),
                "scope": described(told::listed(SCOPES), "How the role's seats are named: `key`, one for each key, as a session's start takes `<role>/<key>`; or `none`, where the role's `rule` states no scope, so the role is declared with none."),
                "eligible": {
                    "description": "Who may take the role's seats: `any`, every principal; or the list of the principals it admits, so that those alone may take them.",
                    "oneOf": [
                        { "type": "string", "const": ANY, "description": ANY_TOLD },
                        { "type": "array", "minItems": 1, "maxItems": PRINCIPALS, "uniqueItems": true, "items": principal }
                    ]
                }
            },
            "required": KEYS,
            "additionalProperties": false
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{ARGUMENT, NAME, named};

    /// The id of a role's `rule`, with the longest name a charter takes, at the furthest revision
    /// a space reaches, is a word a line takes.
    ///
    /// Scenario: the name of [`NAME`] characters, `a` then `b`s, and the one a character longer;
    /// and the id `charter:<64 digits>:<name>:<revision>` that a start makes the `rule` of the
    /// first under, the revision `u64::MAX`.
    ///
    /// Expected behavior:
    /// - the first name is taken, and the longer one refused;
    /// - the id is 126 characters, at most [`ARGUMENT`], the bound of a word of a line.
    #[test]
    fn the_id_of_the_longest_role_s_rule_is_a_word_a_line_takes() {
        let longest = format!("a{}", "b".repeat(NAME - 1));
        let longer = format!("{longest}b");
        let id = format!("charter:{}:{longest}:{}", "f".repeat(64), u64::MAX);

        assert!(named(&longest));
        assert!(!named(&longer));
        assert_eq!(id.chars().count(), 126);
        assert!(id.chars().count() <= ARGUMENT);
    }
}
