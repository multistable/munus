// SPDX-License-Identifier: Apache-2.0
//! Names, and what is "the same".
//!
//! The plane makes ids; a vector writes each as a name, a string that starts with `@`. In an
//! expected observation, a name not yet bound binds to the value at its place in what came; a
//! name already bound must be that value, and two names never bind one value. In an input, a
//! name is replaced by the value it is bound to, and is always bound by an earlier observation.
//!
//! Strings, booleans and `null` are the same when identical; numbers when equal, so that `10`
//! and `10.0` are the same. An object in an expectation lists the keys compared, and what came
//! may carry more. A list is compared item by item, in order, and must be as long.
//!
//! A revision is compared exactly, but past a restore: the restore's own entry may stand at any
//! revision past every one issued before it, which the text says (§1.1), and the model's is the
//! next ([`Names::restored`]); every revision expected at or past it is then compared that far on.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde_json::{Number, Value};

/// A difference: where, and what was expected and what came, as a sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// Where: the step, which observation or read, and the place inside it.
    pub at: String,
    /// What was expected and what came.
    pub why: String,
}

/// The names a vector gives to ids: bound at first sight, one value each.
#[derive(Debug, Default)]
pub struct Names {
    value: BTreeMap<String, Value>,
    name: BTreeMap<String, String>,
    /// Each restore's revision as the vector expects it, and how far past it every revision
    /// expected from there on came, in the order of the restores.
    shifts: Vec<(u64, u64)>,
}

/// Returns `value` as a name, where it is one: a string that starts with `@`.
#[must_use]
pub fn name(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| text.starts_with('@'))
}

impl Names {
    /// Returns `input` with each name replaced by the value it is bound to.
    ///
    /// # Errors
    ///
    /// A [`Mismatch`] at `at` for a name used before anything bound it.
    pub fn substitute(&self, input: &Value, at: &str) -> Result<Value, Mismatch> {
        if let Some(name) = name(input) {
            return self.value.get(name).cloned().ok_or_else(|| Mismatch {
                at: at.to_owned(),
                why: format!("the name {name} is used before anything bound it"),
            });
        }
        Ok(match input {
            Value::Array(items) => Value::Array(
                items
                    .iter()
                    .map(|item| self.substitute(item, at))
                    .collect::<Result<_, _>>()?,
            ),
            Value::Object(fields) => Value::Object(
                fields
                    .iter()
                    .map(|(key, item)| Ok((key.clone(), self.substitute(item, at)?)))
                    .collect::<Result<_, Mismatch>>()?,
            ),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => input.clone(),
        })
    }

    /// Takes a restore's entries, `want` as the vector expects them and `came` as they came: the
    /// first entry's revision is held to be past every revision issued before it, the one before
    /// the revision expected, as far on as the restores before it moved it; and every revision
    /// expected from it on is then compared as far past it as the entry came. A restore that
    /// expects or gives no entry moves nothing.
    ///
    /// # Errors
    ///
    /// A [`Mismatch`] at `at` where the entry came at a revision issued before it.
    pub fn restored(&mut self, want: &Value, came: &Value, at: &str) -> Result<(), Mismatch> {
        let first = |entries: &Value| entries.get(0)?.get("revision")?.as_u64();
        let (Some(wanted), Some(given)) = (first(want), first(came)) else {
            return Ok(());
        };
        let bound = self.shifted(wanted);
        if given < bound {
            return Err(Mismatch {
                at: format!("{at} entries[0].revision"),
                why: format!(
                    "a restore's entry at {given}, which is not past every revision issued, {}",
                    bound.saturating_sub(1)
                ),
            });
        }
        self.shifts.push((wanted, given - wanted));
        Ok(())
    }

    /// The revision `wanted` is compared as: as far past it as the last restore expected at or
    /// before it came.
    fn shifted(&self, wanted: u64) -> u64 {
        let by = (self.shifts.iter().rev())
            .find(|(from, _)| *from <= wanted)
            .map_or(0, |(_, by)| *by);
        wanted.saturating_add(by)
    }

