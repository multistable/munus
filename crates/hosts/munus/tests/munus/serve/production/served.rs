// SPDX-License-Identifier: Apache-2.0
//! The command line against a served munus: `munus serve` in production on `127.0.0.1`, its
//! identity an issuer of the test's own whose key the run makes, and each leaf that speaks to a
//! plane run as the built program with a profile naming the server and a credential command, as a
//! person runs it. The command runs once for each call, and once more where the server refuses
//! what it printed; what it prints is never in what munus prints, logs or keeps. A line that names
//! no server, or gets no credential it can send, is refused before any call, each with its fix.

use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use client::Retry;
use serde_json::{Value, json};
use wire::{Act, ActName, Content, MadeAs, Reason, Text};

use super::{Listening, settings};
use crate::serve::running::Running;

mod bounded;
mod renewed;
mod unprinted;

/// The issuer the settings trust.
const ISSUER: &str = "https://platform.example/auth";

/// The test's issuer: for the session's key, it counts its runs in `runs` and prints the
/// credential kept in `credential-<n>` on its `n`th run where one is kept there, else the one in
/// `credential`. Its one argument is the folder of the keys.
const ISSUING: &str = "at=\"$1/$MUNUS_KEY\"\necho run >> \"$at/runs\"\nn=$(wc -l < \"$at/runs\")\nn=$((n + 0))\nif [ -f \"$at/credential-$n\" ]; then cat \"$at/credential-$n\"; else cat \"$at/credential\"; fi\n";

/// A directory of the test's own, open to its user alone, removed when dropped.
struct Place(PathBuf);

impl Place {
    /// Makes the directory `served-<name>-<process>` under the test's folder.
    fn made(name: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("served-{name}-{}", std::process::id()));
        let _gone = std::fs::remove_dir_all(&path);
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700).recursive(true);
        for folder in ["", "issuer", "profile/munus", "state"] {
            builder.create(path.join(folder)).unwrap();
        }
        std::fs::write(path.join("issuing.sh"), ISSUING).unwrap();
        Self(path)
    }

    /// Returns its path.
    fn path(&self) -> &Path {
        &self.0
    }

    /// Writes the profile: `server`, where there is one, and the issuer's command as `credential`.
    fn profile(&self, server: Option<&str>) {
        let command = json!([
            "/bin/sh",
            self.0.join("issuing.sh").to_string_lossy(),
            self.0.join("issuer").to_string_lossy()
        ]);
        let server = server.map_or_else(String::new, |url| format!("server = \"{url}\"\n"));
        let text = format!("{server}credential = {command}\n");
        std::fs::write(self.0.join("profile/munus/profile.toml"), text).unwrap();
    }

    /// Keeps `credentials` for `key`: the first printed on the issuer's first run, and so on, the
    /// last on every run after.
    fn issues(&self, key: &str, credentials: &[&str]) {
        let at = self.0.join("issuer").join(key);
        std::fs::create_dir_all(&at).unwrap();
        for (n, credential) in credentials.iter().enumerate() {
            let name = if n + 1 == credentials.len() {
                "credential".to_owned()
            } else {
                format!("credential-{}", n + 1)
            };
            std::fs::write(at.join(name), format!("{credential}\n")).unwrap();
        }
    }

    /// Returns how many times the issuer ran for `key`.
    fn runs(&self, key: &str) -> usize {
        let runs = self.0.join("issuer").join(key).join("runs");
        std::fs::read_to_string(runs).map_or(0, |text| text.lines().count())
    }

    /// Returns the text of every file munus keeps in the state directory, each after its path.
    fn kept(&self) -> String {
        let mut texts: Vec<String> = Vec::new();
        let mut folders = vec![self.0.join("state")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    texts.extend([path.display().to_string(), text]);
                }
            }
        }
        texts.join("\n")
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}

/// What one line printed: its output read as JSON, and both streams as they were written.
struct Printed {
    /// Its one line of output.
    line: Value,
    /// Its standard output and its standard error.
    streams: String,
}

