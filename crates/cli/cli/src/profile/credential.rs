// SPDX-License-Identifier: Apache-2.0
//! Where a served munus's credential comes from, as the profile says: `MUNUS_TOKEN` where it is
//! set, else what the profile's `credential` command prints on its standard output, one line. The
//! command is run with no shell, its words as the profile gives them, its standard input closed
//! and its standard error unread; once in a process, at the first call that needs it, and once
//! more where the server does not take what it printed, as a credential may lapse between its
//! minting and its use. It is kept in the process's memory alone ([`Fetched`]).
//!
//! A credential is never printed, logged, written to a file or put in a program's arguments: a
//! refusal names where it came from and why it is unusable, never what was printed, and its
//! `Debug` shows none of it.
//!
//! The command is bounded in time as in length: it runs in a process group of its own, and where
//! it has not printed its credential and ended within the profile's `credential_wait`, the whole
//! group is killed, a program it left holding its output too, and the line is refused. The group is
//! killed by the program `kill`, since the standard library signals one process and never a group;
//! the command itself is killed by the standard library besides, where `kill` cannot start.

use std::ffi::OsString;
use std::fmt;
use std::io::Read as _;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use wire::{Refusal, Text};

use super::{CREDENTIAL, Source, TOKEN};
use crate::bound::cut;

/// The longest credential, in bytes, as `credential_unusable` says: the client's longest token,
/// 8 KiB, so that none is sent that a server must refuse with a 431.
const LONGEST: usize = client::Client::LONGEST_TOKEN;

/// The most bytes read from a command: a credential of [`LONGEST`] and the end of its line,
/// `\r\n`; one more byte is more than a credential, and the command is ended there.
const READ: usize = LONGEST + 2;

/// Returns why a command whose first word names no program gave no credential: the profile's `file`
/// and key that hold the word, and what it must be; never the word, which may be the credential
/// itself.
fn no_program(file: &Path) -> String {
    format!(
        "the first word of `{CREDENTIAL}` in `{}` names no program: it must be one, by its path or its name on `PATH`, and never the credential itself",
        cut(&file.to_string_lossy())
    )
}

/// How often a command that has closed its output is looked at again, until it ends or its time
/// runs out.
const LOOK: Duration = Duration::from_millis(10);

/// A served munus's credential, as this process got it, and where it came from.
#[derive(Clone)]
pub(crate) struct Got {
    /// The credential, never printed.
    text: String,
    /// Where it came from.
    source: Source,
    /// The most seconds its command may run, which it is run again within.
    wait: u16,
}

impl Got {
    /// Returns the credential, which a call carries after `Bearer`, and nothing prints.
    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns where it came from, as a refusal names it ([`Source::shown`]), cut; never the
    /// credential.
    ///
    /// # Errors
    ///
    /// A fault where the program's name is no text.
    pub(crate) fn source(&self) -> Result<Text, wire::Error> {
        Text::new(&cut(self.source.shown()))
    }
}

impl fmt::Debug for Got {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Got")
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

/// What a process keeps of the credential its profile's command printed: none until a call needs
/// it; then the credential and whether the command has run again since.
#[derive(Default)]
pub(crate) struct Fetched(Mutex<Option<(Got, Runs)>>);

impl fmt::Debug for Fetched {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Fetched").finish_non_exhaustive()
    }
}

/// How many times a process ran its profile's command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Runs {
    /// Once, at the first call that needed it.
    Once,
    /// Again, once the server did not take what it printed first.
    Twice,
}

/// Why no credential was got: where it came from, and why it gave none that a call can carry.
#[derive(Debug)]
pub(crate) struct Ungot {
    /// Where it came from.
    source: Source,
    /// Why it gave none, in words; never what it printed.
    why: String,
}

impl Ungot {
    /// Returns the refusal `credential_unusable`, naming where it came from and why.
    ///
    /// # Errors
    ///
    /// A fault where the program's name is no text.
    pub(crate) fn refusal(self) -> Result<Refusal, wire::Error> {
        Ok(Refusal::credential_unusable(
            &Text::new(&cut(self.source.shown()))?,
            &Text::new(&self.why)?,
        ))
    }
}

