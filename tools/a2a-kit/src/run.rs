// SPDX-License-Identifier: Apache-2.0
//! One run of the kit, in containers alone: the tool and munus built for Linux in one; the kit
//! fetched at its pinned commit and held to its digest; its dependencies installed by its lock's
//! hashes in another, which mounts only the kit's unpacked archive and its own cache; munus, the
//! agent and the shim in a third, with no network but its own loopback; and the kit run in a
//! fourth, which mounts the archive and its cache, the cache unwritable, and shares the third's
//! network, so that it reaches munus on that container's loopback and nothing else.
//! With no container runtime the run is refused: the kit never runs on this machine itself.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::Value;

use crate::agent::Agent;
use crate::shim::Shim;

/// The kit's commit, which the run holds to.
pub const COMMIT: &str = "5e6f37c2d38eb3d7684686243c34d365c83df49b";

/// The kit's archive at [`COMMIT`].
pub const ARCHIVE: &str = "https://github.com/a2aproject/a2a-tck/archive";

/// The sha256 of the archive at [`COMMIT`], in hexadecimal.
pub const DIGEST: &str = "0bf443bd69913c2c3660d622f8b66954df16c6109a0d58b8739b7d26c0d5dbb4";

/// The Python the kit runs with: the one its `requires-python` asks for at [`COMMIT`], which uv installs.
pub const PYTHON: &str = "3.15";

/// The image the tool and munus are built in, and run in, held to its digest: the toolchain's pin,
/// from AWS's public mirror of Docker's official images, which serves the same digest with no
/// account, since Docker Hub throttles anonymous pulls from shared addresses.
pub const BUILDER: &str = "public.ecr.aws/docker/library/rust:1.100.0-slim-bookworm@sha256:bb875b0f8ce726053e259034848c471840e96bfe591fd52556178ae9a05e6126";

/// The image the kit is installed and run in, held to its digest: uv at the release tools' pin,
/// with the compiler the kit's `grpcio` builds with.
pub const KIT: &str = "ghcr.io/astral-sh/uv:0.13.6-trixie@sha256:f09daa206efebee043d8e39ce5d71af377600e596fd22d504f7542a0886edc65";

/// The longest the kit's run may take: past it, a case waits on what never comes, and the run
/// fails. A whole run takes about three minutes.
const LIMIT: std::time::Duration = std::time::Duration::from_mins(15);

/// The port the shim listens on, on the loopback of munus's container, which the kit's shares.
pub const PORT: u16 = 8080;

/// What the words of a failure begin with where a tool failed and not munus.
pub const TOOL: &str = "a tool failed, not munus:";

/// The refusal where no container runtime answers.
const NO_RUNTIME: &str = "the kit runs only in a container, and no container runtime answers `docker version`: install Docker (https://docs.docker.com/get-docker/) or another runtime that answers to `docker`, start it, and run again; the kit never runs on this machine itself";

/// The roles the run's space declares: the agent's, and A2A's callers'.
const ROLES: &str = r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"},{"name":"a2a","match":"exact","lease":"none","scope":"key","eligible":"any"}]"#;

/// The lines the run raises, since the kit is one caller writing to one address many times.
pub const LIMITS: &str = r#"{"rate":"10000/1h","burst":"10000/1m","limit for a pair":"10000/24h","unattended":"1000","gated":"1000","repeats":"1s"}"#;

/// Runs the kit against the munus of the workspace at `repo`, in `folder`, all in containers, and
/// leaves its report in `folder`'s `kit/reports`.
///
/// # Errors
///
/// The words of a refusal where no container runtime answers, or of a step that failed: a step
/// that is a tool's, not munus's (the build, the kit's fetch and install, a container's start),
/// says so first, [`TOOL`], since a registry or the package index failing is read differently
/// from munus failing.
pub fn run(repo: &Path, folder: &Path, munus: Option<&Path>) -> Result<(), String> {
    ran(Command::new("docker")
        .args(["version", "--format", "{{.Server.Version}}"])
        .stdout(Stdio::null())
        .stderr(Stdio::null()))
    .map_err(|_| NO_RUNTIME.to_owned())?;
    let user = user()?;
    for part in ["kit", "cache", "linux", "cargo"] {
        std::fs::create_dir_all(folder.join(part)).map_err(|error| error.to_string())?;
    }
    let folder = folder.canonicalize().map_err(|error| error.to_string())?;
    let repo = repo.canonicalize().map_err(|error| error.to_string())?;
    // Each image is pulled first, by its digest, so a registry's failure is a tool's, said so;
    // a pull a mirror drops is tried again, up to three tries in all, and Docker's own error is
    // on standard error each time.
    for image in [BUILDER, KIT] {
        pulled(image).map_err(|error| tool(&format!("the pull of `{image}`"))(error))?;
    }
    built(&repo, &folder, &user, munus).map_err(tool("the build in its container"))?;
    if let Some(munus) = munus {
        // A release's own program, in place of one built here: the kit judges what is shipped.
        // A new file, never one written over: cargo's own output may be a hard link to it.
        let placed = folder.join("linux/debug/munus");
        let _ = std::fs::remove_file(&placed);
        std::fs::copy(munus, &placed).map_err(|error| format!("`{}`: {error}", munus.display()))?;
    }
    fetch(&folder).map_err(tool("the kit's fetch"))?;
    // The kit's dependencies, by its lock's hashes: the one step that reaches the package index.
    ran(kit(&folder, &user, "").args([KIT, "uv", "sync", "--frozen", "--python", PYTHON]))
        .map_err(tool("the kit's install from the package index"))?;
    served(&folder, &user, &format!("a2a-kit-{}", std::process::id()))
}

