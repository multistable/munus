// SPDX-License-Identifier: Apache-2.0
//! A fact's content, which the plane never interprets.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::Error;
use crate::ledger::digest::{self, Digest, check_numbers};

/// The content of a fact: any JSON value, which the plane never interprets (§1.2).
///
/// It travels apart from the envelope, so that `redact` can remove it and
/// leave the entry (§7), and the act's digest covers it through the
/// content's own digest. A whole number of 64 bits in it lies within
/// ±9007199254740991: a number of 64 bits travels as a string, and the reader
/// refuses one past that as a JSON number. The reader reads a whole number
/// past 64 bits as the nearest double, as it reads any number past a double's
/// precision, so two that one double holds are one content, with one digest.
///
/// # Examples
///
/// ```
/// use munus_wire::Content;
/// use serde_json::json;
///
/// let content = Content::new(json!({ "b": 2, "a": [1.50, "€"] }));
/// assert_eq!(content.hashed()?, r#"{"content":{"a":[1.5,"€"],"b":2}}"#);
/// assert_eq!(content.digest()?, Content::new(json!({ "a": [1.5, "€"], "b": 2 })).digest()?);
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Content(Value);

/// What a content's digest is taken of: the content under the one key `content`.
#[derive(Serialize)]
struct Wrapped<'a> {
    /// The content.
    content: &'a Value,
}

impl Content {
    /// Returns the content that holds `value`.
    ///
    /// # Examples
    ///
    /// ```
    /// let content = munus_wire::Content::new(serde_json::json!("A quote, please."));
    /// assert_eq!(content.value(), "A quote, please.");
    /// ```
    #[must_use]
    pub const fn new(value: Value) -> Self {
        Self(value)
    }

    /// Returns the content that holds `value`, as the wire's reader reads a content: one that holds
    /// a whole number of 64 bits past ±9007199254740991 as a JSON number is refused, in the
    /// reader's own words, which name that number. A door that makes a content of what it read in
    /// another form reads it here, before any digest is taken of it.
    ///
    /// # Errors
    ///
    /// What the reader says of `value`, where it holds a whole number of 64 bits past
    /// ±9007199254740991 as a JSON number.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::Content;
    /// use serde_json::json;
    ///
    /// assert_eq!(Content::read(json!([9_007_199_254_740_991_u64])), Ok(Content::new(json!([9_007_199_254_740_991_u64]))));
    /// let said = "the number `-9007199254740992` is a whole number past ±9007199254740991, which travels as a string";
    /// assert_eq!(Content::read(json!({ "count": -9_007_199_254_740_992_i64 })), Err(said.to_owned()));
    /// assert_eq!(serde_json::from_value::<Content>(json!(-9_007_199_254_740_992_i64)).map_err(|error| error.to_string()), Err(said.to_owned()));
    /// ```
    pub fn read(value: Value) -> Result<Self, String> {
        check_numbers(&value)?;
        Ok(Self(value))
    }

    /// Returns the value the content holds.
    ///
    /// # Examples
    ///
    /// ```
    /// let content = munus_wire::Content::new(serde_json::json!([1]));
    /// assert_eq!(content.value(), &serde_json::json!([1]));
    /// ```
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.0
    }

    /// Returns the content's hashed form: `{"content":` and the value, in the form of RFC 8785, then `}`.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] when the value holds a whole number of 64 bits past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// let content = munus_wire::Content::new(serde_json::json!(1e21));
    /// assert_eq!(content.hashed()?, r#"{"content":1e+21}"#);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn hashed(&self) -> Result<String, Error> {
        digest::hashed(&Wrapped { content: &self.0 })
    }

    /// Returns the content's digest, which the guard on repeats compares (§6.7).
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] when the value holds a whole number of 64 bits past ±9007199254740991.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Content, Error};
    ///
    /// assert!(Content::new(serde_json::json!(9_007_199_254_740_991_u64)).digest().is_ok());
    /// assert_eq!(Content::new(serde_json::json!(9_007_199_254_740_992_u64)).digest(), Err(Error::NotHashable));
    /// ```
    pub fn digest(&self) -> Result<Digest<Self>, Error> {
        self.hashed().map(|hashed| Digest::of(&hashed))
    }
}

impl<'de> Deserialize<'de> for Content {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read(Value::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl JsonSchema for Content {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Content")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "description": "A fact's content: any JSON value, which the plane never interprets." })
    }
}