/// Returns the credential from `source`: what `variable` holds as `MUNUS_TOKEN`, or what the
/// command printed within `wait` seconds, run at the first call of the process alone and kept in
/// `fetched`.
///
/// # Errors
///
/// [`Ungot`] where the command or the variable gave none that a call can carry.
pub(crate) fn got(
    source: &Source,
    wait: u16,
    variable: &dyn Fn(&str) -> Option<OsString>,
    fetched: &Fetched,
) -> Result<Got, Ungot> {
    match source {
        Source::Variable => {
            let set = variable(TOKEN).unwrap_or_default();
            let text = usable(set.as_encoded_bytes()).map_err(|unusable| Ungot {
                source: source.clone(),
                why: unusable.held().to_owned(),
            })?;
            Ok(Got {
                text,
                source: source.clone(),
                wait,
            })
        }
        Source::Command { words, .. } => {
            let mut kept = (fetched.0.lock()).unwrap_or_else(PoisonError::into_inner);
            if let Some((got, _)) = kept.as_ref() {
                return Ok(got.clone());
            }
            let got = fetch(source, words, wait)?;
            *kept = Some((got.clone(), Runs::Once));
            Ok(got)
        }
    }
}

/// Returns the credential a call goes out with where `got` was got before: the last its command
/// printed in this process, kept in `fetched`; `got` itself where it came from `MUNUS_TOKEN`.
pub(crate) fn latest(got: &Got, fetched: &Fetched) -> Got {
    let kept = fetched.0.lock().unwrap_or_else(PoisonError::into_inner);
    match (&got.source, kept.as_ref()) {
        (Source::Command { .. }, Some((last, _))) => last.clone(),
        (Source::Command { .. } | Source::Variable, _) => got.clone(),
    }
}

/// Returns the credential got again for a call the server did not take `got` for: what the
/// profile's command prints, run once more where it has run once in this process, kept in
/// `fetched`; none where it came from `MUNUS_TOKEN`, which holds the same, or where the command
/// has run again already.
///
/// # Errors
///
/// [`Ungot`] where the command, run again, gave none that a call can carry.
pub(crate) fn again(got: &Got, fetched: &Fetched) -> Result<Option<Got>, Ungot> {
    renewed(got, fetched, &fetch)
}

/// Runs a command, as [`fetch`] does: of its source, its words and its time.
type Fetch<'run> = dyn Fn(&Source, &[String], u16) -> Result<Got, Ungot> + 'run;

/// Returns the credential got again for `got`, as [`again`] says, the command run by `fetching`.
///
/// # Errors
///
/// [`Ungot`] where `fetching` gave none that a call can carry.
fn renewed(got: &Got, fetched: &Fetched, fetching: &Fetch<'_>) -> Result<Option<Got>, Ungot> {
    let Source::Command { words, .. } = &got.source else {
        return Ok(None);
    };
    let mut kept = (fetched.0.lock()).unwrap_or_else(PoisonError::into_inner);
    match kept.as_ref() {
        Some((_, Runs::Twice)) => Ok(None),
        Some((_, Runs::Once)) | None => {
            let again = fetching(&got.source, words, got.wait)?;
            *kept = Some((again.clone(), Runs::Twice));
            Ok(Some(again))
        }
    }
}

/// Runs the command `words` names, the program first, in a process group of its own, and returns
/// the credential it printed, once it has closed its output and ended, within `wait` seconds.
///
/// # Errors
///
/// [`Ungot`] where it could not be started, printed more than a credential, did not end within
/// `wait` seconds, did not exit with 0, or printed no credential that a call can carry. Each but the
/// first kills its group.
fn fetch(source: &Source, words: &[String], wait: u16) -> Result<Got, Ungot> {
    let fail = |why: &str| Ungot {
        source: source.clone(),
        why: why.to_owned(),
    };
    let Some((program, arguments)) = words.split_first() else {
        return Err(fail("it names no program"));
    };
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    grouped(&mut command);
    let mut child = command.spawn().map_err(|error| match source {
        Source::Command {
            found: false, file, ..
        } => fail(&no_program(file)),
        Source::Command { found: true, .. } | Source::Variable => {
            fail(&format!("it could not be started: {}", error.kind()))
        }
    })?;
    let (told, heard) = mpsc::channel();
    if let Some(stdout) = child.stdout.take() {
        let printing = told.clone();
        thread::spawn(move || {
            let mut printed = Vec::new();
            let read = stdout.take(READ as u64 + 1).read_to_end(&mut printed);
            let _gone = printing.send(Heard::Printed(printed, read.is_ok()));
        });
    }
    timed(told, wait);
    let late = || fail(&format!("it did not end within {}", seconds(wait)));
    let (printed, read) = match heard.recv() {
        Ok(Heard::Printed(printed, read)) => (printed, read),
        Ok(Heard::Late) | Err(_) => {
            ended(&mut child);
            return Err(late());
        }
    };
    if printed.len() > READ {
        ended(&mut child);
        return Err(fail("it printed more than 8 KiB"));
    }
    let Some(status) = exited(&mut child, &heard) else {
        ended(&mut child);
        return Err(late());
    };
    if !read {
        return Err(fail("its standard output could not be read"));
    }
    match status.code() {
        Some(0) => {}
        Some(code) => return Err(fail(&format!("it exited with the status {code}"))),
        None => return Err(fail("it was stopped by a signal")),
    }
    let text = usable(&printed).map_err(|unusable| fail(unusable.printed()))?;
    Ok(Got {
        text,
        source: source.clone(),
        wait,
    })
}

