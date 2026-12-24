// SPDX-License-Identifier: Apache-2.0
//! The names an output holds, walked when they are asked for from the output's schema, each
//! leaf's declared result and the registry's details: each place a name stands, as a key or as a
//! member of a closed list, with the text the schema gives it there. The registry's own lists,
//! of every reason and of every code, are their own keys' to answer, and no place of an output; a
//! reason's or a code's name that an output holds elsewhere is answered there.

use std::collections::HashMap;

use serde_json::{Map, Value};
use wire::{Code, Open, OutputEntry, OutputPlace, Path, Placed, Reason, ReasonEntry, Text};

use crate::{Error, Tree};

/// The keywords whose schemas restate a shape's conditions, never a place of its own.
const RESTATED: [&str; 5] = ["if", "then", "else", "not", "propertyNames"];

/// The keywords whose values are values, never schemas.
const VALUES: [&str; 5] = ["enum", "const", "examples", "default", "required"];

/// The keywords whose values are schemas by name: an object's keys, and the shapes a schema names.
const SCHEMAS: [&str; 3] = ["properties", "$defs", "patternProperties"];

/// What a name is at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands {
    /// A key of an object.
    Key,
    /// A member of a closed list.
    Member,
}

/// One place the walk meets a name.
#[derive(Clone, Debug)]
struct Met {
    /// The name.
    name: String,
    /// What it is there.
    stands: Stands,
    /// The leaf whose result holds it; none for the output's schema or the registry.
    leaf: Option<Path>,
    /// The reason whose details carry it as a key.
    reason: Option<Reason>,
    /// Its pointer, into the output's schema or the leaf's result.
    at: Option<String>,
    /// Its text there, where the schema gives one.
    meaning: Option<String>,
    /// For a key, the pointers of the closed lists its value takes; for a member, its list's.
    lists: Vec<String>,
}

/// Returns each name an output holds that the walk can answer, once each, in the order it first
/// stands: the output's schema, the leaves' results in the tree's order, then the registry's.
pub(super) fn names(tree: &Tree) -> Result<Vec<String>, Error> {
    Ok(named(walk(tree)?))
}

/// Returns each name of `met` that has a text at one place at least, once each, in order.
fn named(met: Vec<Met>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for one in met {
        if one.meaning.is_some() && !names.contains(&one.name) {
            names.push(one.name);
        }
    }
    names
}

/// Returns the entry of `name`, with the names its next actions describe: each member of a list
/// a key of the name takes, and the key that holds a member's list, each once and answerable; or
/// none where no place of the name has a text.
pub(super) fn entry(tree: &Tree, name: &str) -> Result<Option<(OutputEntry, Vec<String>)>, Error> {
    entry_in(&walk(tree)?, name)
}

/// Returns the entry of `name` among the places of `met`, as [`entry`] does.
fn entry_in(met: &[Met], name: &str) -> Result<Option<(OutputEntry, Vec<String>)>, Error> {
    let answers = |other: &str| (met.iter()).any(|one| one.name == other && one.meaning.is_some());
    let mut kept: Vec<(Met, Vec<Path>)> = Vec::new();
    let mut next: Vec<String> = Vec::new();
    for one in met
        .iter()
        .filter(|one| one.name == name && one.meaning.is_some())
    {
        let same = |(kept, _): &&mut (Met, Vec<Path>)| {
            kept.leaf.is_some() == one.leaf.is_some()
                && kept.reason == one.reason
                && kept.stands == one.stands
                && kept.at == one.at
                && kept.meaning == one.meaning
        };
        match (one.leaf.clone(), kept.iter_mut().find(same)) {
            (Some(leaf), Some((_, leaves))) => leaves.push(leaf),
            (leaf, _) => kept.push((one.clone(), leaf.into_iter().collect())),
        }
        let related = met.iter().filter(|other| {
            other.leaf == one.leaf
                && other.stands != one.stands
                && match one.stands {
                    Stands::Key => (one.lists.iter()).any(|list| other.lists.contains(list)),
                    Stands::Member => (other.lists.iter()).any(|list| one.lists.contains(list)),
                }
        });
        for other in related {
            if other.name != name && answers(&other.name) && !next.contains(&other.name) {
                next.push(other.name.clone());
            }
        }
    }
    if kept.is_empty() {
        return Ok(None);
    }
    let mut written = Vec::new();
    for (one, leaves) in kept {
        let Some(meaning) = one.meaning else {
            continue;
        };
        let mut placed = Placed::new(Text::new(&meaning)?).of(leaves);
        if let Some(reason) = one.reason {
            placed = placed.carried_by(Open::Known(reason));
        }
        if let Some(at) = one.at {
            placed = placed.at(Text::new(&at)?);
        }
        written.push(match one.stands {
            Stands::Key => OutputPlace::Key(placed),
            Stands::Member => OutputPlace::Member(placed),
        });
    }
    Ok(Some((OutputEntry::new(Text::new(name)?, written), next)))
}

