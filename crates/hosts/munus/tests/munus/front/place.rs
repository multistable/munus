// SPDX-License-Identifier: Apache-2.0
//! A place of `munus front`'s tests: munus served from a folder of the test's own, its senders,
//! a running front, and the waits a test makes on them.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use client::Client;
use serde_json::{Value, json};
use wire::{MadeAs, Read, Seen, Text, Thing, Waited};

use super::agent::{Agent, Binding, Ids};
use crate::serve::running::{RULE, Running, Stream, act, dev, registration};

/// The agent's credential, which the operator keeps in a file.
pub const AGENT_TOKEN: &str = "agent-secret-0123456789";

/// The longest a test waits for the front to carry a task.
pub const CARRIED: Duration = Duration::from_secs(20);

/// A place of the test's own: munus served from its `data`, the sessions in its `state`, the
/// agent's credential in `agent.token`, the front's state in `front.state`.
pub struct Place {
    /// Its path.
    path: PathBuf,
    /// The server.
    pub running: Running,
}

impl Place {
    /// Makes the place `front-<name>-<process>`, serves munus there, declares `agent`, and
    /// registers `ana` and `cy` as senders.
    pub fn made(name: &str) -> Self {
        use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("front-{name}-{}", std::process::id()));
        let _gone = std::fs::remove_dir_all(&path);
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .unwrap();
        std::fs::write(path.join("agent.token"), format!("{AGENT_TOKEN}\n")).unwrap();
        std::fs::set_permissions(
            path.join("agent.token"),
            std::fs::Permissions::from_mode(0o600),
        )
        .unwrap();
        let data = path.join("data");
        let words = [
            "--data",
            data.to_str().unwrap(),
            "--port",
            "0",
            "--space",
            "dev",
            "--owner",
            "owner",
        ];
        let running = Running::start_in(&path, &words);
        running.client("owner").act(&dev(), &act(RULE)).unwrap();
        for who in ["ana", "cy"] {
            running.client(who).act(&dev(), &registration(who)).unwrap();
        }
        Self { path, running }
    }

    /// Stops the server as a crash would, and starts it again on the same port and data, once
    /// `away` has passed: a restart, or a rollout.
    pub fn restarted(&mut self, away: Duration) {
        let port = self.port();
        self.running.killed();
        let (_pace, paced) = channel::<()>();
        let _paused = paced.recv_timeout(away);
        let data = self.path.join("data");
        let words = [
            "--data",
            data.to_str().unwrap(),
            "--port",
            &port,
            "--space",
            "dev",
            "--owner",
            "owner",
        ];
        self.running = Running::start_in(&self.path, &words);
        self.running.ready().unwrap();
    }

    /// The server's port.
    pub fn port(&self) -> String {
        self.running.address().port().to_string()
    }

    /// Starts `munus front` for `agent` at the seat `agent/bo`, with `more` words.
    pub fn front(&self, agent: &Agent, more: &[&str]) -> Front {
        self.front_at(agent, more, self.port())
    }

    /// Starts `munus front` for `agent` at the seat `agent/bo`, its state kept at `state`.
    pub fn front_keeping(&self, agent: &Agent, state: &str) -> Front {
        let mut words = Self::line(agent, self.port());
        words.pop();
        words.extend([state, "--agent-token", "agent.token"].map(str::to_owned));
        self.spawned(&words)
    }

    /// Starts `munus front` for `agent` at the seat `agent/<key>`.
    pub fn front_keyed(&self, agent: &Agent, key: &str) -> Front {
        let mut words = Self::line(agent, self.port());
        for word in words.iter_mut().filter(|word| *word == "bo") {
            key.clone_into(word);
        }
        words.extend(["--agent-token", "agent.token"].map(str::to_owned));
        self.spawned(&words)
    }

    /// Starts `munus front` for `agent` at the seat `agent/bo`, naming no `--agent-token`.
    pub fn front_without_token(&self, agent: &Agent) -> Front {
        self.spawned(&Self::line(agent, self.port()))
    }

    /// Starts `munus front` for `agent` at the seat `agent/bo`, with `more` words, calling munus
    /// at the port `port`: munus's own, or one between.
    pub fn front_at(&self, agent: &Agent, more: &[&str], port: String) -> Front {
        let mut words = Self::line(agent, port);
        if !more.contains(&"--agent-token") {
            words.extend(["--agent-token".to_owned(), "agent.token".to_owned()]);
        }
        words.extend(more.iter().map(|word| (*word).to_owned()));
        self.spawned(&words)
    }

    /// The words of `munus front` for `agent` at the seat `agent/bo`, calling munus at `port`.
    fn line(agent: &Agent, port: String) -> Vec<String> {
        vec![
            "front".to_owned(),
            agent.card(),
            "--role".to_owned(),
            "agent".to_owned(),
            "--data".to_owned(),
            "data".to_owned(),
            "--port".to_owned(),
            port,
            "--key".to_owned(),
            "bo".to_owned(),
            "--state".to_owned(),
            "front.state".to_owned(),
        ]
    }

    /// Starts `munus front` for `agent` at the seat `agent/bo` by `program`, which reads the words
    /// of its line in the variable `line`, one a line.
    pub fn front_by(&self, mut program: Command, line: &str, agent: &Agent) -> Front {
        let mut words = Self::line(agent, self.port());
        words.extend(["--agent-token", "agent.token"].map(str::to_owned));
        program.env_clear().env(line, words.join("\n"));
        self.run(program)
    }

    /// Runs the program with `words` in the place.
    fn spawned(&self, words: &[String]) -> Front {
        let mut program = Command::new(env!("CARGO_BIN_EXE_munus"));
        program.args(words).env_clear();
        self.run(program)
    }

    /// Runs `program` in the place, its sessions kept in its `state`.
    fn run(&self, mut program: Command) -> Front {
        let mut child = program
            .current_dir(&self.path)
            .env("MUNUS_STATE_DIR", self.path.join("state"))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let out = Stream::read(child.stdout.take().unwrap());
        let err = Stream::read(child.stderr.take().unwrap());
        Front { child, out, err }
    }

    /// `who` sends `content` to `agent/bo`, under the act's id `id`, with `more` declared after
    /// the seat; returns the task it opened, none where it joined one.
    pub fn send(&self, who: &str, id: &str, content: &Value, more: &[Value]) -> String {
        self.send_to("agent/bo", (who, id), content, more)
    }

    /// `who` sends `content` to the seat `to`, under the act's id `id`, as [`Place::send`] does.
    pub fn send_to(
        &self,
        to: &str,
        (who, id): (&str, &str),
        content: &Value,
        more: &[Value],
    ) -> String {
        let mut declared = vec![json!(to)];
        declared.extend(more.iter().cloned());
        let line = json!({ "id": id, "act": "send", "as": { "seat": format!("agent/{who}") }, "declared": declared, "content": content });
        let receipt = self
            .running
            .client(who)
            .act(&dev(), &act(&line.to_string()))
            .unwrap();
        let task = receipt
            .opened
            .iter()
            .find(|fact| serde_json::to_value(&fact.kind).unwrap() == "task");
        task.map_or_default(|fact| fact.fact.as_str().to_owned())
    }

    /// `who`'s client, which waits long.
    pub fn client(&self, who: &str) -> Client {
        self.running.client(who).deadline(Duration::from_secs(40))
    }

    /// Waits as `who` until `task` has ended, and returns how, with the answer's text; `null`
    /// where it did not end within 45 seconds.
    pub fn ended(&self, who: &str, task: &str) -> (Value, Option<Value>) {
        let client = self.client(who);
        let read = Read::new(
            MadeAs::Seat(seat(who)),
            Thing::Task(Text::new(task).unwrap()),
        );
        for _ in 0..3 {
            let waited = client.wait(&dev(), &read, 15).unwrap();
            if let Waited::Ended(seen) = waited {
                let seen = serde_json::to_value(&seen[0]).unwrap()["task"].clone();
                let answer = seen["answer"].as_str().map(|id| self.said(who, id));
                return (seen, answer);
            }
        }
        (Value::Null, None)
    }

    /// Waits as `who` until `task` has ended, and returns how, as `refused failed`, with the words
    /// of the last message that joined it, `null` where none did, and the task.
    pub fn refused(&self, who: &str, task: &str) -> (String, Value, Value) {
        let (ended, _) = self.ended(who, task);
        let word = |field: &str| ended[field].as_str().unwrap_or_default().to_owned();
        let last = (ended["joined_messages"].as_array()).and_then(|joined| joined.last()?.as_str());
        let words = last.map_or(Value::Null, |id| self.said(who, id));
        let how = format!("{} {}", word("ending"), word("detail"));
        (how, words, ended)
    }

    /// Makes the act `name` as `who`, at its seat, under the act's id `id`, with `declared`.
    pub fn acted(&self, who: &str, (name, id): (&str, &str), declared: &Value) {
        let line = json!({ "id": id, "act": name, "as": { "seat": format!("agent/{who}") }, "declared": [declared] });
        (self.running.client(who))
            .act(&dev(), &act(&line.to_string()))
            .unwrap();
    }

    /// Waits until `task`, as `who` reads it, is at `position`; returns whether it came.
    pub fn reads(&self, who: &str, task: &str, position: &str) -> bool {
        eventually(CARRIED, || self.task(who, task)["position"] == position)
    }

    /// The registration `bo`'s session is kept under.
    pub fn registration(&self) -> String {
        let mut each = vec![self.at("state")];
        while let Some(at) = each.pop() {
            for entry in std::fs::read_dir(&at).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    each.push(path);
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                let kept: Value = serde_json::from_str(&text).unwrap_or_default();
                if let Some(hold) = kept["hold"].as_str() {
                    return hold.to_owned();
                }
            }
        }
        panic!("no session is kept")
    }

    /// What each message that joined `task` says, in order, as `who` reads them.
    pub fn joined(&self, who: &str, task: &str) -> Vec<Value> {
        let joined = self.task(who, task)["joined_messages"].clone();
        (joined.as_array().into_iter().flatten())
            .map(|id| self.said(who, id.as_str().unwrap()))
            .collect()
    }

    /// What the front's state file says, empty where there is none.
    pub fn kept(&self) -> String {
        std::fs::read_to_string(self.at("front.state")).unwrap_or_default()
    }

    /// Returns what the message `id` says, as `who` reads it.
    pub fn said(&self, who: &str, id: &str) -> Value {
        let read = Read::new(
            MadeAs::Seat(seat(who)),
            Thing::Message(Text::new(id).unwrap()),
        );
        let seen = self.running.client(who).read(&dev(), &read).unwrap();
        let Seen::Message(message) = seen else {
            panic!("{id} is no message: {seen:?}")
        };
        message
            .text
            .map_or(Value::Null, |text| text.value().clone())
    }

    /// Returns `task` as `who` reads it.
    pub fn task(&self, who: &str, task: &str) -> Value {
        let read = Read::new(
            MadeAs::Seat(seat(who)),
            Thing::Task(Text::new(task).unwrap()),
        );
        let seen = self.running.client(who).read(&dev(), &read).unwrap();
        serde_json::to_value(&seen).unwrap()["task"].clone()
    }

    /// Every file under the place, but the store's, as text.
    pub fn files(&self) -> String {
        let mut text = String::new();
        let mut each = vec![self.path.clone()];
        while let Some(at) = each.pop() {
            for entry in std::fs::read_dir(&at).unwrap().flatten() {
                let path = entry.path();
                if path.ends_with("data") || path.ends_with("agent.token") {
                    continue;
                }
                if path.is_dir() {
                    each.push(path);
                } else {
                    text.push_str(&String::from_utf8_lossy(
                        &std::fs::read(&path).unwrap_or_default(),
                    ));
                }
            }
        }
        text
    }

    /// The path of `name` in the place.
    pub fn at(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.path);
    }
}