/// What a command's run tells its reader.
enum Heard {
    /// What it printed on its standard output, up to one byte past [`READ`], once it closed it;
    /// and whether it was read without a fault.
    Printed(Vec<u8>, bool),
    /// Its time ran out.
    Late,
}

/// Tells `told` that the time ran out, once `wait` seconds have passed, on a thread of its own: a
/// wait on a channel that nothing sends on is the clock, so that none is read.
fn timed(told: Sender<Heard>, wait: u16) {
    thread::spawn(move || {
        let (_kept, never) = mpsc::channel::<()>();
        let _waited = never.recv_timeout(Duration::from_secs(u64::from(wait)));
        let _gone = told.send(Heard::Late);
    });
}

/// Returns how `child` ended, once it has closed its output: looked at every [`LOOK`] until it
/// ends, since a command may close its output before it ends; none where `heard` says its time ran
/// out first, or it cannot be waited for.
fn exited(child: &mut Child, heard: &Receiver<Heard>) -> Option<ExitStatus> {
    loop {
        if let Some(status) = child.try_wait().ok()? {
            return Some(status);
        }
        match heard.recv_timeout(LOOK) {
            Err(RecvTimeoutError::Timeout) | Ok(Heard::Printed(..)) => {}
            Ok(Heard::Late) | Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
}

/// Says `wait` seconds in words.
fn seconds(wait: u16) -> String {
    if wait == 1 {
        "1 second".to_owned()
    } else {
        format!("{wait} seconds")
    }
}

/// Starts the command in a process group of its own, whose id is its own, so that one signal ends
/// it with every program it started.
#[cfg(unix)]
fn grouped(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    command.process_group(0);
}

/// A system that is not Unix's has no process group to start the command in.
#[cfg(not(unix))]
const fn grouped(_: &mut Command) {}

/// Kills `child` with every program of its group, a program it left holding its output among
/// them, and waits for its end: the group by the program `kill`, and the command by the standard
/// library besides, where `kill` cannot start.
fn ended(child: &mut Child) {
    #[cfg(unix)]
    {
        let _killed = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _killed = child.kill();
    let _ended = child.wait();
}

/// Why a text is no credential that a call can carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unusable {
    /// It holds nothing but white space.
    Nothing,
    /// It holds more than one line.
    Lines,
    /// It holds a space, a control or a character beyond ASCII.
    Character,
    /// It holds more than [`LONGEST`] bytes.
    Long,
}

impl Unusable {
    /// Says why, of what a command printed.
    const fn printed(self) -> &'static str {
        match self {
            Self::Nothing => "it printed nothing",
            Self::Lines => "it printed more than one line",
            Self::Character => "it printed a space, a control or a character beyond ASCII",
            Self::Long => "it printed more than 8 KiB",
        }
    }

    /// Says why, of what a variable holds.
    const fn held(self) -> &'static str {
        match self {
            Self::Nothing => "it holds nothing but white space",
            Self::Lines => "it holds more than one line",
            Self::Character => "it holds a space, a control or a character beyond ASCII",
            Self::Long => "it holds more than 8 KiB",
        }
    }
}