/// Returns every place the walk meets a name, in order: the output's schema, each leaf's result
/// in the tree's order, then each reason's details and the keys it also carries.
fn walk(tree: &Tree) -> Result<Vec<Met>, Error> {
    let mut met = Vec::new();
    let output: Value = serde_json::from_str(wire::OUTPUT_SCHEMA)?;
    if let Value::Object(output) = &output {
        Walk::new(output, None).map(output, "", None, &mut met);
    }
    for command in tree.commands() {
        let leaf = command.leaf();
        Walk::new(&leaf.result, Some(&leaf.path)).map(&leaf.result, "", None, &mut met);
    }
    for reason in Reason::ALL {
        let entry = ReasonEntry::from(*reason);
        for (key, meaning) in entry.details().iter().chain(entry.also()) {
            met.push(Met {
                name: key.as_str().to_owned(),
                stands: Stands::Key,
                leaf: None,
                reason: Some(*reason),
                at: None,
                meaning: Some(meaning.as_str().to_owned()),
                lists: Vec::new(),
            });
        }
    }
    let mut lists: HashMap<(Option<&Path>, &[String]), Vec<&str>> = HashMap::new();
    for one in met.iter().filter(|one| one.stands == Stands::Member) {
        let list = lists.entry((one.leaf.as_ref(), &one.lists)).or_default();
        list.push(&one.name);
    }
    let registry: Vec<(Option<Path>, Vec<String>)> = (lists.into_iter())
        .filter(|(_, members)| the_registry_s(members))
        .map(|((leaf, list), _)| (leaf.cloned(), list.to_vec()))
        .collect();
    met.retain(|one| {
        one.stands == Stands::Key
            || !(registry.iter()).any(|(leaf, list)| *leaf == one.leaf && *list == one.lists)
    });
    Ok(met)
}

/// Returns whether a closed list of `members` is the registry's own: every reason, or every code,
/// whose members their own keys answer, and which is no output's place.
fn the_registry_s(members: &[&str]) -> bool {
    let every = |names: &[&str]| {
        names.len() == members.len() && names.iter().all(|name| members.contains(name))
    };
    every(
        &Reason::ALL
            .iter()
            .map(|reason| reason.name())
            .collect::<Vec<_>>(),
    ) || every(&Code::ALL.iter().map(|code| code.name()).collect::<Vec<_>>())
}

/// A walk of one schema, which a `$ref` in it is resolved against.
struct Walk<'a> {
    /// The schema's root.
    root: &'a Map<String, Value>,
    /// The leaf whose result it is; none for the output's schema.
    leaf: Option<&'a Path>,
}

impl<'a> Walk<'a> {
    /// Returns the walk of `root`, the result of `leaf` or the output's schema.
    const fn new(root: &'a Map<String, Value>, leaf: Option<&'a Path>) -> Self {
        Self { root, leaf }
    }

    /// Adds to `met` each place in the schema `node` at `at`, and below it; `list` is the pointer
    /// of the choices it is one of, where it is one.
    fn map(&self, node: &Map<String, Value>, at: &str, list: Option<&str>, met: &mut Vec<Met>) {
        if let Some(Value::String(member)) = node.get("const") {
            let meaning = node
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let list = list.unwrap_or(at).to_owned();
            met.push(self.met(member, Stands::Member, at, meaning, vec![list]));
        }
        if let Some(Value::Array(members)) = node.get("enum") {
            let list = format!("{at}/enum");
            for (index, member) in members.iter().enumerate() {
                if let Value::String(member) = member {
                    let at = format!("{list}/{index}");
                    met.push(self.met(member, Stands::Member, &at, None, vec![list.clone()]));
                }
            }
        }
        for (keyword, value) in node {
            if RESTATED.contains(&keyword.as_str()) || VALUES.contains(&keyword.as_str()) {
                continue;
            }
            let pointer = format!("{at}/{}", escaped(keyword));
            match value {
                Value::Object(children) if SCHEMAS.contains(&keyword.as_str()) => {
                    for (name, child) in children {
                        let at = format!("{pointer}/{}", escaped(name));
                        if keyword == "properties" {
                            let (meaning, lists) = (self.meaning(child), self.lists(child, &at));
                            met.push(self.met(name, Stands::Key, &at, meaning, lists));
                        }
                        if let Value::Object(child) = child {
                            self.map(child, &at, None, met);
                        }
                    }
                }
                Value::Object(child) => self.map(child, &pointer, None, met),
                Value::Array(items) => {
                    for (index, item) in items.iter().enumerate() {
                        if let Value::Object(child) = item {
                            self.map(child, &format!("{pointer}/{index}"), Some(&pointer), met);
                        }
                    }
                }
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
            }
        }
    }