/// Runs munus's container, named for `run`, with no network but its own loopback, and the kit's
/// beside it, sharing that loopback; returns what came of the kit's run. Both containers are
/// removed, whatever came.
fn served(folder: &Path, user: &str, run: &str) -> Result<(), String> {
    let server = format!("{run}-munus");
    let log = std::fs::File::create(folder.join("munus.log")).map_err(|error| error.to_string())?;
    // Each container runs under an init and is removed when it ends: an interrupt reaches it
    // through its `docker run`, and the run removes it by name on every other end.
    let server_run = Command::new("docker")
        .args(["run", "--rm", "--init", "--name", &server, "--user", user])
        .args(["--network", "none"])
        .args([
            "--volume",
            &mount(&folder.join("linux/debug"), "/run/a2a-kit", ":ro"),
        ])
        .args([
            BUILDER,
            "/run/a2a-kit/a2a-kit",
            "serve",
            "/run/a2a-kit/munus",
        ])
        .stdout(Stdio::null())
        .stderr(log)
        .spawn()
        .map_err(|error| format!("munus's container did not start: {error}"));
    server_run.and_then(|mut serving| {
        running(&server)?;
        let url = format!("http://127.0.0.1:{PORT}");
        let script = format!(
            "i=0; until curl -fsS -o /dev/null {url}/.well-known/agent-card.json; do i=$((i+1)); [ $i -ge 240 ] && exit 3; sleep 0.5; done; exec /kit/.venv/bin/python run_tck.py --sut-host {url} --transport jsonrpc,http_json -v"
        );
        let kit_name = format!("{run}-kit");
        let mut command = kit(folder, user, ":ro");
        command
            .args(["--name", &kit_name, "--env", "PYTHONUNBUFFERED=1"])
            .args(["--network", &format!("container:{server}"), KIT, "sh", "-c", &script]);
        let came = timed(&mut command, &kit_name);
        let _ = Command::new("docker")
            .args(["rm", "--force", &kit_name])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let came = came.and_then(|()| ended(&mut serving, &folder.join("munus.log")));
        let _ = Command::new("docker")
            .args(["rm", "--force", &server])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = serving.wait();
        came
    })
}