/// Runs `scenario` against an agent over each binding, both at once, each in a place of its own
/// named after `name`: what the front does is the same over both.
pub fn on_both(name: &str, scenario: impl Fn(&Place, &Agent) + Sync) {
    on_both_keeping(Ids::Forgotten, name, scenario);
}

/// Runs `scenario` as [`on_both`] does, each agent keeping message ids as `keeps` says.
pub fn on_both_keeping(keeps: Ids, name: &str, scenario: impl Fn(&Place, &Agent) + Sync) {
    std::thread::scope(|scope| {
        for binding in Binding::BOTH {
            let scenario = &scenario;
            scope.spawn(move || {
                let folder = binding.path().trim_start_matches('/');
                let place = Place::made(&format!("{name}-{folder}"));
                scenario(&place, &Agent::speaking(binding, keeps));
            });
        }
    });
}

/// A running `munus front`, killed when dropped.
pub struct Front {
    /// Its process.
    pub child: Child,
    /// Its standard output.
    pub out: Stream,
    /// Its standard error.
    pub err: Stream,
}

impl Front {
    /// Returns its `front.ready` line, waiting for it.
    pub fn ready(&self) -> Value {
        self.out.until_quiet(|text| text.contains('\n'), CARRIED);
        let text = self.out.text();
        let line: Value = serde_json::from_str(text.lines().next().unwrap_or_default())
            .unwrap_or_else(|_| panic!("no line: {text} {}", self.err.text()));
        line
    }

