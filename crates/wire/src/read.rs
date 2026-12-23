// SPDX-License-Identifier: Apache-2.0
//! Reading a line: the crate's own objects, in which a key is given once, then the form its `ok` names, then what a known reason carries.

use std::borrow::Cow;
use std::fmt;

use serde::de::{DeserializeSeed, Error as _, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::expect::{Kind, Plain};
use crate::line::{Refused, Success};
use crate::pairing::{answered, check_code, check_details};
use crate::{Outcome, Output, Refusal};

impl<'de> Deserialize<'de> for Output {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let read = Read::Own("an output, which is a JSON object", in_line);
        let Value::Object(line) = read.deserialize(deserializer)? else {
            return Err(D::Error::custom("an output is a JSON object"));
        };
        match line.get("ok") {
            Some(Value::Bool(true)) => success(line).map_err(D::Error::custom),
            Some(Value::Bool(false)) => refused(line).map_err(D::Error::custom),
            Some(_) => Err(D::Error::custom("`ok` is `true` or `false`")),
            None => Err(D::Error::missing_field("ok")),
        }
    }
}

/// Reads the output of a command that did what was asked.
fn success(line: Map<String, Value>) -> Result<Output, String> {
    if line.contains_key("error") || line.contains_key("fix") {
        return Err(
            "an output whose `ok` is `true` carries `result`, and no `error` or `fix`".to_owned(),
        );
    }
    let success: Success<'static> =
        serde_json::from_value(Value::Object(line)).map_err(|error| error.to_string())?;
    let outcome = Outcome::Result {
        args: success.args.into_owned(),
        result: success.result.into_owned(),
    };
    Ok(Output::read(
        success.command.into_owned(),
        outcome,
        success.next_actions.into_owned(),
    ))
}

/// Reads the output of a command that did not do what was asked.
fn refused(line: Map<String, Value>) -> Result<Output, String> {
    if line.contains_key("result") {
        return Err(
            "an output whose `ok` is `false` carries `error` and `fix`, and no `result`".to_owned(),
        );
    }
    let refused: Refused<'static> =
        serde_json::from_value(Value::Object(line)).map_err(|error| error.to_string())?;
    let error = refused.error;
    check_code(error.code, &error.reason)?;
    let answers = answered(&error.reason, error.answers.map(Cow::into_owned))?;
    check_details(&error.reason, &error.details)?;
    let refusal = Refusal::read(
        error.code,
        error.reason.into_owned(),
        answers,
        error.message.into_owned(),
        error.details.into_owned(),
        refused.fix.into_owned(),
    );
    let outcome = Outcome::Refusal {
        args: refused.args.map(Cow::into_owned),
        refusal,
    };
    Ok(Output::read(
        refused.command.into_owned(),
        outcome,
        refused.next_actions.into_owned(),
    ))
}

/// How a value of the line is read before its form is: as it is, or as one of
/// the crate's own objects, in which a key given twice is refused.
#[derive(Clone, Copy)]
enum Read {
    /// A free value, such as `args`, `details` or `result`, in which a key
    /// given twice keeps its last value.
    Free,
    /// One of the crate's own objects, named for what it is, with how the
    /// value of each of its keys is read.
    Own(&'static str, fn(&str) -> Read),
    /// A list of the crate's own objects: the next actions.
    Owns,
}

/// Returns how the value of a key of the line is read.
fn in_line(key: &str) -> Read {
    match key {
        "error" => Read::Own("an error, which is a JSON object", free),
        "next_actions" => Read::Owns,
        _ => Read::Free,
    }
}

/// Reads the value of every key as it is.
fn free(_: &str) -> Read {
    Read::Free
}

impl<'de> DeserializeSeed<'de> for Read {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        match self {
            Self::Free => Value::deserialize(deserializer),
            Self::Own(what, keys) => {
                deserializer.deserialize_any(Plain::new(Own(what, keys), &[Kind::Object]))
            }
            Self::Owns => deserializer.deserialize_any(Plain::new(Owns, &[Kind::List])),
        }
    }
}

/// Reads one of the crate's own objects.
struct Own(&'static str, fn(&str) -> Read);

impl<'de> Visitor<'de> for Own {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(self.0)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(key) = access.next_key::<String>()? {
            if object.contains_key(&key) {
                return Err(A::Error::custom(format!("the key `{key}` is given twice")));
            }
            let value = access.next_value_seed((self.1)(&key))?;
            object.insert(key, value);
        }
        Ok(Value::Object(object))
    }
}

/// Reads the list of next actions.
struct Owns;

impl<'de> Visitor<'de> for Owns {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a list of next actions")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let mut list = Vec::new();
        let next = Read::Own("a next action, which is a JSON object", free);
        while let Some(value) = access.next_element_seed(next)? {
            list.push(value);
        }
        Ok(Value::Array(list))
    }
}
