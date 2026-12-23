// SPDX-License-Identifier: Apache-2.0
//! A production start of the built program, its identity an issuer's: its ready line says its
//! mode and its issuers and no token, and its log, once, each issuer named with no `org`; it takes
//! a call naming any host; and each
//! call is let in by the issuers its settings name, a development token refused and a token of
//! the issuer whose keys cannot be read refused as unavailable. The issuer's keys are read from
//! the address its settings pin, never through a proxy the environment names. Every leaf that
//! speaks to a plane runs against such a start with a profile's credential command (`served`).

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};

use super::missing;
use super::running::Running;

mod served;

/// The issuer the settings trust.
const ISSUER: &str = "https://platform.example/auth";

/// Returns a token in ES256's form naming the issuer `iss`, its key `pl-key-1`, the subject
/// `operator:7` and the audience `munus-dev`, signed by no one: made by the run, so that the source
/// writes no token.
fn token(iss: &str) -> String {
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let header = part(&json!({ "alg": "ES256", "kid": "pl-key-1" }));
    let claims = part(&json!({
        "iss": iss, "sub": "operator:7", "aud": "munus-dev",
        "iat": 1_800_000_000_u64, "exp": 1_800_003_600_u64
    }));
    format!("{header}.{claims}.{}", URL_SAFE_NO_PAD.encode("sig"))
}

/// Writes a settings file of production to `folder`: on `127.0.0.1` at a port the system chooses,
/// a store in `data`, `oidc` trusting `https://platform.example/auth` with its keys at `jwks`, and the owner
/// `pl:operator:7`, a principal its tokens name.
fn settings(folder: &Path, data: &Path, jwks: &str) {
    std::fs::create_dir_all(folder).unwrap();
    let text = format!(
        "mode = \"production\"\nowner = \"pl:operator:7\"\n[listen]\naddress = \"127.0.0.1\"\nport = 0\n[store]\nkind = \"directory\"\ndata = \"{}\"\n[identity]\nkind = \"oidc\"\n[[identity.issuers]]\nissuer = \"https://platform.example/auth\"\njwks = \"{jwks}\"\naudience = \"munus-dev\"\nprefix = \"pl\"\n",
        data.display()
    );
    std::fs::write(folder.join("munus.toml"), text).unwrap();
}

/// A listener on a port of `127.0.0.1` that counts the connections it accepts and answers each
/// with `answer`, or closes it where there is none or where the request is for another target than
/// the one it serves, until it is dropped.
struct Listening {
    /// Its port.
    port: u16,
    /// How many connections it accepted.
    accepted: Arc<AtomicUsize>,
    /// Whether it should stop.
    stop: Arc<AtomicBool>,
    /// Its thread.
    thread: Option<JoinHandle<()>>,
}

impl Listening {
    /// Starts a listener that answers each connection, once its request's head is read, with
    /// `answer`, or closes it at once where `answer` is none.
    fn start(answer: Option<String>) -> Self {
        Self::serving(answer, None)
    }