    /// Everything it wrote to either stream.
    pub fn written(&self) -> String {
        format!("{}{}", self.out.text(), self.err.text())
    }

    /// Returns how it ended, looking every 50 ms for `within`, its streams read to their end; none
    /// where it runs still.
    pub fn exited(&mut self, within: Duration) -> Option<std::process::ExitStatus> {
        let (_pace, paced) = channel::<()>();
        let mut status = self.child.try_wait().ok().flatten();
        for _ in 0..(within.as_millis() / 50) {
            if status.is_some() {
                break;
            }
            let _paused = paced.recv_timeout(Duration::from_millis(50));
            status = self.child.try_wait().ok().flatten();
        }
        if status.is_some() {
            self.read_whole();
        }
        status
    }

    /// Kills it, as a crash would, and reads its streams to their end.
    pub fn killed(&mut self) {
        let _killed = self.child.kill();
        let _waited = self.child.wait();
        self.read_whole();
    }

    /// Stops it with `SIGTERM`, and returns what it wrote then.
    pub fn stopped(&mut self) -> String {
        let _sent = Command::new("kill")
            .arg("-TERM")
            .arg(self.child.id().to_string())
            .status();
        self.out.until_quiet(
            |text| text.contains("front.stopped"),
            Duration::from_secs(10),
        );
        let _waited = self.child.wait();
        self.read_whole();
        self.written()
    }

    /// Reads its streams to their end, now that it ended: what [`Front::written`] gives after is
    /// all it wrote, never what the copy of its streams had reached as it ended.
    fn read_whole(&self) {
        let _out = self.out.whole();
        let _err = self.err.whole();
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        self.killed();
    }
}

/// The seat of `who`.
pub fn seat(who: &str) -> Text {
    Text::new(&format!("agent/{who}")).unwrap()
}

/// Waits up to `within` until `holds` is true, looking every 50 ms; returns whether it came.
pub fn eventually(within: Duration, holds: impl Fn() -> bool) -> bool {
    let (_pace, paced) = channel::<()>();
    for _ in 0..(within.as_millis() / 50) {
        if holds() {
            return true;
        }
        let _paused = paced.recv_timeout(Duration::from_millis(50));
    }
    holds()
}

/// A server on the loopback address that counts the connections made to it and answers none.
pub fn counting() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://127.0.0.1:{}/file.png",
        listener.local_addr().unwrap().port()
    );
    let count = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&count);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            drop(stream);
            counted.fetch_add(1, Ordering::SeqCst);
        }
    });
    (url, count)
}