    /// Holds `came` to `want`, binding each name of `want` not yet bound to what stands in its
    /// place in `came`; a revision, under the key `revision`, as far on as the restores before it
    /// moved it.
    ///
    /// # Errors
    ///
    /// The first [`Mismatch`], at `at` and the place inside it.
    pub fn matches(&mut self, want: &Value, came: &Value, at: &str) -> Result<(), Mismatch> {
        let differ = |why: String| {
            Err(Mismatch {
                at: at.to_owned(),
                why,
            })
        };
        if let Some(name) = name(want) {
            if let Some(bound) = self.value.get(name) {
                return if bound == came {
                    Ok(())
                } else {
                    differ(format!("{name} is {bound}, and here {came}"))
                };
            }
            let key = canonical(came);
            if let Some(other) = self.name.get(&key) {
                return differ(format!("{came} is already {other}, not {name}"));
            }
            self.value.insert(name.to_owned(), came.clone());
            self.name.insert(key, name.to_owned());
            return Ok(());
        }
        match (want, came) {
            (Value::Object(wanted), Value::Object(given)) => {
                for (key, item) in wanted {
                    let Some(given) = given.get(key) else {
                        return differ(format!("`{key}` is missing"));
                    };
                    let shifted = (key == "revision")
                        .then(|| item.as_u64().map(|revision| self.shifted(revision)))
                        .flatten();
                    match shifted {
                        Some(revision) => {
                            self.matches(&revision.into(), given, &format!("{at}.{key}"))?
                        }
                        None => self.matches(item, given, &format!("{at}.{key}"))?,
                    }
                }
                Ok(())
            }
            (Value::Object(_), _) => differ(format!("expected an object, got {came}")),
            (Value::Array(wanted), Value::Array(given)) if wanted.len() == given.len() => {
                for (index, (item, given)) in wanted.iter().zip(given).enumerate() {
                    self.matches(item, given, &format!("{at}[{index}]"))?;
                }
                Ok(())
            }
            (Value::Array(wanted), _) => {
                differ(format!("expected {} items, got {came}", wanted.len()))
            }
            (Value::Number(wanted), Value::Number(given)) if equal(wanted, given) => Ok(()),
            (Value::Null, Value::Null) => Ok(()),
            (Value::Bool(wanted), Value::Bool(given)) if wanted == given => Ok(()),
            (Value::String(wanted), Value::String(given)) if wanted == given => Ok(()),
            (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_), _) => {
                differ(format!("expected {want}, got {came}"))
            }
        }
    }
}

/// Whether two numbers are equal: exactly where both are whole, else as 64-bit floats.
fn equal(left: &Number, right: &Number) -> bool {
    match (left.as_i128(), right.as_i128()) {
        (Some(left), Some(right)) => left == right,
        _ => left
            .as_f64()
            .zip(right.as_f64())
            .is_some_and(|(left, right)| left.partial_cmp(&right) == Some(Ordering::Equal)),
    }
}

