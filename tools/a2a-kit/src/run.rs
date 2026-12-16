// SPDX-License-Identifier: Apache-2.0
//! One run of the kit: the kit fetched at its pinned commit and held to its digest, its
//! dependencies installed by its lock's hashes, a munus started with the run's settings, the
//! agent and the shim beside it, all on 127.0.0.1; then the kit's run, and its report read.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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

/// The roles the run's space declares: the agent's, and A2A's callers'.
const ROLES: &str = r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"},{"name":"a2a","match":"exact","lease":"none","scope":"key","eligible":"any"}]"#;

/// The lines the run raises, since the kit is one caller writing to one address many times.
pub const LIMITS: &str = r#"{"rate":"10000/1h","burst":"10000/1m","limit for a pair":"10000/24h","unattended":"1000","gated":"1000","repeats":"1s"}"#;

/// Fetches the kit's archive at [`COMMIT`] into `into`, held to [`DIGEST`].
///
/// # Errors
///
/// The words of a fetch that failed, or of an archive of another digest.
pub fn fetch(into: &Path) -> Result<(), String> {
    std::fs::create_dir_all(into).map_err(|error| error.to_string())?;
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
    std::fs::create_dir_all(&kit).map_err(|error| error.to_string())?;
    ran(Command::new("tar")
        .args(["-xzf"])
        .arg(&archive)
        .args(["--strip-components=1", "-C"])
        .arg(&kit))?;
    ran(Command::new("uv")
        .args(["sync", "--frozen", "--python", PYTHON])
        .current_dir(&kit))
}

/// Runs the kit, fetched into `folder` by [`fetch`], against a munus that `munus` starts, and
/// returns its report.
///
/// # Errors
///
/// The words of what could not start, or of a kit that wrote no report.
pub fn run(munus: &Path, folder: &Path) -> Result<Value, String> {
    let shim_listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .map_err(|error| error.to_string())?;
    let shim_at = shim_listener
        .local_addr()
        .map_err(|error| error.to_string())?;
    let a2a_port = free()?;
    let data = folder.join("data");
    let _ = std::fs::remove_dir_all(&data);
    let mut server = Command::new(munus)
        .args(["serve", "--port", "0", "--data"])
        .arg(&data)
        .env("MUNUS_CHARTER_ROLES", ROLES)
        .env("MUNUS_CHARTER_LIMITS", LIMITS)
        .env("MUNUS_A2A_PUBLIC_URL", format!("http://{shim_at}"))
        .env("MUNUS_A2A_PORT", a2a_port.to_string())
        .env("MUNUS_A2A_ROOT", crate::agent::SEAT)
        .env("MUNUS_A2A_PUBLIC_CARDS", "true")
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("munus did not start: {error}"))?;
    let came = started(&mut server);
    let result = came.and_then(|(api, token)| {
        let a2a = SocketAddr::from(([127, 0, 0, 1], a2a_port));
        let shim = Shim::new(a2a, &token);
        std::thread::spawn(move || shim.serve(&shim_listener));
        let stop = Arc::new(AtomicBool::new(false));
        let mut agent = Agent::new(&api, &token)?;
        agent.register()?;
        let stopping = Arc::clone(&stop);
        let agent_thread = std::thread::spawn(move || agent.serve(&stopping));
        let kit = folder.join("kit");
        let tck = Command::new("uv")
            .args([
                "run",
                "--frozen",
                "--no-sync",
                "python",
                "run_tck.py",
                "--sut-host",
            ])
            .arg(format!("http://{shim_at}"))
            .args(["--transport", "jsonrpc,http_json"])
            .current_dir(&kit)
            .status()
            .map_err(|error| format!("the kit did not start: {error}"));
        stop.store(true, Ordering::SeqCst);
        let agent_came = agent_thread
            .join()
            .map_err(|_| "the agent panicked".to_owned())?;
        tck?;
        agent_came?;
        let report = std::fs::read(kit.join("reports/compatibility.json"))
            .map_err(|error| format!("the kit wrote no report: {error}"))?;
        serde_json::from_slice(&report).map_err(|error| error.to_string())
    });
    let _ = server.kill();
    let _ = server.wait();
    result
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