/// Waits, for a minute at most, until the container `name` runs: the kit's container joins its
/// loopback, which only a running container has.
#[expect(
    clippy::disallowed_methods,
    reason = "a short pause between two looks at the container's state"
)]
fn running(name: &str) -> Result<(), String> {
    for _ in 0..240 {
        let state = Command::new("docker")
            .args(["inspect", "--format", "{{.State.Running}}", name])
            .output()
            .map_err(|error| error.to_string())?;
        if String::from_utf8_lossy(&state.stdout).trim() == "true" {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    Err(format!(
        "munus's container, `{name}`, did not start within a minute"
    ))
}

/// Returns the command of a container of the kit: its archive and its cache mounted, the cache
/// as `how` says, and nothing else of this machine.
fn kit(folder: &Path, user: &str, how: &str) -> Command {
    let mut command = Command::new("docker");
    command
        .args(["run", "--rm", "--init", "--user", user, "--workdir", "/kit"])
        .args(["--volume", &mount(&folder.join("kit"), "/kit", "")])
        .args(["--volume", &mount(&folder.join("cache"), "/cache", how)])
        .args(["--env", "HOME=/tmp", "--env", "UV_CACHE_DIR=/cache/uv"])
        .args([
            "--env",
            "UV_PYTHON_INSTALL_DIR=/cache/python",
            "--env",
            "UV_LINK_MODE=copy",
        ]);
    command
}

/// Returns the volume of `from` at `to`, `how` after it: `:ro` for one unwritable.
fn mount(from: &Path, to: &str, how: &str) -> String {
    format!("{}:{to}{how}", from.display())
}

/// Builds the tool for Linux, and munus with it where no program of munus, `munus`, is given, from the workspace at `repo`,
/// into `folder`'s `linux`: our own code, in the toolchain's image, the workspace unwritable, the
/// build and cargo's own beside it.
fn built(repo: &Path, folder: &Path, user: &str, munus: Option<&Path>) -> Result<(), String> {
    let packages: &[&str] = if munus.is_none() {
        &["-p", "munus", "-p", "a2a-kit"]
    } else {
        &["-p", "a2a-kit"]
    };
    ran(Command::new("docker")
        .args(["run", "--rm", "--init", "--user", user, "--workdir", "/src"])
        .args(["--volume", &mount(repo, "/src", ":ro")])
        .args(["--volume", &mount(&folder.join("linux"), "/target", "")])
        .args(["--volume", &mount(&folder.join("cargo"), "/cargo", "")])
        .args([
            "--env",
            "CARGO_HOME=/cargo",
            "--env",
            "CARGO_TARGET_DIR=/target",
        ])
        .args([
            "--env",
            "RUSTUP_TOOLCHAIN=1.100.0",
            "--env",
            "CARGO_BUILD_JOBS=4",
        ])
        .args([BUILDER, "cargo", "build", "--locked"])
        .args(packages))
}

/// Returns, once the kit has run, whether munus's container, `serving`, still runs: it ends only
/// where the run must stop, as when the kit sends a credential of its own, and the last words of
/// its `log` are the run's.
fn ended(serving: &mut Child, log: &Path) -> Result<(), String> {
    if matches!(serving.try_wait(), Ok(None)) {
        return Ok(());
    }
    let words = std::fs::read_to_string(log).unwrap_or_default();
    let last: Vec<&str> = words.lines().rev().take(5).collect();
    Err(format!(
        "munus's container ended during the run, which stops it: {}",
        last.into_iter().rev().collect::<Vec<_>>().join(" ")
    ))
}

/// Runs the kit's `command`, its container named `name`, its lines passed on to standard error as
/// they come, for at most [`LIMIT`]: past it the container is removed, and the run fails naming
/// the case that was running.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001 and the kit's limit: the kit's own lines as they come, and the time it has run"
)]
fn timed(command: &mut Command, name: &str) -> Result<(), String> {
    use std::io::Write as _;
    let mut child = command
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("the kit's container did not start: {error}"))?;
    let stdout = child.stdout.take().ok_or("the kit gave no output")?;
    let running = Arc::new(std::sync::Mutex::new(String::new()));
    let seen = Arc::clone(&running);
    // pytest names a case when it starts and ends the line when it has run: the line not yet
    // ended is the case running.
    let reader = std::thread::spawn(move || {
        use std::io::Read as _;
        let mut stdout = stdout;
        let mut buffer = [0_u8; 4096];
        while let Ok(read) = stdout.read(&mut buffer) {
            let Some(came) = buffer.get(..read).filter(|came| !came.is_empty()) else {
                break;
            };
            let _ = std::io::stderr().write_all(came);
            let mut line = seen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            line.push_str(&String::from_utf8_lossy(came));
            if let Some(end) = line.rfind('\n') {
                line.drain(..=end);
            }
        }
    });
    let start = std::time::Instant::now();
    let came = loop {
        match child.try_wait() {
            // The kit's own exit tells only that a case failed; the report, read next, says which.
            Ok(Some(_)) => break Ok(()),
            Ok(None) if start.elapsed() < LIMIT => {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            Ok(None) => {
                let line = running
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                let case = line
                    .split_whitespace()
                    .next()
                    .unwrap_or("none named")
                    .to_owned();
                let _ = Command::new("docker")
                    .args(["rm", "--force", name])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                break Err(format!(
                    "the kit ran past its limit of {} minutes, and was stopped in the case `{case}`",
                    LIMIT.as_secs() / 60
                ));
            }
            Err(error) => break Err(error.to_string()),
        }
    };
    let _ = child.wait();
    let _ = reader.join();
    came
}

/// Returns what makes a step's failure words a tool's, naming the step `step`.
fn tool(step: &str) -> impl Fn(String) -> String + '_ {
    move |error| format!("{TOOL} {step}: {error}")
}

