// SPDX-License-Identifier: Apache-2.0
//! A server of the built program whose standard output nobody reads: full before it starts or
//! while it serves, or with its reader gone, it serves on, and a signal still ends it, its last
//! lines left unwritten; and a start whose standard output is closed when `server.ready` is written is refused.
//!
//! A stream is full when the system takes no byte more of it: the test writes to the server's
//! end of a socket pair without waiting until a write would wait, then makes its writes wait
//! again, as the server's own do.

use std::io::{BufRead as _, BufReader, ErrorKind, Read as _, Write as _};
use std::net::SocketAddr;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

use client::{Client, Server};
use wire::{Act, AgentSeat, Text};

use super::held::moved_at;
use super::running::{RULE, WITHIN, act, dev, registration};
use super::{KEPT, kept_folder_named};
use crate::booked::booked;

/// The longest a test here waits for a call to be answered or for the server to end, where its
/// claim is that it is answered or ends at all: a bound on a fault alone, so wide that a machine
/// under a heavy load stays within it, since a server that serves answers in about a second and
/// one held by a fault never does.
const PATIENT: Duration = Duration::from_secs(20);

/// A server the test started, killed when it is dropped, so that no test leaves one listening.
struct Spawned(Child);

impl Spawned {
    /// Starts `munus serve` followed by `words`, with no variable but A2A's port, `0`, one the
    /// system chooses, which no other program can take first, in the folder of the test's own
    /// builds, its standard output `out` and its standard error a pipe.
    fn start(words: &[&str], out: impl Into<Stdio>) -> Self {
        let child = Command::new(env!("CARGO_BIN_EXE_munus"))
            .arg("serve")
            .args(words)
            .current_dir(PathBuf::from(env!("CARGO_TARGET_TMPDIR")))
            .env_clear()
            .env("MUNUS_A2A_PORT", "0")
            .stdout(out)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Self(child)
    }

    /// Sends it `SIGTERM`, as `kill -TERM` does, and returns whether the signal was sent.
    fn terminated(&self) -> bool {
        Command::new("kill")
            .args(["-TERM", &self.0.id().to_string()])
            .status()
            .unwrap()
            .success()
    }

    /// Returns how it ended, where it ended within `within`, and what it wrote to standard error;
    /// where it did not end, it is killed.
    fn ended(&mut self, within: Duration) -> (Option<ExitStatus>, String) {
        // A channel no one sends on paces the looks at the process, a hundredth of a second apart.
        let (_pace, paced) = channel::<()>();
        let looks = within.as_millis() / 10;
        let mut status = None;
        for _ in 0..looks {
            status = self.0.try_wait().unwrap();
            if status.is_some() {
                break;
            }
            let _paced = paced.recv_timeout(Duration::from_millis(10));
        }
        let _killed = self.0.kill();
        let mut err = String::new();
        self.0
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut err)
            .unwrap();
        (status, err)
    }
}

impl Drop for Spawned {
    fn drop(&mut self) {
        let _killed = self.0.kill();
        let _waited = self.0.wait();
    }
}

/// Writes to `stream` without waiting until the system takes no byte more of it, then makes its
/// writes wait again.
fn filled(stream: &UnixStream) {
    stream.set_nonblocking(true).unwrap();
    let mut writer = stream;
    // Whole chunks first, then a byte at a time, so that not one byte more fits.
    for size in [4_096, 1] {
        let chunk = vec![b'x'; size];
        let full = loop {
            if let Err(error) = writer.write(&chunk) {
                break error;
            }
        };
        assert_eq!(full.kind(), ErrorKind::WouldBlock, "{full}");
    }
    stream.set_nonblocking(false).unwrap();
}

/// Returns a client of the server at `api`, whose token is `token`, by the principal `who`, seated
/// at `agent/<who>`, which gives a call up [`PATIENT`] after its first attempt.
fn client(api: &str, token: &str, who: &str) -> Client {
    let server: Server = api.parse().unwrap();
    Client::new(server, token, &Text::new(who).unwrap())
        .unwrap()
        .seated(AgentSeat::new(Text::new(&format!("agent/{who}")).unwrap()))
        .deadline(PATIENT)
}