    /// Starts a listener as [`Listening::start`] does, but that answers only a `GET` of `target`,
    /// a path and its query, where it names one, and closes a connection for any other unanswered.
    fn serving(answer: Option<String>, target: Option<String>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (accepted, stop) = (
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let thread = std::thread::spawn({
            let (accepted, stop) = (Arc::clone(&accepted), Arc::clone(&stop));
            move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let (Ok(stream), Some(answer)) = (stream, answer.as_deref()) else {
                        accepted.fetch_add(1, Ordering::SeqCst);
                        continue;
                    };
                    accepted.fetch_add(1, Ordering::SeqCst);
                    let mut reader = BufReader::new(&stream);
                    let mut asked = String::new();
                    let _read = reader.read_line(&mut asked);
                    let mut line = String::new();
                    while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                        line.clear();
                    }
                    let elsewhere = (target.as_deref())
                        .is_some_and(|target| !asked.starts_with(&format!("GET {target} ")));
                    if elsewhere {
                        continue;
                    }
                    let mut written = &stream;
                    let _sent = write!(
                        written,
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                        answer.len()
                    );
                }
            }
        });
        Self {
            port,
            accepted,
            stop,
            thread: Some(thread),
        }
    }

    /// Returns how many connections it accepted.
    fn accepted(&self) -> usize {
        self.accepted.load(Ordering::SeqCst)
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _woken = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(thread) = self.thread.take() {
            let _joined = thread.join();
        }
    }
}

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
/// issuer and no token, it takes any host, and a call is let in by its issuer alone: a development
/// token lets none in, and its directory keeps none, but an empty `lock`.
///
/// Scenario: the built program started with a settings file of production on `127.0.0.1`, a port
/// the system chooses, a directory store, and `oidc` trusting `https://platform.example/auth`, whose keys are at
/// a port of the loopback where nothing listens. It is asked health naming `munus.example`, then a
/// read of `dev` carrying a development token, a token naming `another-platform`, and one naming
/// `https://platform.example/auth`.
///
/// Expected behavior:
/// - the ready line says the mode `production`, no warning, `identity` from an issuer's token,
///   the issuer as its settings name it, and no token;
/// - health is `200 OK`, saying `munus-mode: production`;
/// - its directory keeps an empty `lock` and no `token`;
/// - the development token is refused `token_refused`, 401, its check `form`;
/// - the other issuer's token is refused `token_refused`, its check `issuer`;
/// - `https://platform.example/auth`'s is refused `keys_unavailable`, 503, naming `https://platform.example/auth`;
/// - the log says once, `issuer.unchecked`, that the issuer of `pl`, named with no `org`, is unheld
///   to `org`, `principal_kind` and `run`.
#[test]
fn a_production_start_lets_a_call_in_by_its_issuers_alone() {
    let data = missing("munus-production");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("munus-production-settings");
    settings(&folder, &data, "http://127.0.0.1:9/auth/jwks.json");
    let issuer = json!({
        "issuer": "https://platform.example/auth",
        "jwks": "http://127.0.0.1:9/auth/jwks.json",
        "audience": "munus-dev",
        "prefix": "pl",
    });
    let running = Running::start_in(&folder, &["--config", "munus.toml"]);

    let ready = running.ready().unwrap();
    assert_eq!(
        (&ready["mode"], ready.get("warning"), ready.get("token")),
        (&json!("production"), None, None)
    );
    assert_eq!(ready["identity"], "named by an issuer's token: oidc");
    assert_eq!(ready["issuers"], json!([issuer]));
    assert_eq!(std::fs::read_to_string(data.join("lock")).unwrap(), "");
    assert!(!data.join("token").exists());
    let kept = "Bearer dev_0123456789abcdef0123456789abcdef".to_owned();

    let path = "/v1/spaces/dev/reads";
    let health = called(&running, "GET", "/livez", "munus.example", "");
    assert_eq!(health.0, "HTTP/1.1 200 OK production");
    let refused = [
        (kept.as_str(), "token_refused", "check", "form"),
        (
            &format!("Bearer {}", token("another-platform")),
            "token_refused",
            "check",
            "issuer",
        ),
        (
            &format!("Bearer {}", token(ISSUER)),
            "keys_unavailable",
            "issuer",
            "https://platform.example/auth",
        ),
    ];
    for (authorization, reason, key, value) in refused {
        let (line, problem) = called(&running, "POST", path, "munus.example", authorization);
        assert_eq!(problem["reason"], reason, "{line}");
        assert_eq!(problem["details"][key], value, "{line}");
    }
    let out = running.out_when(|text| text.contains("\"issuer.unchecked\""));
    let told: Vec<Value> = (out.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["event"] == "issuer.unchecked")
        .collect();
    let unchecked = ["org", "principal_kind", "run"];
    assert_eq!(
        told,
        [
            json!({ "event": "issuer.unchecked", "level": "info", "prefix": "pl", "unchecked": unchecked })
        ],
        "{out}"
    );
}

/// The issuer's keys are read from the address its settings pin, and never through a proxy that
/// the environment's variables name, so that no proxy can serve keys of its own.
///
/// Scenario: a server of an empty key set on `127.0.0.1`, and a listener standing for a proxy; the
/// built program started in production trusting `https://platform.example/auth`, its keys at that server, with
/// `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` each naming the listener. It is asked a read of
/// `dev` carrying a token naming `https://platform.example/auth` and its key `pl-key-1`.
///
/// Expected behavior:
/// - the call is refused `token_refused`, its check `key`: the issuer's set was read, and holds
///   no such key;
/// - the key set's server was reached once, and the listener never.
#[test]
fn an_issuer_s_keys_are_read_through_no_proxy() {
    let keys = Listening::start(Some(r#"{"keys":[]}"#.to_owned()));
    let proxy = Listening::start(None);
    let data = missing("munus-production-proxied");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("munus-production-proxied");
    settings(
        &folder,
        &data,
        &format!("http://127.0.0.1:{}/auth/jwks.json", keys.port),
    );
    let through = format!("http://127.0.0.1:{}", proxy.port);
    let variables = ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"].map(|name| (name, through.as_str()));
    let running = Running::start_with(&folder, &["--config", "munus.toml"], &variables);
    assert!(running.ready().is_some(), "{}", running.err());

    let bearer = format!("Bearer {}", token(ISSUER));
    let (line, problem) = called(
        &running,
        "POST",
        "/v1/spaces/dev/reads",
        "munus.example",
        &bearer,
    );

    assert_eq!(problem["reason"], "token_refused", "{line}");
    assert_eq!(problem["details"]["check"], "key", "{line}");
    assert_eq!((keys.accepted(), proxy.accepted()), (1, 0));
}
