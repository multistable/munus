// SPDX-License-Identifier: Apache-2.0
//! A server the built program runs for a test: `munus serve` on a port the system chooses, with
//! no variable, its streams read as they come; stopped by a signal the test sends, and killed
//! when it is dropped, so that no test leaves a server listening.

use std::io::{Cursor, Read};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use client::{Client, Server};
use wire::{Act, AgentSeat, Text};

/// The longest a test waits for a server to say something, or to end.
pub const WITHIN: Duration = Duration::from_secs(3);

/// The longest a test waits for a server's start, or for a line it must write, from the wait's
/// start, whatever else is written meanwhile: its ready line, its first, or the line, ends the
/// wait as it is written, and a server that ends first closes its output, which ends the wait too.
/// So the wait is on those events, and this bound is met only by a server that neither writes it
/// nor ends, as a start that syncs its directory on a busy machine takes seconds where it takes
/// milliseconds alone, and a busy machine may hold a server's writer for seconds between two lines.
pub const START: Duration = Duration::from_secs(30);

/// The owner's `rule` of the role `agent`, whose seats are keys, open to any principal.
pub const RULE: &str = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;

/// What a stream of the server has written so far, and the word of each new write.
pub struct Stream {
    /// Every byte written so far.
    written: Arc<Mutex<Vec<u8>>>,
    /// A word for each write, until the stream closes.
    wrote: Receiver<()>,
}

impl Stream {
    /// Reads `from` on a thread of its own, as it is written.
    pub fn read(mut from: impl std::io::Read + Send + 'static) -> Self {
        let written = Arc::new(Mutex::new(Vec::new()));
        let (tell, wrote) = channel();
        let keeping = Arc::clone(&written);
        std::thread::spawn(move || {
            let mut chunk = [0_u8; 4_096];
            while let Ok(read @ 1..) = from.read(&mut chunk) {
                keeping
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .extend_from_slice(chunk.get(..read).unwrap_or_default());
                if tell.send(()).is_err() {
                    break;
                }
            }
        });
        Self { written, wrote }
    }

    /// Returns what was written so far, as text.
    pub fn text(&self) -> String {
        let written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&written).into_owned()
    }

    /// Returns everything written to the stream, read to its end: once it closed, as
    /// [`Stream::closed`] waits for it, so that what a program wrote before it ended is all there,
    /// however late the copy of its last write. The thread that copies the stream holds the sender
    /// of each write's word until it ends, after its last copy, so the close is its end. Where the
    /// stream did not close, what was written so far.
    pub fn whole(&self) -> String {
        let _closed = self.closed();
        self.text()
    }

    /// Waits until what was written holds `wanted`, or the stream closes, or nothing more comes
    /// within [`WITHIN`]; returns whether it holds it.
    fn until(&self, wanted: impl Fn(&str) -> bool) -> bool {
        self.until_quiet(wanted, WITHIN)
    }

    /// Waits until what was written holds `wanted`, or the stream closes, or nothing more comes
    /// within `quiet`; returns whether it holds it.
    pub fn until_quiet(&self, wanted: impl Fn(&str) -> bool, quiet: Duration) -> bool {
        loop {
            if wanted(&self.text()) {
                return true;
            }
            match self.wrote.recv_timeout(quiet) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    return wanted(&self.text());
                }
            }
        }
    }

    /// Waits until what was written holds `wanted`, or the stream closes, or `within` has passed
    /// since the wait began, however much was written meanwhile; returns whether it holds it.
    #[expect(
        clippy::disallowed_methods,
        reason = "a bound on the whole wait reads the clock, so that later writes do not stretch it"
    )]
    pub fn until_within(&self, wanted: impl Fn(&str) -> bool, within: Duration) -> bool {
        let deadline = std::time::Instant::now() + within;
        loop {
            if wanted(&self.text()) {
                return true;
            }
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match self.wrote.recv_timeout(left) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    return wanted(&self.text());
                }
            }
        }
    }

    /// Waits until the stream closes, within [`WITHIN`] of its last write, or within [`START`]
    /// where nothing was written yet: a program run for the first time after it was built may be
    /// held by the system for seconds before it writes a byte, as its start on a busy machine is;
    /// returns whether it closed.
    fn closed(&self) -> bool {
        loop {
            let quiet = if self.text().is_empty() {
                START
            } else {
                WITHIN
            };
            match self.wrote.recv_timeout(quiet) {
                Ok(()) => {}
                Err(RecvTimeoutError::Disconnected) => return true,
                Err(RecvTimeoutError::Timeout) => return false,
            }
        }
    }
}

