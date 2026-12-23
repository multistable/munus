// SPDX-License-Identifier: Apache-2.0
//! A digest of a value's hashed form, typed by what it is the digest of; the hashed form itself; and the rule on the whole numbers that it, and so a free value, may hold.
//!
//! The hashed form of a value is RFC 8785, the JSON Canonicalization Scheme:
//! no space between tokens, an object's keys in the order of their UTF-16
//! code units, a string escaped as little as JSON allows, and a number as
//! ECMAScript writes a double. A digest is SHA-256 of that form's bytes,
//! written `sha256:` and 64 lower-case hexadecimal digits. Each value is
//! wrapped, before it is hashed, in an object of one key that names what it
//! is, so that an act, a content, a selection and a plan that hold the
//! same JSON never share a digest.

// jscpd:ignore-start: a text typed by a sum it never holds needs the imports that `Unknown<T>` needs
use std::borrow::Cow;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
// jscpd:ignore-end

use crate::Error;

/// The largest whole number that a free value holds as a JSON number: 2^53 − 1, the last that a double holds with every whole number below it.
const LARGEST: u64 = (1 << 53) - 1;

/// The digest of a `T`'s hashed form: `sha256:` and 64 lower-case hexadecimal digits.
///
/// `T` is what it is the digest of: an [`Act`](crate::Act), whose digest an
/// id is bound to (§8.1, step 2; §9, clause 3), a
/// [`Content`](crate::Content), whose digest the guard on repeats compares
/// (§6.7), a [`Selection`](crate::Selection), the seats a send is to,
/// whose digest its entry records (§4.7), a [`Plan`](crate::Plan), the
/// form a plan's digest is made of, which its author's `apply` names (§5), or a
/// [`RestorePlan`](crate::RestorePlan), under `restore_plan`, which `munus restore` makes and
/// compares itself. The kernel compares digests and never makes one; the type keeps an act's
/// from standing where a content's is expected.
///
/// # Examples
///
/// ```
/// use munus_wire::{Content, Digest, Error};
///
/// let digest = Content::new(serde_json::json!("hello")).digest()?;
/// assert!(digest.as_str().starts_with("sha256:"));
/// assert_eq!(Digest::<Content>::new(digest.as_str())?, digest);
/// assert_eq!(Digest::<Content>::new("sha256:AB"), Err(Error::NotADigest));
/// # Ok::<(), Error>(())
/// ```
///
/// An act's digest is no content's:
///
/// ```compile_fail,E0308
/// use munus_wire::{Act, Content, Digest};
///
/// let act: Digest<Act> = Digest::new("sha256:0000000000000000000000000000000000000000000000000000000000000000")?;
/// let content: Digest<Content> = act;
/// # Ok::<(), munus_wire::Error>(())
/// ```
pub struct Digest<T> {
    /// The text, `sha256:` and 64 lower-case hexadecimal digits.
    text: String,
    /// What it is the digest of.
    of: PhantomData<fn() -> T>,
}

impl<T> Digest<T> {
    /// The pattern of a digest, as a schema writes it.
    pub const PATTERN: &'static str = "^sha256:[0-9a-f]{64}$";

    /// Returns the digest, or the [`Error`] that says why the text is not one.
    ///
    /// # Errors
    ///
    /// [`Error::NotADigest`] when the text is not `sha256:` and 64 lower-case hexadecimal digits.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Act, Digest};
    ///
    /// let text = format!("sha256:{}", "0".repeat(64));
    /// assert_eq!(Digest::<Act>::new(&text)?.as_str(), text);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn new(text: &str) -> Result<Self, Error> {
        let digits = text.strip_prefix("sha256:").unwrap_or_default();
        let spelt = digits.len() == 64
            && digits
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if spelt {
            Ok(Self {
                text: text.to_owned(),
                of: PhantomData,
            })
        } else {
            Err(Error::NotADigest)
        }
    }

    /// Returns the text of the digest.
    ///
    /// # Examples
    ///
    /// ```
    /// let digest = munus_wire::Content::new(serde_json::json!(1)).digest()?;
    /// assert_eq!(digest.as_str().len(), 71);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns the digest of `hashed`, a hashed form.
    pub(crate) fn of(hashed: &str) -> Self {
        let sum = hmac_sha256::Hash::hash(hashed.as_bytes());
        let digit = |half: u8| char::from_digit(u32::from(half), 16).unwrap_or('0');
        let digits: String = sum
            .iter()
            .flat_map(|byte| [digit(byte >> 4), digit(byte & 0x0f)])
            .collect();
        let text = format!("sha256:{digits}");
        Self {
            text,
            of: PhantomData,
        }
    }
}

/// Returns the hashed form of `value`, RFC 8785, as text.
///
/// The limit on a whole number is judged here, on the very value that is then
/// written, however it was made, and is never left to the library that writes
/// it: the form writes every number as a double, past the limit two whole
/// numbers may be one double, and two acts that differ would share a digest. A
/// library may take such a number.
///
/// # Errors
///
/// [`Error::NotHashable`] when `value` holds a whole number of 64 bits past
/// ±9007199254740991, which the form cannot write exactly; a value holds a
/// number past 64 bits only as a double.
pub(crate) fn hashed<V: Serialize>(value: &V) -> Result<String, Error> {
    let value = serde_json::to_value(value).map_err(|_| Error::NotHashable)?;
    check_numbers(&value).map_err(|_| Error::NotHashable)?;
    serde_jcs::to_string(&value).map_err(|_| Error::NotHashable)
}

/// Says why `value` cannot travel as a free value of the kernel's words: it
/// holds a whole number of 64 bits past ±9007199254740991 as a JSON number.
pub(crate) fn check_numbers(value: &Value) -> Result<(), String> {
    match value {
        Value::Number(number) => {
            let past = number.as_u64().is_some_and(|whole| whole > LARGEST)
                || number
                    .as_i64()
                    .is_some_and(|whole| whole.unsigned_abs() > LARGEST);
            if past {
                Err(format!(
                    "the number `{number}` is a whole number past ±9007199254740991, which travels as a string"
                ))
            } else {
                Ok(())
            }
        }
        Value::Array(items) => items.iter().try_for_each(check_numbers),
        Value::Object(fields) => fields.values().try_for_each(check_numbers),
        Value::Null | Value::Bool(_) | Value::String(_) => Ok(()),
    }
}

impl<T> Clone for Digest<T> {
    fn clone(&self) -> Self {
        Self {
            text: self.text.clone(),
            of: PhantomData,
        }
    }
}

impl<T> fmt::Debug for Digest<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Digest").field(&self.text).finish()
    }
}

impl<T> fmt::Display for Digest<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl<T> PartialEq for Digest<T> {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl<T> Eq for Digest<T> {}

impl<T> Hash for Digest<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

impl<T> Serialize for Digest<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text)
    }
}

impl<'de, T> Deserialize<'de> for Digest<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = crate::expect::string(deserializer, "a digest")?;
        Self::new(&text).map_err(D::Error::custom)
    }
}

impl<T> JsonSchema for Digest<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Digest")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "string", "pattern": Self::PATTERN })
    }
}
