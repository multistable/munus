// SPDX-License-Identifier: Apache-2.0
//! The binding of HTTP+JSON (A2A 1.0, §11): what an operation names is in its path and its query,
//! and its answer is the result itself, or a status with the error in its body.

use hyper::{Response, StatusCode};
use listen::decoded;
use serde_json::{Map, Value};

use crate::answer::{A2A_JSON, refused, written};
use crate::refused::Refused;

/// Returns what an operation names, as JSON-RPC would give it: `id`, the task its path names, where
/// it names one, and each parameter of `query`, a text.
pub(crate) fn named(id: Option<String>, query: Option<&str>) -> Map<String, Value> {
    let parameters = (query.unwrap_or_default().split('&'))
        .filter_map(|pair| pair.split_once('='))
        .filter_map(|(name, value)| Some((decoded(name)?, Value::from(decoded(value)?))));
    parameters
        .chain(id.map(|id| ("id".to_owned(), Value::from(id))))
        .collect()
}

/// Returns the answer that carries `came`: the result, or the refusal at its status.
pub(crate) fn answered(came: Result<Value, Refused>) -> Response<String> {
    match came {
        Ok(result) => written(StatusCode::OK, A2A_JSON, result.to_string()),
        Err(why) => refused(&why),
    }
}
