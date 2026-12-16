// SPDX-License-Identifier: Apache-2.0
//! The binding of HTTP+JSON (A2A 1.0, §11): what an operation names is in its path, its query and
//! its body, and its answer is the result itself, or a status with the error in its body.

use hyper::{Response, StatusCode};
use listen::decoded;
use serde_json::{Map, Value};

use crate::answer::{A2A_JSON, refused, written};
use crate::refused::Refused;

/// How a body's own names are read: `call::json_names`.
pub(crate) type Reading = fn(Map<String, Value>) -> Result<Map<String, Value>, Refused>;

/// Returns what an operation names, as JSON-RPC would give it: each field of `body`, its request,
/// where it has one; each parameter of `query`, a text; and `id`, the task its path names, where it
/// names one, each over what came before it.
///
/// `reading` reads the body's own names, and never the query's.
///
/// # Errors
///
/// [`Refused::Unparsed`] where `body` is no JSON, and [`Refused::InvalidRequest`] where it is no
/// object; and what `reading` refuses.
pub(crate) fn named(
    id: Option<String>,
    query: Option<&str>,
    body: &[u8],
    reading: Reading,
) -> Result<Map<String, Value>, Refused> {
    let mut named = if body.trim_ascii().is_empty() {
        Map::new()
    } else {
        match serde_json::from_slice(body) {
            Ok(Value::Object(request)) => reading(request)?,
            Ok(_) => {
                return Err(Refused::InvalidRequest(
                    "a request of HTTP+JSON is an object",
                ));
            }
            Err(error) => return Err(Refused::Unparsed(error.to_string())),
        }
    };
    let parameters = (query.unwrap_or_default().split('&'))
        .filter_map(|pair| pair.split_once('='))
        .filter_map(|(name, value)| Some((decoded(name)?, Value::from(decoded(value)?))));
    named.extend(parameters.chain(id.map(|id| ("id".to_owned(), Value::from(id)))));
    Ok(named)
}

/// Returns the answer that carries `came`: the result, or the refusal at its status.
pub(crate) fn answered(came: Result<Value, Refused>) -> Response<String> {
    match came {
        Ok(result) => written(StatusCode::OK, A2A_JSON, result.to_string()),
        Err(why) => refused(&why),
    }
}