/// Returns this machine's user and group, as `<uid>:<gid>`, so the containers write what this user owns.
fn user() -> Result<String, String> {
    let id = |flag: &str| {
        Command::new("id")
            .arg(flag)
            .output()
            .map_err(|error| error.to_string())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    Ok(format!("{}:{}", id("-u")?, id("-g")?))
}

/// Fetches the kit's archive at [`COMMIT`] into `into`, held to [`DIGEST`], and unpacks it into
/// `into`'s `kit`, which it empties first. No program of the kit runs.
///
/// # Errors
///
/// The words of a fetch that failed, or of an archive of another digest.
fn fetch(into: &Path) -> Result<(), String> {
    let archive = into.join("kit.tar.gz");
    let url = format!("{ARCHIVE}/{COMMIT}.tar.gz");
    ran(Command::new("curl")
        .args(["-fsSL", "-o"])
        .arg(&archive)
        .arg(&url))?;
    let bytes = std::fs::read(&archive).map_err(|error| error.to_string())?;
    let digest = hmac_sha256::Hash::hash(&bytes)
        .iter()
        .fold(String::new(), |mut digest, byte| {
            let _ = write!(digest, "{byte:02x}");
            digest
        });
    if digest != DIGEST {
        return Err(format!(
            "the kit's archive at {COMMIT} has the digest {digest}, not the pinned {DIGEST}: a change of the pin is a change of `tools/a2a-kit/src/run.rs` in a pull request, with the result's diff"
        ));
    }
    let kit = into.join("kit");
    let _ = std::fs::remove_dir_all(&kit);
    std::fs::create_dir_all(&kit).map_err(|error| error.to_string())?;
    ran(Command::new("tar")
        .args(["-xzf"])
        .arg(&archive)
        .args(["--strip-components=1", "-C"])
        .arg(&kit))
}

/// Serves, in munus's container, a munus that `munus` starts with the run's settings, the agent
/// beside it, and the shim before it on [`PORT`] of the container's loopback, until the container
/// is stopped.
///
/// # Errors
///
/// The words of what could not start, or of the agent's end.
pub fn serve(munus: &Path) -> Result<(), String> {
    let shim_listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], PORT)))
        .map_err(|error| error.to_string())?;
    let a2a_port = free()?;
    let mut server = Command::new(munus)
        .args(["serve", "--port", "0", "--data", "/tmp/munus"])
        .env("MUNUS_CHARTER_ROLES", ROLES)
        .env("MUNUS_CHARTER_LIMITS", LIMITS)
        .env("MUNUS_A2A_PUBLIC_URL", format!("http://127.0.0.1:{PORT}"))
        .env("MUNUS_A2A_PORT", a2a_port.to_string())
        .env("MUNUS_A2A_ROOT", crate::agent::SEAT)
        .env("MUNUS_A2A_PUBLIC_CARDS", "true")
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("munus did not start: {error}"))?;
    let came = started(&mut server).and_then(|(api, token)| {
        let a2a = SocketAddr::from(([127, 0, 0, 1], a2a_port));
        let shim = Shim::new(a2a, &token);
        std::thread::spawn(move || shim.serve(&shim_listener));
        let mut agent = Agent::new(&api, &token)?;
        agent.register()?;
        agent.serve(&Arc::new(AtomicBool::new(false)))
    });
    let _ = server.kill();
    let _ = server.wait();
    came
}

/// Returns a port of 127.0.0.1 that no one listens on now, for munus's A2A: its ready line names
/// the address its clients call, the shim's, and not where it listens.
fn free() -> Result<u16, String> {
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .map_err(|error| error.to_string())?;
    Ok(listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port())
}

/// Reads `server`'s first line, `server.ready`, and returns its API's address and its token; its
/// later lines are drained.
fn started(server: &mut Child) -> Result<(String, String), String> {
    let stdout = server.stdout.take().ok_or("munus gave no output")?;
    let mut lines = BufReader::new(stdout).lines();
    let ready: Value = lines
        .next()
        .and_then(Result::ok)
        .and_then(|line| serde_json::from_str(&line).ok())
        .ok_or("munus wrote no ready line")?;
    std::thread::spawn(move || lines.for_each(drop));
    let text = |key: &str| {
        ready
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(format!("the ready line holds no `{key}`: {ready}"))
    };
    Ok((text("api")?, text("token")?))
}

/// Pulls `image`, up to three tries in all, five seconds apart; an image Docker holds is not
/// pulled, since one pinned by its digest cannot have changed. A failed try is tried again
/// whatever Docker's error, which goes to standard error and is not read here.
#[expect(
    clippy::disallowed_methods,
    reason = "the pause between two tries of a pull, in a run that waits on Docker throughout"
)]
fn pulled(image: &str) -> Result<(), String> {
    let held = Command::new("docker")
        .args(["image", "inspect", "--format", "{{.Id}}", image])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if held.is_ok_and(|status| status.success()) {
        return Ok(());
    }
    let mut tries = 1;
    loop {
        let pull = ran(Command::new("docker")
            .args(["pull", "--quiet", image])
            .stdout(Stdio::null()));
        match pull {
            Err(_) if tries < 3 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
            ended => return ended.map_err(|error| format!("{error}, after {tries} tries")),
        }
    }
}

/// Runs `command`, and returns the words of how it failed, where it did.
fn ran(command: &mut Command) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("{command:?} did not start: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{command:?} ended {status}"))
    }
}
