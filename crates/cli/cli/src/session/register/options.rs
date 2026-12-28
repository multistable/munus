// SPDX-License-Identifier: Apache-2.0
//! The options by which a leaf reaches a running server as a start does: each declared once, for
//! every leaf that takes them.

use serde_json::{Map, Value, json};

use crate::bound::{ARGUMENT, DIRECTORY};
use crate::serve::{PORT, SPACE};

/// Returns the schemas of the options by which a leaf reaches a running server as a start does:
/// `--data`, a development server's data directory, whose token each call reads, with `--port`;
/// `--port` alone, for one with none; or `--server`, a served munus's URL; and `--space`, with its
/// default.
pub(crate) fn reaching() -> Map<String, Value> {
    let options = json!({
        "data": {
            "description": "The data directory of a development server, a `munus serve` on this machine, whose token each call reads; never the token itself. Not with `--server`.",
            "type": "string",
            "minLength": 1,
            "maxLength": DIRECTORY
        },
        "server": {
            "description": "The URL of a served munus, `https://<host>[:<port>]`, or `http://<host>[:<port>]` on this machine or a private network, whose credential the profile names: by default `MUNUS_SERVER`, else the profile's `server`. Not with `--data` or `--port`.",
            "type": "string",
            "minLength": 1,
            "maxLength": ARGUMENT
        },
        "port": {
            "description": "A development server's port on `127.0.0.1`: with `--data` where it has a data directory; alone, it names the server with none at that port, whatever `MUNUS_SERVER` or the profile names. Not with `--server`.",
            "type": "integer",
            "minimum": 1,
            "maximum": u16::MAX,
            "default": PORT
        },
        "space": {
            "description": "The space the server serves: by default `MUNUS_SPACE`, else the profile's `space`, else `dev`.",
            "type": "string",
            "minLength": 1,
            "maxLength": ARGUMENT,
            "default": SPACE
        }
    });
    options.as_object().cloned().unwrap_or_default()
}