/// A server the built program runs.
pub struct Running {
    /// The program's process.
    child: Child,
    /// Its standard output.
    out: Stream,
    /// Its standard error.
    err: Stream,
}

impl Running {
    /// Starts `munus serve` followed by `words` and `--port 0`, with no variable, in the folder of
    /// the test's own builds.
    pub fn start(words: &[&str]) -> Self {
        Self::start_in(&PathBuf::from(env!("CARGO_TARGET_TMPDIR")), words)
    }

    /// Starts `munus serve` followed by `words`, as they are, in `folder`, with no variable.
    pub fn start_in(folder: &Path, words: &[&str]) -> Self {
        Self::start_with(folder, words, &[])
    }

    /// Starts `munus serve` followed by `words`, as they are, in `folder`, with `variables` alone.
    pub fn start_with(folder: &Path, words: &[&str], variables: &[(&str, &str)]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_munus"))
            .arg("serve")
            .args(words)
            .current_dir(folder)
            .env_clear()
            .envs(variables.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let out = Stream::read(child.stdout.take().unwrap());
        let err = Stream::read(child.stderr.take().unwrap());
        Self { child, out, err }
    }

    /// Returns what `server.ready` says, in the form of JSON, once it is written; none where the
    /// server writes another first line or ends first, or none within [`START`].
    pub fn ready(&self) -> Option<serde_json::Value> {
        self.ready_within(START)
    }

    /// Returns what `server.ready` says, as [`Running::ready`] does, waiting for it up to `within`,
    /// as long as a start that syncs its directory to a busy disk may take: the ready line is the
    /// server's first, so nothing comes before it; none where the server writes another first
    /// line, or none by then.
    pub fn ready_within(&self, within: Duration) -> Option<serde_json::Value> {
        self.out.until_within(|text| text.contains('\n'), within);
        self.first_line()
    }

    /// Returns the first line written, where it is `server.ready`, in the form of JSON.
    fn first_line(&self) -> Option<serde_json::Value> {
        let text = self.out.text();
        let line: serde_json::Value = serde_json::from_str(text.lines().next()?).ok()?;
        (line["event"] == "server.ready").then_some(line)
    }

    /// Returns the address `server.ready` names, panicking where it names none.
    pub fn address(&self) -> SocketAddr {
        let ready = self.ready().unwrap();
        let api = ready["api"].as_str().unwrap();
        api.strip_prefix("http://").unwrap().parse().unwrap()
    }

    /// Returns a client of the server that `server.ready` names, `http://127.0.0.1:<port>`, by the
    /// principal `who`, seated at `agent/<who>`, that tries a call again quickly.
    pub fn client(&self, who: &str) -> Client {
        let ready = self.ready().unwrap();
        let token = ready["token"].as_str().unwrap();
        let server: Server = ready["api"].as_str().unwrap().parse().unwrap();
        Client::new(server, token, &Text::new(who).unwrap())
            .unwrap()
            .seated(AgentSeat::new(Text::new(&format!("agent/{who}")).unwrap()))
            .backoff(Duration::from_millis(1), Duration::from_millis(8))
            .deadline(Duration::from_secs(2))
    }

    /// Returns what the server has written to standard output so far, waiting until it holds
    /// `wanted` or [`WITHIN`] passes with nothing more: a read of what came by then, as once the
    /// server ended, or of no more coming.
    pub fn out_once(&self, wanted: impl Fn(&str) -> bool) -> String {
        self.out.until(wanted);
        self.out.text()
    }

    /// Returns what the server has written to standard output once it holds `wanted`, what it
    /// must write: the wait ends as it is written, or as the output closes, and [`START`] from the
    /// wait's start is met only by a server that does neither. So a test waits on the line itself,
    /// never on a stretch of [`WITHIN`]'s silence, which measures how busy the machine is.
    pub fn out_when(&self, wanted: impl Fn(&str) -> bool) -> String {
        self.out.until_within(wanted, START);
        self.out.text()
    }

    /// Returns the id of the server's process.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Returns what the server wrote to standard error.
    pub fn err(&self) -> String {
        self.err.text()
    }

    /// Sends the server the signal `name`, as `kill -<name>` does, and returns how it ended:
    /// none where its standard output did not close within [`WITHIN`] of its last write, or its
    /// process did not end within [`WITHIN`] after.
    pub fn signalled(&mut self, name: &str) -> Option<ExitStatus> {
        self.signal(name);
        self.ended()
    }

    /// Sends the server the signal `name`, as `kill -<name>` does, and returns at once.
    pub fn signal(&self, name: &str) {
        let sent = Command::new("kill")
            .arg(format!("-{name}"))
            .arg(self.child.id().to_string())
            .status()
            .unwrap();
        assert!(sent.success());
    }

    /// Returns how the server ended, once its standard output and its standard error closed, each
    /// within [`WITHIN`] of its last write or [`START`] where it wrote nothing yet, and its process
    /// ended within [`WITHIN`] after; none where any did not. So what [`Running::err`]
    /// gives after is all that the server wrote there, its note among it.
    pub fn ended(&mut self) -> Option<ExitStatus> {
        if !self.out.closed() || !self.err.closed() {
            return None;
        }
        // A channel no one sends on paces the looks at the process, a hundredth of a second apart.
        let (_tell, pace) = channel::<()>();
        for _ in 0..300 {
            if let Some(status) = self.child.try_wait().ok().flatten() {
                return Some(status);
            }
            let _paced = pace.recv_timeout(Duration::from_millis(10));
        }
        None
    }

    /// Kills the server, as a crash or a power cut would end it, and waits for its end.
    pub fn killed(&mut self) {
        let _killed = self.child.kill();
        let _waited = self.child.wait();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.killed();
    }
}

/// The space the server serves by default, as the wire's text.
pub fn dev() -> Text {
    Text::new("dev").unwrap()
}

/// The act a line of the wire carries.
pub fn act(line: &str) -> Act {
    serde_json::from_str(line).unwrap()
}

/// The registration of `who` at its own seat, `agent/<who>`.
pub fn registration(who: &str) -> Act {
    act(&format!(
        r#"{{"id":"r-{who}","act":"take","as":{{"seat":"agent/{who}"}},"declared":["agent/{who}"]}}"#
    ))
}

/// A reader of bytes that hands them one at a time, as a slow copy of a pipe reads them.
struct Trickle(Cursor<Vec<u8>>);

impl Read for Trickle {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let one = into.len().min(1);
        self.0.read(into.get_mut(..one).unwrap_or_default())
    }
}

/// What a program wrote before it ended is read whole once it ended, however slowly its stream is
/// copied: the read waits for the copy, which ends at the stream's end.
///
/// Scenario: a stream of 4 KiB, all written and closed, as by a program that ended, copied a byte
/// at a time.
///
/// Expected behavior:
/// - the stream read whole holds all 4 KiB.
#[test]
fn what_a_program_wrote_is_read_whole_once_it_ended() {
    let wrote = vec![b'x'; 4_096];
    let stream = Stream::read(Trickle(Cursor::new(wrote.clone())));

    let read = stream.whole();

    assert_eq!(read.len(), wrote.len());
}