/// Runs the built program with `words` in `place` as the session at `key`, its profile the
/// place's, with `variables` set beside.
fn leaf(place: &Place, key: &str, words: &[&str], variables: &[(&str, &str)]) -> Printed {
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .current_dir(place.path())
        .env_clear()
        .env("MUNUS_STATE_DIR", place.path().join("state"))
        .env("XDG_CONFIG_HOME", place.path().join("profile"))
        .env("MUNUS_KEY", key)
        .envs(variables.iter().copied())
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    let err = String::from_utf8_lossy(&output.stderr);
    let line = serde_json::from_str(out.trim()).unwrap_or_else(|_| panic!("no JSON: {out}{err}"));
    Printed {
        line,
        streams: format!("{out}{err}"),
    }
}

/// An issuer of the test's own: a key the run makes, and the server of its key set.
struct Issuer {
    /// Its key.
    key: EcdsaKeyPair,
    /// The server of its key set.
    keys: Listening,
    /// The path and the query its key set is served at.
    at: String,
}

impl Issuer {
    /// Makes a key, and serves its key set on a port of `127.0.0.1` at `/auth/jwks.json`.
    fn new() -> Self {
        Self::at("/auth/jwks.json")
    }

    /// Makes a key, and serves its key set on a port of `127.0.0.1` at `at`, a path and its query,
    /// alone: a request for any other is closed unanswered.
    fn at(at: &str) -> Self {
        let key = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap();
        let point = key.public_key().as_ref();
        let jwk = json!({
            "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": "served-1",
            "x": URL_SAFE_NO_PAD.encode(&point[1..33]), "y": URL_SAFE_NO_PAD.encode(&point[33..65]),
        });
        let keys = Listening::serving(
            Some(json!({ "keys": [jwk] }).to_string()),
            Some(at.to_owned()),
        );
        let at = at.to_owned();
        Self { key, keys, at }
    }

    /// Returns the URL of its key set.
    fn jwks(&self) -> String {
        format!("http://127.0.0.1:{}{}", self.keys.port, self.at)
    }

    /// Returns a credential it signs for the subject `sub` and the audience `aud`, issued at `at`,
    /// in seconds since the Unix epoch, and valid for an hour.
    fn signed(&self, sub: &str, aud: &str, at: u64) -> String {
        let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let header = part(&json!({ "alg": "ES256", "kid": "served-1", "typ": "JWT" }));
        let claims = part(&json!({
            "iss": ISSUER, "sub": sub, "aud": aud, "iat": at, "exp": at + 3_600
        }));
        let unsigned = format!("{header}.{claims}");
        let signature = self
            .key
            .sign(&SystemRandom::new(), unsigned.as_bytes())
            .unwrap();
        format!("{unsigned}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref()))
    }
}

/// Returns the system's time, in seconds since the Unix epoch.
#[expect(
    clippy::disallowed_methods,
    reason = "the served munus reads a credential's times on the system's clock"
)]
fn now() -> u64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.unwrap().as_secs()
}

/// Starts `munus serve` in production in `place`, trusting `issuer`, its owner `pl:operator:7`,
/// and returns it with its URL.
fn served(place: &Place, issuer: &Issuer) -> (Running, String) {
    let folder = place.path().join("server");
    settings(&folder, &place.path().join("data"), &issuer.jwks());
    let running = Running::start_in(&folder, &["--config", "munus.toml"]);
    assert!(running.ready().is_some(), "{}", running.err());
    let url = format!("http://{}", running.address());
    (running, url)
}

