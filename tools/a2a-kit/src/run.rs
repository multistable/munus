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
use std::sync::mpsc::channel;

use serde_json::Value;

use crate::agent::Agent;
use crate::ending::Ending;
use crate::shim::Shim;

mod watch;

use watch::{Exits as _, Heard, NO_CARD, START, Served, first_line, pause, removed, watched};

/// The kit's commit, which the run holds to.
pub const COMMIT: &str = "5e6f37c2d38eb3d7684686243c34d365c83df49b";

/// The kit's archive at [`COMMIT`].
pub const ARCHIVE: &str = "https://github.com/a2aproject/a2a-tck/archive";

/// The sha256 of the archive at [`COMMIT`], in hexadecimal.
pub const DIGEST: &str = "0bf443bd69913c2c3660d622f8b66954df16c6109a0d58b8739b7d26c0d5dbb4";

/// The Python the kit runs with: the one its `requires-python` asks for at [`COMMIT`], which uv installs.
pub const PYTHON: &str = "3.15";

/// The switch of a run that names extensions: where the environment of `a2a-kit run` or `write`
/// sets it, the shim names its value, a list of extensions' addresses, in an `A2A-Extensions` of
/// every call it forwards. Off by default: a run with it on, naming munus's two, must write the
/// same file as a run with it off, since naming them changes nothing A2A's own fields say.
pub const EXTENSIONS: &str = "A2A_KIT_EXTENSIONS";

/// The image the tool and munus are built in, and run in, held to its digest: the toolchain's pin,
/// Docker's official image, from the project's own copy of it on GitHub's registry, which reads
/// with no account (`.github/ci-images.txt`), since Docker Hub throttles anonymous pulls from
/// shared addresses.
pub const BUILDER: &str = "ghcr.io/multistable/munus-ci/library/rust:1.100.0-slim-bookworm@sha256:bb875b0f8ce726053e259034848c471840e96bfe591fd52556178ae9a05e6126";

/// Where the project keeps its copies of the images CI pulls, which `.github/ci-images.txt` lists:
/// a failed pull of one names that list, whose header says how a machine with no network finds an
/// image it holds under its upstream's name.
const COPIES: &str = "ghcr.io/multistable/munus-ci/";

/// The image the kit is installed and run in, held to its digest: uv at the release tools' pin,
/// with the compiler the kit's `grpcio` builds with.
pub const KIT: &str = "ghcr.io/astral-sh/uv:0.13.6-trixie@sha256:f09daa206efebee043d8e39ce5d71af377600e596fd22d504f7542a0886edc65";

/// munus's log, in the run's folder: munus's own words and those of the tool beside it.
pub const LOG: &str = "munus.log";

/// The port the shim listens on, on the loopback of munus's container, which the kit's shares.
pub const PORT: u16 = 8080;

/// The roles the run's space declares: the agent's, and A2A's callers'.
const ROLES: &str = r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"},{"name":"a2a","match":"exact","lease":"none","scope":"key","eligible":"any"}]"#;

/// The lines the run raises, since the kit is one caller writing to one address many times.
pub const LIMITS: &str = r#"{"rate":"10000/1h","burst":"10000/1m","limit for a pair":"10000/24h","unattended":"1000","gated":"1000","repeats":"1s"}"#;

/// Runs the kit against the munus of the workspace at `repo`, in `folder`, all in containers, and
/// leaves its report in `folder`'s `kit/reports`.
///
/// # Errors
///
/// How the run ended, where no container runtime answers, a step failed, or munus ended before
/// the kit did.
pub fn run(repo: &Path, folder: &Path, munus: Option<&Path>) -> Result<(), Ending> {
    ran(Command::new("docker")
        .args(["version", "--format", "{{.Server.Version}}"])
        .stdout(Stdio::null())
        .stderr(Stdio::null()))
    .map_err(|_| Ending::NoRuntime)?;
    let user = user().map_err(Ending::Machine)?;
    for part in ["kit", "cache", "linux", "cargo"] {
        std::fs::create_dir_all(folder.join(part)).map_err(machine)?;
    }
    let folder = folder.canonicalize().map_err(machine)?;
    let repo = repo.canonicalize().map_err(machine)?;
    // Each image is pulled first, by its digest, so a registry's failure is said to be one;
    // a pull a registry drops is tried again, up to three tries in all, and Docker's own error is
    // on standard error each time.
    for image in [BUILDER, KIT] {
        pulled(image).map_err(|error| Ending::Service(unpulled(image, &error)))?;
    }
    built(&repo, &folder, &user, munus)
        .map_err(|error| Ending::Build(format!("the build in its container failed: {error}")))?;
    if let Some(munus) = munus {
        // A release's own program, in place of one built here: the kit judges what is shipped.
        // A new file, never one written over: cargo's own output may be a hard link to it.
        let placed = folder.join("linux/debug/munus");
        let _ = std::fs::remove_file(&placed);
        std::fs::copy(munus, &placed)
            .map_err(|error| Ending::Machine(format!("`{}`: {error}", munus.display())))?;
    }
    fetch(&folder)?;
    // The kit's dependencies, by its lock's hashes: the one step that reaches the package index.
    ran(kit(&folder, &user, "").args([KIT, "uv", "sync", "--frozen", "--python", PYTHON]))
        .map_err(|error| {
            Ending::Service(format!(
                "the kit's install from the package index failed: {error}"
            ))
        })?;
    served(&folder, &user, &format!("a2a-kit-{}", std::process::id()))
}

