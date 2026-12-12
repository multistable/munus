// SPDX-License-Identifier: Apache-2.0
//! A production start of the built program, its identity an issuer's: its ready line says its
//! mode and its issuers and no token; it takes a call naming any host; and each
//! call is let in by the issuers its settings name, a development token refused and a token of
//! the issuer whose keys cannot be read refused as unavailable.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::missing;
use super::running::Running;

/// A token in ES256's form naming `reveal-platform`, its key `cs-key-1`, signed by no one.
const PLATFORM: &str = "eyJhbGciOiJFUzI1NiIsImtpZCI6ImNzLWtleS0xIn0.eyJpc3MiOiJyZXZlYWwtcGxhdGZvcm0iLCJzdWIiOiJvcGVyYXRvcjo3IiwiYXVkIjoibXVudXMtZGV2IiwiaWF0IjoxODAwMDAwMDAwLCJleHAiOjE4MDAwMDM2MDB9.c2ln";

/// The same, naming `another-platform`, which the settings do not.
const ANOTHER: &str = "eyJhbGciOiJFUzI1NiIsImtpZCI6ImNzLWtleS0xIn0.eyJpc3MiOiJhbm90aGVyLXBsYXRmb3JtIiwic3ViIjoib3BlcmF0b3I6NyIsImF1ZCI6Im11bnVzLWRldiIsImlhdCI6MTgwMDAwMDAwMCwiZXhwIjoxODAwMDAzNjAwfQ.c2ln";

/// Returns the status line and the body of a call on `path` at `running`, naming `host` and
/// carrying `authorization`.
fn called(
    running: &Running,
    method: &str,
    path: &str,
    host: &str,
    authorization: &str,
) -> (String, Value) {
    let mut stream = TcpStream::connect(running.address()).unwrap();
    let body = r#"{"what":{"space":{}}}"#;
    let head = format!(
        "{method} {path} HTTP/1.1\r\nhost: {host}\r\nauthorization: {authorization}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let line = answer.lines().next().unwrap_or_default().to_owned();
    let mode = answer
        .lines()
        .find_map(|header| header.strip_prefix("munus-mode: "))
        .unwrap_or_default()
        .to_owned();
    let problem = answer
        .split_once("\r\n\r\n")
        .and_then(|(_, body)| serde_json::from_str(body).ok())
        .unwrap_or(Value::Null);
    (format!("{line} {mode}"), problem)
}

/// A production start whose identity is `oidc` serves: its ready line says its mode and its
/// issuer and no token, it takes any host, and a call is let in by its issuer alone: the token its
/// directory keeps, as the lock of the starts on it, lets none in.
///
/// Scenario: the built program started with a settings file of production on `127.0.0.1`, a port
/// the system chooses, a directory store, and `oidc` trusting `reveal-platform`, whose keys are at
/// a port of the loopback where nothing listens. It is asked health naming `munus.example`, then a
/// read of `dev` carrying the token its directory keeps, a token naming `another-platform`, and one
/// naming `reveal-platform`.
///
/// Expected behavior:
/// - the ready line says the mode `production`, no warning, `identity` from an issuer's token,
///   the issuer as its settings name it, and no token;
/// - health is `200 OK`, saying `munus-mode: production`;
/// - the token its directory keeps is refused `token_refused`, 401, its check `form`;
/// - the other issuer's token is refused `token_refused`, its check `issuer`;
/// - `reveal-platform`'s is refused `keys_unavailable`, 503, naming `reveal-platform`.
#[test]
fn a_production_start_lets_a_call_in_by_its_issuers_alone() {
    let data = missing("munus-production");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("munus-production-settings");
    std::fs::create_dir_all(&folder).unwrap();
    let issuer = json!({
        "issuer": "reveal-platform",
        "jwks": "http://127.0.0.1:9/auth/jwks.json",
        "audience": "munus-dev",
        "prefix": "cs",
    });
    let settings = format!(
        "mode = \"production\"\n[listen]\naddress = \"127.0.0.1\"\nport = 0\n[store]\nkind = \"directory\"\ndata = \"{}\"\n[identity]\nkind = \"oidc\"\n[[identity.issuers]]\nissuer = \"reveal-platform\"\njwks = \"http://127.0.0.1:9/auth/jwks.json\"\naudience = \"munus-dev\"\nprefix = \"cs\"\n",
        data.display()
    );
    std::fs::write(folder.join("munus.toml"), settings).unwrap();
    let running = Running::start_in(&folder, &["--config", "munus.toml"]);

    let ready = running.ready().unwrap();
    assert_eq!(
        (&ready["mode"], ready.get("warning"), ready.get("token")),
        (&json!("production"), None, None)
    );
    assert_eq!(ready["identity"], "named by an issuer's token: oidc");
    assert_eq!(ready["issuers"], json!([issuer]));
    let kept = std::fs::read_to_string(data.join("token")).unwrap();
    let kept = format!("Bearer {}", kept.trim_end());

    let path = "/v1/spaces/dev/reads";
    let health = called(&running, "GET", "/livez", "munus.example", "");
    assert_eq!(health.0, "HTTP/1.1 200 OK production");
    let refused = [
        (kept.as_str(), "token_refused", "check", "form"),
        (
            &format!("Bearer {ANOTHER}"),
            "token_refused",
            "check",
            "issuer",
        ),
        (
            &format!("Bearer {PLATFORM}"),
            "keys_unavailable",
            "issuer",
            "reveal-platform",
        ),
    ];
    for (authorization, reason, key, value) in refused {
        let (line, problem) = called(&running, "POST", path, "munus.example", authorization);
        assert_eq!(problem["reason"], reason, "{line}");
        assert_eq!(problem["details"][key], value, "{line}");
    }
}