    /// Returns the place of `name` at `at`.
    fn met(
        &self,
        name: &str,
        stands: Stands,
        at: &str,
        meaning: Option<String>,
        lists: Vec<String>,
    ) -> Met {
        Met {
            name: name.to_owned(),
            stands,
            leaf: self.leaf.cloned(),
            reason: None,
            at: Some(at.to_owned()),
            meaning,
            lists,
        }
    }

    /// Returns the text of a key whose value is `schema`: its own, or, where it is a `$ref` alone,
    /// its target's.
    fn meaning(&self, schema: &Value) -> Option<String> {
        let Value::Object(schema) = schema else {
            return None;
        };
        let own = schema.get("description").and_then(Value::as_str);
        let target = || match (schema.len(), schema.get("$ref")) {
            (1, Some(Value::String(reference))) => {
                self.resolved(reference)?.get("description")?.as_str()
            }
            _ => None,
        };
        own.or_else(target).map(str::to_owned)
    }

    /// Returns the pointers of the closed lists a value of `schema`, at `at`, takes, through its
    /// `$ref`s, its choices and its items.
    fn lists(&self, schema: &Value, at: &str) -> Vec<String> {
        let mut lists = Vec::new();
        let mut seen = Vec::new();
        self.gather(schema, at, &mut lists, &mut seen);
        lists
    }

    /// Adds to `lists` each closed list that `schema`, at `at`, reaches; `seen` holds each `$ref`
    /// followed, so that a shape that holds itself is followed once.
    fn gather(&self, schema: &Value, at: &str, lists: &mut Vec<String>, seen: &mut Vec<String>) {
        let Value::Object(schema) = schema else {
            return;
        };
        if let Some(Value::String(reference)) = schema.get("$ref")
            && !seen.contains(reference)
        {
            seen.push(reference.clone());
            if let Some(target) = self.resolved(reference) {
                let at = reference.trim_start_matches('#').to_owned();
                self.gather(&Value::Object(target.clone()), &at, lists, seen);
            }
        }
        if schema.get("enum").is_some() {
            lists.push(format!("{at}/enum"));
        }
        if schema.get("const").is_some_and(Value::is_string) {
            lists.push(at.to_owned());
        }
        for keyword in ["oneOf", "anyOf", "allOf"] {
            if let Some(Value::Array(items)) = schema.get(keyword) {
                let pointer = format!("{at}/{keyword}");
                for (index, item) in items.iter().enumerate() {
                    if item.get("const").is_some_and(Value::is_string) {
                        if !lists.contains(&pointer) {
                            lists.push(pointer.clone());
                        }
                    } else {
                        self.gather(item, &format!("{pointer}/{index}"), lists, seen);
                    }
                }
            }
        }
        if let Some(items) = schema.get("items") {
            self.gather(items, &format!("{at}/items"), lists, seen);
        }
    }

    /// Returns the shape a `$ref` of this schema names, where it names one of its own.
    fn resolved(&self, reference: &str) -> Option<&'a Map<String, Value>> {
        let pointer = reference.strip_prefix('#')?;
        let mut parts = pointer.split('/').skip(1);
        let first = unescaped(parts.next()?);
        let mut node = self.root.get(&first)?;
        for part in parts {
            node = match node {
                Value::Object(map) => map.get(&unescaped(part))?,
                Value::Array(items) => items.get(part.parse::<usize>().ok()?)?,
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => return None,
            };
        }
        node.as_object()
    }
}

/// Returns `key` as a part of a JSON Pointer (RFC 6901): `~` written `~0`, then `/` written `~1`.
fn escaped(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// Returns a part of a JSON Pointer as the key it names.
fn unescaped(part: &str) -> String {
    part.replace("~1", "/").replace("~0", "~")
}

#[cfg(test)]
mod tests;