/// Returns the send of `who`'s message `number` to `agent/bo`.
fn sent(who: &str, number: u32) -> Act {
    act(&format!(
        r#"{{"id":"{who}-{number}","act":"send","as":{{"seat":"agent/{who}"}},"declared":["agent/bo"],"content":"{who} {number}"}}"#
    ))
}

/// A server whose standard output is full before it starts still serves once `server.ready` has
/// waited its second to be written, and a signal still ends it.
///
/// Scenario: the built program on a directory of the test's own that keeps a token, at a port
/// the test booked for it, and A2A at one the system chooses; its standard output a socket that
/// the test fills before the program starts, and never reads. Through the client, which tries again
/// until the server answers, the owner declares `agent`; then the server is sent `SIGTERM`. Each
/// wait is [`PATIENT`]: a server whose ready line never stops waiting neither answers nor ends,
/// however long it is waited for.
///
/// Expected behavior:
/// - the owner's act lands, though `server.ready` is still unwritten;
/// - the process ends after the signal, exiting `1`, and writes nothing to standard error.
#[test]
fn a_server_whose_output_is_full_before_it_starts_still_serves_and_a_signal_ends_it() {
    let data = kept_folder_named("munus-full-before").join("kept");
    let booking = booked();
    let port = booking.port().to_string();
    let (reader, out) = UnixStream::pair().unwrap();
    filled(&out);
    let words = ["--data", data.to_str().unwrap(), "--port", &port];
    let mut server = Spawned::start(&words, OwnedFd::from(out));

    let owner = client(&format!("http://127.0.0.1:{port}"), KEPT, "owner");
    let landed = owner.act(&dev(), &act(RULE));
    let sent = server.terminated();
    let (status, err) = server.ended(PATIENT);
    drop(reader);

    assert!(landed.is_ok(), "{landed:?}; its standard error: {err}");
    assert!(sent);
    assert_eq!(status.and_then(|status| status.code()), Some(1));
    assert_eq!(err, "");
}

/// A server whose standard output fills while it serves keeps whoever tells its log from waiting
/// on it, and a signal still ends it, though `server.stopped` cannot be written: it exits `1`
/// within its bound, and writes no note to a stream that may be as full.
///
/// Scenario: the built program in memory with `--clock held`, its standard output a socket of the
/// test's own. The test reads its ready line, then nothing more. The owner declares `agent`; ana,
/// cy, di and bo register; ana and cy each send bo ten messages; the clock's time is read. The
/// test then fills the stream. Di sends bo one message, the twenty-first unattended at bo's seat,
/// which is gated at the seat's cap: the courier's pass stops on it, and tells its failure to the
/// full log. The clock is moved a second on, then another, each move answered only once the
/// courier has passed at its time, which a courier held by the full log never does: each call is
/// waited for [`PATIENT`]. Then the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - di's send lands while the stream is full;
/// - each move is answered 200, so the courier that told the failure did not wait on the stream;
/// - the process ends within three seconds of the signal, exiting `1`, and writes nothing to
///   standard error.
#[test]
fn a_signal_ends_a_server_whose_output_nobody_reads() {
    let (mut reader, out) = UnixStream::pair().unwrap();
    let filling = out.try_clone().unwrap();
    let mut server = Spawned::start(&["--port", "0", "--clock", "held"], OwnedFd::from(out));
    reader.set_read_timeout(Some(WITHIN)).unwrap();
    let (mut line, mut byte) = (Vec::new(), [0_u8; 1]);
    while reader.read(&mut byte).is_ok_and(|read| read == 1) && byte[0] != b'\n' {
        line.push(byte[0]);
    }
    let ready: serde_json::Value = serde_json::from_slice(&line).unwrap();
    let (api, token) = (
        ready["api"].as_str().unwrap(),
        ready["token"].as_str().unwrap(),
    );
    let address: SocketAddr = api.strip_prefix("http://").unwrap().parse().unwrap();
    client(api, token, "owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "cy", "di", "bo"] {
        let registered = client(api, token, who).act(&dev(), &registration(who));
        registered.unwrap();
    }
    for (who, number) in ["ana", "cy"]
        .into_iter()
        .flat_map(|who| (0..10).map(move |number| (who, number)))
    {
        client(api, token, who)
            .act(&dev(), &sent(who, number))
            .unwrap();
    }
    let now = moved_at(address, token, 0, PATIENT).1.unwrap();
    filled(&filling);

    let gated = client(api, token, "di").act(&dev(), &sent("di", 0));
    let moves = [1, 2].map(|on| moved_at(address, token, now + on, PATIENT).0);
    let sent = server.terminated();
    let (status, err) = server.ended(WITHIN);
    drop(reader);

    assert!(gated.is_ok(), "{gated:?}");
    assert_eq!(moves, [200, 200]);
    assert!(sent);
    assert_eq!(status.and_then(|status| status.code()), Some(1));
    assert_eq!(err, "");
}