/// The text of a value with every object's keys sorted, `, ` between items and `: ` after a
/// key: one text for one value, whatever order its keys came in. It names a standing read.
#[must_use]
pub fn canonical(value: &Value) -> String {
    match value {
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(canonical).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Object(fields) => {
            let mut sorted: Vec<(&String, &Value)> = fields.iter().collect();
            sorted.sort_by_key(|(key, _)| *key);
            let items: Vec<String> = sorted
                .into_iter()
                .map(|(key, item)| format!("{}: {}", Value::String(key.clone()), canonical(item)))
                .collect();
            format!("{{{}}}", items.join(", "))
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Names, canonical};

    /// A name binds at first sight, and must stand for one value after.
    ///
    /// Scenario: one vector's names, through four steps: an expectation that names `@task1`
    /// where `t-7` came, beside a key it does not list; an input that uses `@task1`; `@task1`
    /// expected where `t-8` came; `@task2` expected where `t-7` came; and an input that uses
    /// `@set1`, which nothing bound.
    ///
    /// Expected behavior:
    /// - the first expectation matches, though what came carries more;
    /// - the input is given with `t-7` in place of `@task1`;
    /// - `@task1` against `t-8` is a mismatch: `@task1 is "t-7", and here "t-8"`;
    /// - `@task2` against `t-7` is a mismatch: `"t-7" is already @task1, not @task2`;
    /// - the input with `@set1` is a mismatch: `the name @set1 is used before anything bound it`.
    #[test]
    fn a_name_binds_at_first_sight_and_must_stand_for_one_value_after() {
        let mut names = Names::default();

        assert_eq!(
            names.matches(
                &json!({"ref": "@task1"}),
                &json!({"ref": "t-7", "more": 1}),
                "step 1"
            ),
            Ok(())
        );
        assert_eq!(
            names.substitute(&json!({"task": "@task1"}), "step 2"),
            Ok(json!({"task": "t-7"}))
        );
        let again = names
            .matches(&json!("@task1"), &json!("t-8"), "step 2 receipt")
            .unwrap_err();
        let twice = names
            .matches(&json!("@task2"), &json!("t-7"), "step 3 receipt")
            .unwrap_err();
        let unbound = names.substitute(&json!(["@set1"]), "step 4").unwrap_err();

        assert_eq!(again.why, "@task1 is \"t-7\", and here \"t-8\"");
        assert_eq!(twice.why, "\"t-7\" is already @task1, not @task2");
        assert_eq!(
            unbound.why,
            "the name @set1 is used before anything bound it"
        );
    }

    /// Numbers are the same when they are equal, and nothing else is the same across types.
    ///
    /// Scenario: expectations against what came: `10` against `10.0`; `1` against `true`; `null`
    /// against `false`; a list of one against a list of two; an object that lists `live` against
    /// an empty one; and a number deep in an object, `1` against `2`.
    ///
    /// Expected behavior:
    /// - `10` and `10.0` are the same;
    /// - `1` and `true`, `null` and `false`, and the two lists each differ;
    /// - the object without `live` is a mismatch at its place, `` `live` is missing ``;
    /// - the deep number is a mismatch at its place inside, `f.a[0].b`: `expected 1, got 2`.
    #[test]
    fn numbers_are_the_same_when_equal_and_nothing_else_is_the_same_across_types() {
        let mut names = Names::default();

        assert_eq!(names.matches(&json!(10), &json!(10.0), "a"), Ok(()));
        assert!(names.matches(&json!(1), &json!(true), "b").is_err());
        assert!(names.matches(&json!(null), &json!(false), "c").is_err());
        assert!(names.matches(&json!([1]), &json!([1, 2]), "d").is_err());
        let missing = names
            .matches(&json!({"live": true}), &json!({}), "e")
            .unwrap_err();
        let deep = names
            .matches(&json!({"a": [{"b": 1}]}), &json!({"a": [{"b": 2}]}), "f")
            .unwrap_err();

        assert_eq!(
            (missing.at.as_str(), missing.why.as_str()),
            ("e", "`live` is missing")
        );
        assert_eq!(
            (deep.at.as_str(), deep.why.as_str()),
            ("f.a[0].b", "expected 1, got 2")
        );
    }

    /// A restore's entry is compared as a bound past every revision issued, and each revision
    /// expected from it on as far past it as it came; one before it, exactly.
    ///
    /// Scenario: one vector's names: a restore expected at revision 7, whose entry came at 70;
    /// then an entry expected at 8 that came at 71, and one expected at 8 that came at 8; a token
    /// expected at revision 2 that came at 2; a second restore expected at 10, which came at 73;
    /// then a restore of another vector expected at 7 that came at 6, and one with no entry.
    ///
    /// Expected behavior:
    /// - the first restore, the entry at 71, the token at 2 and the second restore match;
    /// - the entry at 8 differs: `expected 71, got 8`;
    /// - the restore at 6 differs at its entry's revision: its entry is not past every revision
    ///   issued, 6;
    /// - the restore with no entry matches.
    #[test]
    fn a_restore_s_revision_is_a_bound_and_moves_every_revision_after_it() {
        let mut names = Names::default();
        let entry = |revision: u64| json!([{"revision": revision}]);

        let restored = names.restored(&entry(7), &entry(70), "step 8");
        let after = names.matches(&json!({"revision": 8}), &json!({"revision": 71}), "step 9");
        let exact = names
            .matches(&json!({"revision": 8}), &json!({"revision": 8}), "step 10")
            .unwrap_err();
        let token = names.matches(&json!({"revision": 2}), &json!({"revision": 2}), "step 11");
        let again = names.restored(&entry(10), &entry(73), "step 12");
        let mut other = Names::default();
        let early = other.restored(&entry(7), &entry(6), "step 3").unwrap_err();
        let none = other.restored(&json!([]), &json!([]), "step 4");

        assert_eq!(
            (restored, after, token, again),
            (Ok(()), Ok(()), Ok(()), Ok(()))
        );
        assert_eq!(exact.why, "expected 71, got 8");
        assert_eq!(
            (early.at.as_str(), early.why.as_str()),
            (
                "step 3 entries[0].revision",
                "a restore's entry at 6, which is not past every revision issued, 6"
            )
        );
        assert_eq!(none, Ok(()));
    }

    /// A value has one text, whatever the order of its keys.
    ///
    /// Scenario: an object whose keys came out of order, and a list that holds an object whose
    /// keys came out of order, each given the text that names a standing read.
    ///
    /// Expected behavior:
    /// - the object's text lists its keys sorted: `{"budget": "t", "meter": "money"}`;
    /// - the nested object's keys are sorted too: `{"b": [1, {"c": 3, "d": 2}]}`.
    #[test]
    fn a_value_has_one_text_whatever_the_order_of_its_keys() {
        assert_eq!(
            canonical(&json!({"meter": "money", "budget": "t"})),
            "{\"budget\": \"t\", \"meter\": \"money\"}"
        );
        assert_eq!(
            canonical(&json!({"b": [1, {"d": 2, "c": 3}]})),
            "{\"b\": [1, {\"c\": 3, \"d\": 2}]}"
        );
    }
}