/// Runs munus's container, named for `run`, with no network but its own loopback, and the kit's
/// beside it, sharing that loopback; returns what came of the kit's run. Both containers are
/// removed, whatever came.
fn served(folder: &Path, user: &str, run: &str) -> Result<(), Ending> {
    let server = format!("{run}-munus");
    let log = folder.join(LOG);
    let words = std::fs::File::create(&log).map_err(machine)?;
    // Each container runs under an init and is removed when it ends: Ctrl-C reaches it through its
    // `docker run`, and the run removes it by name on every ending of its own. A signal to this
    // process alone is neither. munus's has an input, whose end tells it that the kit has ended.
    let server_run = Command::new("docker")
        .args(["run", "--rm", "--init", "--interactive"])
        .args(["--name", &server, "--user", user])
        .args(["--network", "none"])
        // Passed on where the run's own environment sets it, and else not set.
        .args(["--env", EXTENSIONS])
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
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(words)
        .spawn();
    let mut serving = server_run
        .map_err(|error| Ending::Machine(format!("munus's container did not start: {error}")))?;
    let mut munus = Served {
        child: &mut serving,
        log: &log,
    };
    let came = munus.running(&server).and_then(|()| {
        let url = format!("http://127.0.0.1:{PORT}");
        let script = format!(
            "end=$(($(date +%s)+{})); until curl -fsS --max-time 5 -o /dev/null {url}/.well-known/agent-card.json; do [ $(date +%s) -ge $end ] && exit {NO_CARD}; sleep 0.5; done; exec /kit/.venv/bin/python run_tck.py --sut-host {url} --transport jsonrpc,http_json -v",
            START.as_secs()
        );
        let kit_name = format!("{run}-kit");
        let mut command = kit(folder, user, ":ro");
        command
            .args(["--name", &kit_name, "--env", "PYTHONUNBUFFERED=1"])
            .args(["--network", &format!("container:{server}"), KIT, "sh", "-c", &script]);
        munus.kit(&mut command, &kit_name)
    });
    removed(&server);
    let _ = serving.wait();
    came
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

/// Returns the failure `error` of a step on this machine.
fn machine(error: impl std::fmt::Display) -> Ending {
    Ending::Machine(error.to_string())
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
/// That the fetch failed, or that the archive has another digest.
fn fetch(into: &Path) -> Result<(), Ending> {
    let archive = into.join("kit.tar.gz");
    let url = format!("{ARCHIVE}/{COMMIT}.tar.gz");
    ran(Command::new("curl")
        .args(["-fsSL", "-o"])
        .arg(&archive)
        .arg(&url))
    .map_err(|error| Ending::Service(format!("the kit's fetch failed: {error}")))?;
    let bytes = std::fs::read(&archive).map_err(machine)?;
    let digest = hmac_sha256::Hash::hash(&bytes)
        .iter()
        .fold(String::new(), |mut digest, byte| {
            let _ = write!(digest, "{byte:02x}");
            digest
        });
    if digest != DIGEST {
        return Err(Ending::Digest(digest));
    }
    let kit = into.join("kit");
    let _ = std::fs::remove_dir_all(&kit);
    std::fs::create_dir_all(&kit).map_err(machine)?;
    ran(Command::new("tar")
        .args(["-xzf"])
        .arg(&archive)
        .args(["--strip-components=1", "-C"])
        .arg(&kit))
    .map_err(Ending::Machine)
}

/// Serves, in munus's container, a munus that `munus` starts with the run's settings, the agent
/// beside it, and the shim before it on [`PORT`] of the container's loopback, until this process's
/// input ends, which says that the kit has. munus's own process is watched throughout.
///
/// # Errors
///
/// What could not start, or how munus or the agent ended.
pub fn serve(munus: &Path) -> Result<(), Ending> {
    let shim_listener =
        TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], PORT))).map_err(machine)?;
    let a2a_port = free().map_err(Ending::Machine)?;
    let mut server = Command::new(munus)
        .args(["serve", "--port", "0", "--data", "/tmp/munus"])
        .env("MUNUS_CHARTER_ROLES", ROLES)
        .env("MUNUS_CHARTER_LIMITS", LIMITS)
        .env("MUNUS_A2A_PUBLIC_URL", format!("http://127.0.0.1:{PORT}"))
        .env("MUNUS_A2A_PORT", a2a_port.to_string())
        .env("MUNUS_A2A_ROOT", crate::agent::SEAT)
        .env("MUNUS_A2A_PUBLIC_CARDS", "true")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| Ending::Unserved(format!("munus did not start: {error}")))?;
    let came = started(&mut server).and_then(|(api, token)| {
        let a2a = SocketAddr::from(([127, 0, 0, 1], a2a_port));
        let shim = Shim::new(a2a, &token, std::env::var(EXTENSIONS).ok());
        std::thread::spawn(move || shim.serve(&shim_listener));
        let (says, heard) = channel();
        let kit = says.clone();
        std::thread::spawn(move || says.send(Heard::Agent(answering(&api, &token))));
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            kit.send(Heard::KitEnded)
        });
        watched(&mut server, &heard, &mut pause)
    });
    let _ = server.kill();
    let _ = server.wait();
    came
}