/// A server whose log's reader is gone lands each act as if the log were read, and a signal still
/// ends it: the lines of the acts have nowhere to go, and no act waits on them.
///
/// Scenario: the built program in memory, its standard output a pipe. The test reads its ready line
/// and closes the pipe's end; then the owner declares `agent`, ana and bo register, and ana sends bo
/// ten messages, each call waited for [`PATIENT`]; and the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - each of the thirteen acts lands;
/// - the process ends after the signal, exiting `1`, since `server.stopped` cannot be written, as
///   its one note on standard error says, asserted whole.
#[test]
fn a_log_whose_reader_is_gone_holds_no_act_up() {
    let (reader, writer) = std::io::pipe().unwrap();
    let mut server = Spawned::start(&["--port", "0"], writer);
    let mut reader = BufReader::new(reader);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    drop(reader);
    let ready: serde_json::Value = serde_json::from_str(&line).unwrap();
    let called = |who: &str, act: &Act| {
        let (api, token) = (ready["api"].as_str(), ready["token"].as_str());
        client(api.unwrap(), token.unwrap(), who).act(&dev(), act)
    };

    let mut landed = vec![called("owner", &act(RULE))];
    landed.extend(["ana", "bo"].map(|who| called(who, &registration(who))));
    landed.extend((0..10).map(|number| called("ana", &sent("ana", number))));
    let signalled = server.terminated();
    let (status, err) = server.ended(PATIENT);

    assert_eq!(landed.len(), 13);
    assert!(landed.iter().all(Result::is_ok), "{landed:?}");
    assert!(signalled);
    assert_eq!(status.and_then(|status| status.code()), Some(1));
    assert_eq!(
        err,
        "note: `munus` stopped on a fault of its own: a stream could not be written.\n"
    );
}

/// A start whose standard output is closed when `server.ready` is written is refused: it exits
/// `1` at once, with its note, and serves nothing.
///
/// Scenario: the built program in memory, at a port the system chooses, its standard output a
/// pipe whose reader the test closes before the program starts, so that `server.ready`, its first
/// write, meets a closed pipe. Its end is waited for [`PATIENT`]: one that serves on never ends.
///
/// Expected behavior:
/// - the process ends, exiting `1`;
/// - its standard error is, asserted whole, the one note that a stream could not be written.
#[test]
fn a_start_whose_output_is_closed_at_server_ready_is_refused() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);

    let (status, err) = Spawned::start(&["--port", "0"], writer).ended(PATIENT);

    assert_eq!(status.and_then(|status| status.code()), Some(1));
    assert_eq!(
        err,
        "note: `munus` stopped on a fault of its own: a stream could not be written.\n"
    );
}
