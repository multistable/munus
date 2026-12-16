// SPDX-License-Identifier: Apache-2.0
//! The binding of JSON-RPC 2.0 (A2A 1.0, §9): a request read from its body, and its answer, always
//! of the status 200 once the request was read, its error in its body: a client of A2A reads none
//! from another status. Every answer at an agent's JSON-RPC URL is `application/json`, and every
//! error a JSON-RPC error of `code`, `message` and `data` alone (§9.1, §9.5), a refusal before the
//! request was read among them, which keeps the status HTTP gives it.

use hyper::{Response, StatusCode};
use serde_json::{Map, Value, json};

use hyper::header::WWW_AUTHENTICATE;

use crate::answer::{JSON, paused, with, written};
use crate::refused::{Kind, Refused};

/// The version of JSON-RPC.
pub(crate) const VERSION: &str = "2.0";

/// A request of JSON-RPC, in its form.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Request {
    /// Its id, as it came, which its answer carries.
    pub(crate) id: Value,
    /// What it calls.
    pub(crate) method: String,
    /// What it names.
    pub(crate) params: Map<String, Value>,
}

/// Returns the request that `bytes` hold.
///
/// # Errors
///
/// The refusal of a body that is no JSON or no request, with the id its answer carries: the body's
/// own, where it gives one of a request's, else `null`.
pub(crate) fn read(bytes: &[u8]) -> Result<Request, (Value, Refused)> {
    let no_request = |id: Value, why| (id, Refused::InvalidRequest(why));
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|said| (Value::Null, Refused::Unparsed(said.to_string())))?;
    let Value::Object(mut request) = value else {
        return Err(no_request(
            Value::Null,
            "it is one object, and A2A takes no batch",
        ));
    };
    let id = match request.remove("id") {
        Some(id) if id.is_string() || id.is_i64() || id.is_u64() || id.is_null() => id,
        Some(_) => {
            return Err(no_request(
                Value::Null,
                "its `id` is a text, a whole number or `null`",
            ));
        }
        None => {
            return Err(no_request(
                Value::Null,
                "it has an `id`, since every operation of A2A is answered",
            ));
        }
    };
    if request.get("jsonrpc").and_then(Value::as_str) != Some(VERSION) {
        return Err(no_request(id, "its `jsonrpc` is `2.0`"));
    }
    let Some(Value::String(method)) = request.remove("method") else {
        return Err(no_request(id, "its `method` is a text"));
    };
    let params = match request.remove("params") {
        Some(Value::Object(params)) => params,
        None => Map::new(),
        Some(_) => return Err(no_request(id, "its `params` are an object")),
    };
    Ok(Request { id, method, params })
}

/// Returns the answer that refuses a call to an agent's JSON-RPC URL before its request was read:
/// the status HTTP gives it, as a call is refused before its body is read, and a body that is a
/// JSON-RPC error with no id, since none was read, its object `code`, `message` and `data` alone
/// (A2A 1.0, §9.5), as `application/json` (§9.1).
pub(crate) fn refused(refused: &Refused) -> Response<String> {
    let error = refused.error();
    let (code, http, _, _) = error.kind.written();
    let body = json!({ "jsonrpc": VERSION, "id": Value::Null, "error": {
        "code": code,
        "message": error.message,
        "data": error.details
    }});
    let mut answer = written(http, JSON, body.to_string());
    if error.kind == Kind::Unauthenticated {
        with(&mut answer, WWW_AUTHENTICATE, "Bearer");
    }
    paused(&mut answer, refused);
    answer
}

/// Returns the answer to the request `id` that carries `came`: its result, or its error.
pub(crate) fn answered(id: &Value, came: Result<Value, Refused>) -> Response<String> {
    let (body, refused) = match came {
        Ok(result) => (
            json!({ "jsonrpc": VERSION, "id": id, "result": result }),
            None,
        ),
        Err(refused) => {
            let error = refused.error();
            let (code, _, _, _) = error.kind.written();
            let body = json!({ "jsonrpc": VERSION, "id": id, "error": {
                "code": code,
                "message": error.message,
                "data": error.details
            }});
            (body, Some(refused))
        }
    };
    let mut answer = written(StatusCode::OK, JSON, body.to_string());
    if let Some(refused) = refused {
        paused(&mut answer, &refused);
    }
    answer
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::read;
    use crate::refused::{Kind, Refused};

    /// A request is read with its id as it came, and what is none is refused, its id kept where it
    /// gave one.
    ///
    /// Scenario: requests whose ids are a text, a number, a negative number and `null`, one with no
    /// `params`; then a body that is no JSON, a list, a request with no id, one whose id is a
    /// fraction, one of another version, one whose method is a number, and one whose params are a
    /// list.
    ///
    /// Expected behavior:
    /// - each of the first is read, its id the one given;
    /// - the body that is no JSON is refused as unparsed, and each other as no request, the last
    ///   three with the id they gave and the others with `null`.
    #[test]
    fn a_request_is_read_with_its_id_and_what_is_none_is_refused() {
        let ids = [json!("a"), json!(7), json!(-7), Value::Null].map(|id| {
            let line = json!({ "jsonrpc": "2.0", "id": id, "method": "GetTask" }).to_string();
            read(line.as_bytes()).map(|request| (request.id == id, request.params.is_empty()))
        });
        let refused = [
            ("{", Value::Null),
            ("[]", Value::Null),
            (r#"{"jsonrpc":"2.0","method":"GetTask"}"#, Value::Null),
            (
                r#"{"jsonrpc":"2.0","id":1.5,"method":"GetTask"}"#,
                Value::Null,
            ),
            (r#"{"jsonrpc":"1.0","id":1,"method":"GetTask"}"#, json!(1)),
            (r#"{"jsonrpc":"2.0","id":"b","method":5}"#, json!("b")),
            (
                r#"{"jsonrpc":"2.0","id":2,"method":"GetTask","params":[]}"#,
                json!(2),
            ),
        ]
        .map(|(line, id)| {
            let came = read(line.as_bytes());
            let Err((given, refused)) = came else {
                panic!("{line} was read as {came:?}");
            };
            assert_eq!(given, id, "{line}");
            refused
        });

        assert_eq!(ids, [const { Ok((true, true)) }; 4]);
        assert!(matches!(refused[0], Refused::Unparsed(_)));
        for refused in &refused[1..] {
            assert_eq!(refused.error().kind, Kind::InvalidRequest, "{refused:?}");
        }
    }
}