/// Returns the credential `text` holds: one line of visible ASCII, at most [`LONGEST`] bytes, the
/// white space around it left out, as a command prints it with a newline after.
///
/// # Errors
///
/// [`Unusable`], why it holds none.
pub(crate) fn usable(text: &[u8]) -> Result<String, Unusable> {
    let trimmed = text.trim_ascii();
    if trimmed.is_empty() {
        return Err(Unusable::Nothing);
    }
    if trimmed.len() > LONGEST {
        return Err(Unusable::Long);
    }
    if trimmed.iter().any(|byte| matches!(byte, b'\n' | b'\r')) {
        return Err(Unusable::Lines);
    }
    if !trimmed.iter().all(u8::is_ascii_graphic) {
        return Err(Unusable::Character);
    }
    String::from_utf8(trimmed.to_vec()).map_err(|_| Unusable::Character)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{Fetched, Got, LONGEST, Runs, Source, Unusable, renewed, usable};

    /// A credential is at most 8 KiB, the white space around it aside.
    ///
    /// Scenario: `usable` of a credential of 8,192 bytes and a newline, and of one of 8,193.
    ///
    /// Expected behavior:
    /// - 8,192 bytes are the credential;
    /// - 8,193 are `Long`.
    #[test]
    fn a_credential_is_at_most_8_kib() {
        let longest = "a".repeat(LONGEST);

        assert_eq!(
            usable(format!("{longest}\n").as_bytes()),
            Ok(longest.clone())
        );
        assert_eq!(
            usable(format!("{longest}a\n").as_bytes()),
            Err(Unusable::Long)
        );
    }

    /// A command runs once in a process, and once more where the server did not take what it
    /// printed; never a third time, however many calls the server refuses after.
    ///
    /// Scenario: a credential its command printed, run once; then got again three times, as three
    /// calls each refused 401 ask, by a command that counts its runs.
    ///
    /// Expected behavior:
    /// - the first gives a credential, and the next two none;
    /// - the command ran once more alone.
    #[test]
    fn a_command_runs_once_and_once_more_in_a_process() {
        let source = Source::Command {
            words: vec!["issuer".to_owned()],
            found: true,
            file: "profile.toml".into(),
        };
        let got = Got {
            text: "first".to_owned(),
            source: source.clone(),
            wait: 30,
        };
        let fetched = Fetched::default();
        *fetched.0.lock().unwrap() = Some((got.clone(), Runs::Once));
        let runs = Cell::new(0);
        let fetching = |source: &Source, _: &[String], wait| {
            runs.set(runs.get() + 1);
            Ok(Got {
                text: "again".to_owned(),
                source: source.clone(),
                wait,
            })
        };

        let renewals: Vec<bool> = (0..3)
            .map(|_| renewed(&got, &fetched, &fetching).unwrap().is_some())
            .collect();

        assert_eq!(renewals, [true, false, false]);
        assert_eq!(runs.get(), 1);
    }

    /// A credential is one line of visible ASCII, the white space around it left out; anything
    /// else is none, for the reason it gives.
    ///
    /// Scenario: what a command may print: a credential and a newline; one with a carriage return
    /// and spaces around it; nothing; white space alone; two lines; one with a space inside; one
    /// with a control; one with a letter beyond ASCII; and bytes that are no UTF-8.
    ///
    /// Expected behavior:
    /// - the first two are the credential, with nothing around it;
    /// - nothing and white space alone are `Nothing`;
    /// - two lines are `Lines`;
    /// - a space, a control, a letter beyond ASCII and bytes that are no UTF-8 are `Character`.
    #[test]
    fn a_credential_is_one_line_of_visible_ascii() {
        assert_eq!(usable(b"abc.def_1\n"), Ok("abc.def_1".to_owned()));
        assert_eq!(usable(b"  abc.def_1\r\n"), Ok("abc.def_1".to_owned()));
        assert_eq!(usable(b""), Err(Unusable::Nothing));
        assert_eq!(usable(b" \n\t"), Err(Unusable::Nothing));
        assert_eq!(usable(b"abc\ndef\n"), Err(Unusable::Lines));
        assert_eq!(usable(b"abc def"), Err(Unusable::Character));
        assert_eq!(usable(b"abc\x07def"), Err(Unusable::Character));
        assert_eq!(usable("abcé".as_bytes()), Err(Unusable::Character));
        assert_eq!(usable(&[0x61, 0xff, 0x62]), Err(Unusable::Character));
    }
}