/// Returns the id of the task a receipt's act opened.
fn opened(receipt: &Value) -> String {
    let opened = receipt["result"]["opened"].as_array().cloned();
    let task = (opened.unwrap_or_default().into_iter()).find(|fact| fact["kind"] == "task");
    task.and_then(|fact| fact["fact"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Asserts that none of `credentials` is in `texts`.
fn holds_none(texts: &[&str], credentials: &[&str]) {
    for text in texts {
        for credential in credentials {
            let at = text.find(credential);
            assert!(at.is_none(), "a credential is printed or kept: {text}");
        }
    }
}

/// Every leaf that speaks to a plane runs against a served munus, at the profile's server with the
/// profile's credential, as it does against a development server; the credential command runs
/// once for each call; and no credential it printed is in what munus prints, keeps or logs.
///
/// Scenario: `munus serve` in production trusting an issuer of the test's own; a profile naming
/// its URL and, as `credential`, a command that prints a credential the issuer signed for the
/// session's key: `operator:7`, the space's owner, as `setup`, and `agent:ana` and `agent:bo`. As
/// `setup`, `munus rule agent --eligible any --scope key`; `ana` and `bo` each register; `ana`
/// sends `bo` three messages; `bo` takes the first, pulls it, reports on it and answers it, and
/// takes the second and refuses it; `ana` reads the first and waits on it, cancels the third, and
/// sends again an act kept in her file as a lost answer leaves one; then `munus session`.
///
/// Expected behavior:
/// - every line prints `ok: true`;
/// - the session states no principal, and its file says it is served;
/// - the command ran once for each line that called the server, and not for `session`;
/// - no credential is in any line's output or error, in any file of the state directory, or in
///   the server's output or log.
#[test]
fn every_leaf_that_speaks_to_a_plane_runs_against_a_served_munus() {
    let (place, issuer) = (Place::made("leaves"), Issuer::new());
    let (running, url) = served(&place, &issuer);
    place.profile(Some(&url));
    let credentials: Vec<String> = [
        ("setup", "operator:7"),
        ("ana", "agent:ana"),
        ("bo", "agent:bo"),
    ]
    .iter()
    .map(|(key, sub)| {
        let credential = issuer.signed(sub, "munus-dev", now());
        place.issues(key, &[&credential]);
        credential
    })
    .collect();
    let mut printed = Vec::new();
    let mut run = |key: &str, words: &[&str]| {
        let line = leaf(&place, key, words, &[]);
        printed.push(line.streams);
        line.line
    };

    let mut lines = vec![run(
        "setup",
        &["rule", "agent", "--eligible", "any", "--scope", "key"],
    )];
    lines.extend(["ana", "bo"].map(|key| run(key, &["register", "--role", "agent"])));
    let tasks: Vec<String> = (0..3)
        .map(|n| {
            let sent = run("ana", &["send", "agent/bo", "--text", &format!("note {n}")]);
            let task = opened(&sent);
            lines.push(sent);
            task
        })
        .collect();
    let [first, second, third] = [0, 1, 2].map(|n| tasks[n].as_str());
    for words in [
        vec!["take", first],
        vec!["pull", first],
        vec!["report", first],
        vec!["answer", first, "--text", "done"],
        vec!["take", second],
        vec!["refuse", second, "--reason", "declined"],
    ] {
        lines.push(run("bo", &words));
    }
    lines.push(run("ana", &["read", "task", first]));
    lines.push(run("ana", &["wait", first, "--seconds", "1"]));
    lines.push(run("ana", &["cancel", third]));
    let id = kept_send(&place, &url);
    lines.push(run("ana", &["again", &id]));
    let shown = run("ana", &["session"]);

    for line in lines.iter().chain([&shown]) {
        assert_eq!(line["ok"], true, "{line}");
    }
    assert_eq!(shown["result"]["session"].get("principal"), None, "{shown}");
    let file = std::fs::read_to_string(place.path().join("state/sessions/ana.json")).unwrap();
    assert!(file.contains(r#""reach":"served""#), "{file}");
    let runs = ["setup", "ana", "bo"].map(|key| place.runs(key));
    assert_eq!(runs, [1, 8, 7]);
    let (kept, out, err) = (place.kept(), running.out_once(|_| true), running.err());
    let mut texts: Vec<&str> = printed.iter().map(String::as_str).collect();
    texts.extend([kept.as_str(), out.as_str(), err.as_str()]);
    holds_none(
        &texts,
        &credentials.iter().map(String::as_str).collect::<Vec<_>>(),
    );
}

/// Keeps in `ana`'s file a send to `agent/bo` that was never sent, made for the served munus at
/// `url` with no principal stated, as a lost answer leaves an act, and returns its id.
fn kept_send(place: &Place, url: &str) -> String {
    let id = "0123456789abcdef0123456789abcdef";
    let mut act = Act::new(
        Text::new(id).unwrap(),
        ActName::Send,
        MadeAs::Seat(Text::new("agent/ana").unwrap()),
    );
    act.declared = vec![json!("agent/bo")];
    act.content = Some(Content::new(json!("kept")));
    let server = url.parse().unwrap();
    let retry = Retry::of(&server, None, &Text::new("dev").unwrap(), &act).unwrap();
    let sessions = cli::session::Sessions::of(&place.path().join("state"));
    let mut session = sessions.read("ana").unwrap().unwrap();
    session.unsure.push(cli::session::Kept {
        id: id.to_owned(),
        says: r#"{"args":{"text":"kept","to":"agent/bo"},"leaf":"send"}"#.to_owned(),
        retry,
        start: None,
        again: false,
    });
    sessions.write(&session, &cli::SystemRandom).unwrap();
    id.to_owned()
}

/// A credential the served munus refuses is got again once, and the call made again with the new
/// one; refused again, the call is refused `credential_refused`, naming where it came from. A
/// credential from `MUNUS_TOKEN` is never got again, and the command is not run.
///
/// Scenario: a served munus whose owner declares `agent`, open to any principal. `ana`'s command
/// prints a credential that expired an hour ago, then a valid one; `munus register --role agent` as
/// `ana`, then a send. `bo`'s prints a credential for another audience on every run; `munus
/// register --role agent` as `bo`. `munus register --role agent` as `cy`, `MUNUS_TOKEN` set to a
/// credential for another audience.
///
/// Expected behavior:
/// - `ana`'s start takes its seat, and the command ran twice; her send ran it once more;
/// - `bo`'s is refused `credential_refused`, its source the command's program, `/bin/sh`, with
///   the registry's fix; the command ran twice, and no session is kept at `bo`;
/// - `cy`'s is refused `credential_refused`, its source `MUNUS_TOKEN`, and `cy`'s command never
///   ran;
/// - no credential is in any line's output or error.
#[test]
fn a_credential_the_server_refuses_is_got_again_once() {
    let (place, issuer) = (Place::made("refused"), Issuer::new());
    let (_running, url) = served(&place, &issuer);
    place.profile(Some(&url));
    let owner = issuer.signed("operator:7", "munus-dev", now());
    let expired = issuer.signed("agent:ana", "munus-dev", now() - 7_200);
    let valid = issuer.signed("agent:ana", "munus-dev", now());
    let other = issuer.signed("agent:bo", "another-plane", now());
    place.issues("setup", &[&owner]);
    place.issues("ana", &[&expired, &valid]);
    place.issues("bo", &[&other]);
    let ruled = leaf(
        &place,
        "setup",
        &["rule", "agent", "--eligible", "any", "--scope", "key"],
        &[],
    );

    let started = leaf(&place, "ana", &["register", "--role", "agent"], &[]);
    let after = place.runs("ana");
    let sent = leaf(&place, "ana", &["send", "agent/ana", "--text", "self"], &[]);
    let refused = leaf(&place, "bo", &["register", "--role", "agent"], &[]);
    let none = leaf(&place, "bo", &["session"], &[]);
    let variable = leaf(
        &place,
        "cy",
        &["register", "--role", "agent"],
        &[("MUNUS_TOKEN", &other)],
    );

    assert_eq!(ruled.line["ok"], true, "{}", ruled.line);
    assert_eq!(
        started.line["result"]["register"]["seat"], "agent/ana",
        "{}",
        started.line
    );
    assert_eq!((after, place.runs("ana")), (2, 3), "{}", sent.line);
    assert_eq!(
        refused.line["error"]["reason"], "credential_refused",
        "{}",
        refused.line
    );
    assert_eq!(refused.line["error"]["details"]["source"], "/bin/sh");
    assert_eq!(refused.line["fix"], Reason::CredentialRefused.fix());
    assert_eq!(place.runs("bo"), 2);
    assert_eq!(none.line["error"]["reason"], "no_session", "{}", none.line);
    assert_eq!(
        variable.line["error"]["reason"], "credential_refused",
        "{}",
        variable.line
    );
    assert_eq!(variable.line["error"]["details"]["source"], "MUNUS_TOKEN");
    assert_eq!(place.runs("cy"), 0);
    let texts =
        [&ruled, &started, &sent, &refused, &variable].map(|printed| printed.streams.as_str());
    holds_none(&texts, &[&owner, &expired, &valid, &other]);
}

/// A line that names no server, or gets no credential it can send, is refused before any call,
/// each in the registry's form with its fix, and never with what the command printed.
///
/// Scenario: no server running. `munus register --role agent` with no profile; with a profile
/// naming a server and no credential; then with a credential command that exits with the status 3,
/// one that prints nothing, and one that prints a text the run makes twice, on two lines; and with
/// `MUNUS_TOKEN` set to that text and a word after it, a space between.
///
/// Expected behavior:
/// - `no_server`, then `no_credential`, each with its fix;
/// - `credential_unusable` for each of the next three, its source `/bin/sh`, saying the status 3,
///   that it printed nothing, and that it printed more than one line; then for `MUNUS_TOKEN`;
/// - the text the command printed, or `MUNUS_TOKEN` held, is in no output.
#[test]
fn a_line_with_no_server_or_no_credential_is_refused_with_its_fix() {
    let place = Place::made("unreached");
    let profile = place.path().join("profile/munus/profile.toml");
    let planted = format!("planted{}", std::process::id());
    let register = |variables: &[(&str, &str)]| {
        leaf(&place, "ana", &["register", "--role", "agent"], variables)
    };
    let commands = [
        r#"["/bin/sh", "-c", "exit 3"]"#.to_owned(),
        r#"["/bin/sh", "-c", ":"]"#.to_owned(),
        format!(r#"["/bin/sh", "-c", "echo {planted}; echo {planted}"]"#),
    ];

    let unnamed = register(&[]);
    std::fs::write(&profile, "server = \"http://127.0.0.1:1\"\n").unwrap();
    let uncredentialed = register(&[]);
    let unusable: Vec<Printed> = (commands.iter())
        .map(|command| {
            let text = format!("server = \"http://127.0.0.1:1\"\ncredential = {command}\n");
            std::fs::write(&profile, text).unwrap();
            register(&[])
        })
        .collect();
    let spaced = register(&[("MUNUS_TOKEN", &format!("{planted} more"))]);

    for (printed, reason) in [
        (&unnamed, Reason::NoServer),
        (&uncredentialed, Reason::NoCredential),
    ] {
        assert_eq!(
            printed.line["error"]["reason"],
            reason.name(),
            "{}",
            printed.line
        );
        assert_eq!(printed.line["fix"], reason.fix());
    }
    for (printed, said) in unusable
        .iter()
        .zip(["status 3", "nothing", "more than one line"])
    {
        let error = &printed.line["error"];
        assert_eq!(error["reason"], "credential_unusable", "{}", printed.line);
        assert_eq!(error["details"]["source"], "/bin/sh");
        let why = error["details"]["why"].as_str().unwrap_or_default();
        assert!(why.contains(said), "{why}");
    }
    assert_eq!(
        spaced.line["error"]["reason"], "credential_unusable",
        "{}",
        spaced.line
    );
    assert_eq!(
        spaced.line["error"]["details"]["source"], "MUNUS_TOKEN",
        "{}",
        spaced.line
    );
    let mut printed: Vec<&str> = unusable
        .iter()
        .map(|printed| printed.streams.as_str())
        .collect();
    printed.push(spaced.streams.as_str());
    holds_none(&printed, &[&planted]);
}