/// Answers the kit's scenarios, as the agent of the munus whose API is at `api`, until it fails.
fn answering(api: &str, token: &str) -> Result<(), Ending> {
    let mut agent = Agent::new(api, token)?;
    agent.register()?;
    agent.serve(&Arc::new(AtomicBool::new(false)))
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
/// later lines are drained. A `server` that ends first is said to have, and its exit.
fn started(server: &mut Child) -> Result<(String, String), Ending> {
    let stdout = (server.stdout.take())
        .ok_or_else(|| Ending::Machine("munus's output could not be read".to_owned()))?;
    let (says, said) = channel();
    std::thread::spawn(move || {
        let mut lines = BufReader::new(stdout).lines();
        if let Some(Ok(first)) = lines.next() {
            let _ = says.send(first);
        }
        lines.for_each(drop);
    });
    let first = first_line(&mut pause, &mut || server.exited(), &mut || {
        said.try_recv().ok()
    })?;
    ready(&first)
}

/// Returns the API's address and the token that `line`, munus's first, gives as its ready line.
fn ready(line: &str) -> Result<(String, String), Ending> {
    let said: Value = serde_json::from_str(line).unwrap_or_default();
    let text = |key: &str| said.get(key).and_then(Value::as_str).map(str::to_owned);
    text("api").zip(text("token")).ok_or_else(|| {
        Ending::Unserved(
            "munus's first line is not its ready line, with its `api` and its `token`".to_owned(),
        )
    })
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

/// Returns the words of the failed pull of `image`, which failed as `error` says: for a copy of
/// [`COPIES`], with where its list says how a machine with no network finds it.
fn unpulled(image: &str, error: &str) -> String {
    let copy = if image.starts_with(COPIES) {
        "; the image is a copy that `.github/ci-images.txt` lists: on a machine with no network \
         that holds it under its upstream's name, the `docker tag` line of that file's header \
         gives it this name"
    } else {
        ""
    };
    format!("the pull of `{image}` failed: {error}{copy}")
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

#[cfg(test)]
mod tests {
    use super::{BUILDER, Ending, KIT, ready, unpulled};

    /// munus's first line is read as its ready line, and any other is said to be none, unrepeated.
    ///
    /// Scenario: a first line that gives the API's address and the token; one with no token; and
    /// one that is no JSON, as a program that is not munus writes.
    ///
    /// Expected behavior:
    /// - the first gives both;
    /// - each other is a munus that did not serve, in words that repeat none of the line, since a
    ///   ready line holds a token.
    #[test]
    fn a_first_line_that_is_not_the_ready_line_is_said_and_not_repeated() {
        let given = r#"{"event":"server.ready","api":"http://127.0.0.1:1","token":"dev_1"}"#;
        let unserved = Err(Ending::Unserved(
            "munus's first line is not its ready line, with its `api` and its `token`".to_owned(),
        ));

        assert_eq!(
            ready(given),
            Ok(("http://127.0.0.1:1".to_owned(), "dev_1".to_owned()))
        );
        assert_eq!(ready(r#"{"event":"server.ready","api":"a"}"#), unserved);
        assert_eq!(ready("hello"), unserved);
    }

    /// A failed pull of the builder, a copy that `.github/ci-images.txt` lists, names that list
    /// and its `docker tag` line; one of the kit's own image, which is no copy, names neither.
    ///
    /// Scenario: the pull of `BUILDER` and the pull of `KIT`, each failed with the same error.
    ///
    /// Expected behavior:
    /// - the builder's words are, exactly, the pull's failure, then the list and its line;
    /// - the kit's are the pull's failure alone.
    #[test]
    fn a_failed_pull_of_a_copy_names_its_list_and_one_of_no_copy_does_not() {
        let error = "docker pull ended exit status: 1, after 3 tries";

        assert_eq!(
            unpulled(BUILDER, error),
            format!(
                "the pull of `{BUILDER}` failed: {error}; the image is a copy that \
                 `.github/ci-images.txt` lists: on a machine with no network that holds it under \
                 its upstream's name, the `docker tag` line of that file's header gives it this \
                 name"
            )
        );
        assert_eq!(
            unpulled(KIT, error),
            format!("the pull of `{KIT}` failed: {error}")
        );
    }
}
