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

use std::ffi::OsString;
use std::fmt;
use std::io::Read as _;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

use wire::{Refusal, Text};

use super::{Source, TOKEN};
use crate::bound::cut;

/// The longest credential read from a command, in bytes, as `credential_unusable` says: 16 KiB,
/// far past any issuer's.
const LONGEST: usize = 16 * 1024;

/// A served munus's credential, as this process got it, and where it came from.
#[derive(Clone)]
pub(crate) struct Got {
    /// The credential, never printed.
    text: String,
    /// Where it came from.
    source: Source,
}

impl Got {
    /// Returns the credential, which a call carries after `Bearer`, and nothing prints.
    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns where it came from, as a refusal names it: `MUNUS_TOKEN`, or the command's program,
    /// cut; never the credential.
    ///
    /// # Errors
    ///
    /// A fault where the program's name is no text.
    pub(crate) fn source(&self) -> Result<Text, wire::Error> {
        source(&self.source)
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
            &source(&self.source)?,
            &Text::new(&self.why)?,
        ))
    }
}

/// Returns the credential from `source`: what `variable` holds as `MUNUS_TOKEN`, or what the
/// command printed, run at the first call of the process alone and kept in `fetched`.
///
/// # Errors
///
/// [`Ungot`] where the command or the variable gave none that a call can carry.
pub(crate) fn got(
    source: &Source,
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
            })
        }
        Source::Command(words) => {
            let mut kept = (fetched.0.lock()).unwrap_or_else(PoisonError::into_inner);
            if let Some((got, _)) = kept.as_ref() {
                return Ok(got.clone());
            }
            let got = fetch(source, words)?;
            *kept = Some((got.clone(), Runs::Once));
            Ok(got)
        }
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
    let Source::Command(words) = &got.source else {
        return Ok(None);
    };
    let mut kept = (fetched.0.lock()).unwrap_or_else(PoisonError::into_inner);
    match kept.as_ref() {
        Some((_, Runs::Twice)) => Ok(None),
        Some((_, Runs::Once)) | None => {
            let again = fetch(&got.source, words)?;
            *kept = Some((again.clone(), Runs::Twice));
            Ok(Some(again))
        }
    }
}

/// Returns what `source` is named as in a refusal: `MUNUS_TOKEN`, or the command's program, cut.
fn source(source: &Source) -> Result<Text, wire::Error> {
    match source {
        Source::Variable => Text::new(TOKEN),
        Source::Command(words) => Text::new(&cut(words.first().map_or("", String::as_str))),
    }
}

/// Runs the command `words` names, the program first, and returns the credential it printed.
///
/// # Errors
///
/// [`Ungot`] where it could not be started, did not exit with 0, or printed no credential that a
/// call can carry.
fn fetch(source: &Source, words: &[String]) -> Result<Got, Ungot> {
    let fail = |why: &str| Ungot {
        source: source.clone(),
        why: why.to_owned(),
    };
    let Some((program, arguments)) = words.split_first() else {
        return Err(fail("it names no program"));
    };
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| fail(&format!("it could not be started: {}", error.kind())))?;
    let mut printed = Vec::new();
    let read = (child.stdout.take())
        .map(|stdout| stdout.take(LONGEST as u64 + 1).read_to_end(&mut printed));
    if printed.len() > LONGEST {
        let _killed = child.kill();
        let _ended = child.wait();
        return Err(fail("it printed more than 16 KiB"));
    }
    let status = (child.wait()).map_err(|_| fail("it could not be waited for"))?;
    if !matches!(read, Some(Ok(_))) {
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
    })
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
}

impl Unusable {
    /// Says why, of what a command printed.
    const fn printed(self) -> &'static str {
        match self {
            Self::Nothing => "it printed nothing",
            Self::Lines => "it printed more than one line",
            Self::Character => "it printed a space, a control or a character beyond ASCII",
        }
    }

    /// Says why, of what a variable holds.
    const fn held(self) -> &'static str {
        match self {
            Self::Nothing => "it holds nothing but white space",
            Self::Lines => "it holds more than one line",
            Self::Character => "it holds a space, a control or a character beyond ASCII",
        }
    }
}

/// Returns the credential `text` holds: one line of visible ASCII, the white space around it
/// left out, as a command prints it with a newline after.
///
/// # Errors
///
/// [`Unusable`], why it holds none.
pub(crate) fn usable(text: &[u8]) -> Result<String, Unusable> {
    let trimmed = text.trim_ascii();
    if trimmed.is_empty() {
        return Err(Unusable::Nothing);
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
    use super::{Unusable, usable};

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
