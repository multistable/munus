// SPDX-License-Identifier: Apache-2.0
//! The one writer: the only code that writes to standard output or standard
//! error (OUT-001): a command's output, and a development server's events.
//!
//! The program, [`main`], answers a line as [`run`] does, but for a start of
//! `serve`, which it hands to the program's [`Server`] in place of printing
//! it: once the server listens, its log, [`Log`], is what it prints, from
//! `server.ready` to `server.stopped`, by a thread of the log's own, so that
//! the server never waits on its stream; a start that does not come to listen
//! prints its one refusal. A start of `front` is handed to the program's [`Front`] in the same
//! way; a front that ends in a refusal later, on what no wait mends, prints it after its log.
//!
//! In the form of JSON, the output is one line on standard output, and
//! nothing is written to standard error. In the readable form, a success is
//! rendered on standard output and a refusal on standard error, and nothing
//! else is written to either.
//!
//! A fault of the program is still answered with its line, by [`run`], the
//! outermost writer: the refusal `internal_error`, exit `1`, with the fault's
//! own text in one note on standard error and nowhere else. A start of `serve`
//! that its port, its data directory, its volume or its store keeps from listening is
//! answered so too, but with that reason ([`Error::refusal`]), whose fix is the
//! one change that clears every case of it, and the leaf's help as its next
//! action; its note says what the start met, and the change in place. Another
//! leaf that meets such a refusal, as a migration of a store a later release
//! wrote, is answered so as well, its note naming that leaf. When a
//! write itself fails, as to a closed pipe, a note goes to standard error if it
//! can, and the exit is `1`, whatever the output's class.

mod log;
mod queue;

use std::ffi::OsString;
use std::io::{IsTerminal as _, Write};
use std::process::ExitCode;
use std::sync::Arc;

use wire::{ExitClass, Outcome, Output, Refusal, Text};

pub use self::log::Log;
use crate::answer::{helped, retried};
use crate::command::Composition;
use crate::render::render;
use crate::serve::{self, Event, Logs, Ready, Server, Why};
use crate::session::front::{Front, Fronting};
use crate::shell::PROGRAM;
use crate::{
    Answered, Clock, Colour, Error, Form, HUMAN, Settings, Stream, Tree, World, answer, read,
    tree_in,
};

/// The two streams an answer is written to, each with whether it carries colour.
///
/// # Examples
///
/// ```
/// let (mut out, mut err) = (Vec::new(), Vec::new());
/// let streams = munus_cli::Streams::new((&mut out, munus_cli::Colour::Off), (&mut err, munus_cli::Colour::Off));
/// drop(streams);
/// assert!(out.is_empty() && err.is_empty());
/// ```
pub struct Streams<'s> {
    stdout: (&'s mut dyn Write, Colour),
    stderr: (&'s mut dyn Write, Colour),
}

impl<'s> Streams<'s> {
    /// Returns the streams `stdout` and `stderr`, each with its colour.
    ///
    /// # Examples
    ///
    /// ```
    /// let (mut out, mut err) = (Vec::new(), Vec::new());
    /// let _ = munus_cli::Streams::new((&mut out, munus_cli::Colour::On), (&mut err, munus_cli::Colour::Off));
    /// ```
    pub fn new(stdout: (&'s mut dyn Write, Colour), stderr: (&'s mut dyn Write, Colour)) -> Self {
        Self { stdout, stderr }
    }
}

/// Writes `answered` to `streams`: the one line, or its rendering.
///
/// # Errors
///
/// [`Error::Write`] when a stream could not be written; [`Error::Json`] when
/// the output did not become JSON, a fault of the program.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let answered = munus_cli::answer(&tree, &["describe".to_owned()], &munus_cli::Settings::default(), &munus_cli::SystemClock)?;
/// let (mut out, mut err) = (Vec::new(), Vec::new());
/// munus_cli::print(&answered, &mut munus_cli::Streams::new((&mut out, munus_cli::Colour::Off), (&mut err, munus_cli::Colour::Off)))?;
/// assert_eq!(out.iter().filter(|byte| **byte == b'\n').count(), 1);
/// assert!(err.is_empty());
/// # Ok::<(), munus_cli::Error>(())
/// ```
pub fn print(answered: &Answered, streams: &mut Streams<'_>) -> Result<(), Error> {
    let output = answered.output();
    match answered.form() {
        Form::Json => {
            let line = output.line()?;
            writeln!(streams.stdout.0, "{line}")?;
            streams.stdout.0.flush()?;
        }
        Form::Human => {
            let (stream, colour) = match output.outcome() {
                Outcome::Result { .. } => (&mut streams.stdout.0, streams.stdout.1),
                Outcome::Refusal { .. } => (&mut streams.stderr.0, streams.stderr.1),
            };
            stream.write_all(render(output, colour)?.as_bytes())?;
            stream.flush()?;
        }
    }
    Ok(())
}

/// Answers `words`, the line after the program's name, on `tree`, under
/// `settings`, with each limit kept by `clock`; writes the answer to
/// `streams`; and returns the exit status: the output's exit class, or `1`.
///
/// A fault of the program, `tree` among them, is answered with the refusal
/// `internal_error`, under the leaf's path when the line names one and
/// `munus` when it does not, with the literal retry; its own text is one note
/// on standard error. A write that fails gives `1`, with a note when one can
/// be written.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let (mut out, mut err) = (Vec::new(), Vec::new());
/// let mut streams = munus_cli::Streams::new((&mut out, munus_cli::Colour::Off), (&mut err, munus_cli::Colour::Off));
/// let words = ["describe".to_owned(), "refsued".to_owned()];
/// let status = munus_cli::run(Ok(&tree), &words, &munus_cli::Settings::default(), &munus_cli::SystemClock, &mut streams);
/// drop(streams);
/// assert_eq!(status, 3);
/// assert!(String::from_utf8(out)?.contains(r#""reason":"unknown_name""#));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn run(
    tree: Result<&Tree, Error>,
    words: &[String],
    settings: &Settings,
    clock: &dyn Clock,
    streams: &mut Streams<'_>,
) -> u8 {
    match answered(tree, words, settings, clock, streams) {
        Ok(answered) => printed(&answered, streams),
        Err(status) => status,
    }
}

/// Returns the answer to `words`, or the exit status of its fault's refusal, written.
fn answered(
    tree: Result<&Tree, Error>,
    words: &[String],
    settings: &Settings,
    clock: &dyn Clock,
    streams: &mut Streams<'_>,
) -> Result<Answered, u8> {
    (tree.clone())
        .and_then(|tree| answer(tree, words, settings, clock))
        .map_err(|fault| faulted(tree, words, settings, streams, fault))
}

/// Writes `answered`, and returns its exit class, or `1` where the write failed.
fn printed(answered: &Answered, streams: &mut Streams<'_>) -> u8 {
    match print(answered, streams) {
        Ok(()) => answered.output().exit_class().number(),
        Err(fault) => {
            note(streams, &fault);
            ExitClass::Generic.number()
        }
    }
}

/// Writes the note of `fault` and its refusal for `words`, and returns its exit class, or `1`
/// where that too failed: the reason that the leaf met, as a start refused for its port, its data
/// directory or its store, its note naming the leaf; or else `internal_error`.
fn faulted(
    tree: Result<&Tree, Error>,
    words: &[String],
    settings: &Settings,
    streams: &mut Streams<'_>,
    fault: Error,
) -> u8 {
    let lead = if fault.clone().refusal().is_some() {
        refused_lead(leaf(tree.clone(), words).as_deref())
    } else {
        FAULTED.to_owned()
    };
    noted(streams, &lead, &fault);
    match refused(tree, words, settings, fault.refusal()) {
        Ok(answered) => printed(&answered, streams),
        Err(also) => {
            note(streams, &also);
            ExitClass::Generic.number()
        }
    }
}

/// Answers `words` as [`run`] does, but serves a start of `serve` through `server`, its log
/// written to `out` with its colour: `server.ready` once the server listens, with the port its
/// listener holds, then what its start told and `issuer.unchecked` for each issuer it trusts named
/// with no `org`, then what the server tells, then `server.stopped` after a signal or a store put
/// back under it. Returns `0` once a signal stopped it and its log is written, `1` once it ended
/// itself on a store put back, and `1`, with no note, where the log's stream took nothing for its
/// bound after the stop; a start that does not come to listen is answered with
/// its fault's refusal, as [`run`] answers a fault.
fn served(
    tree: Result<&Tree, Error>,
    (words, settings, clock): (&[String], &Settings, &dyn Clock),
    (server, front, out): (&dyn Server, &dyn Front, Out),
    streams: &mut Streams<'_>,
) -> u8 {
    let answered = match answered(tree.clone(), words, settings, clock, streams) {
        Ok(answered) => answered,
        Err(status) => return status,
    };
    let world = tree.as_ref().map(|tree| tree.world().clone());
    match world
        .clone()
        .map(|world| crate::session::front::started(&answered, &world))
    {
        Ok(Ok(Some(start))) => {
            let log = Log::new(answered.form(), out);
            return fronted((front, &start, log), (tree, words, settings), streams);
        }
        Ok(Ok(None)) | Err(_) => {}
        Ok(Err(fault)) => return faulted(tree, words, settings, streams, fault),
    }
    let start = match serve::started(&answered) {
        Ok(Some(start)) => start,
        Ok(None) => return printed(&answered, streams),
        Err(fault) => return faulted(tree, words, settings, streams, fault),
    };
    let log: Arc<dyn Logs> = Arc::new(Log::new(answered.form(), out));
    let serving = match server.start(&start, Arc::clone(&log)) {
        Ok(serving) => serving,
        Err(fault) => return faulted(tree, words, settings, streams, fault),
    };
    let ready = Ready::new(&start, serving.port(), serving.a2a_port());
    let ready = Event::Ready(
        match world.map(|world| address(&world, &start, serving.port(), streams)) {
            Ok(true) => ready.found_by_port(),
            Ok(false) | Err(_) => ready,
        },
    );
    let unchecked = start.identity().unchecked();
    let stopped = (unchecked.into_iter())
        .try_for_each(|prefix| log.event(&Event::IssuerUnchecked(prefix.to_owned())))
        .and_then(|()| log.event(&ready))
        .and_then(|()| serving.serve())
        .and_then(|why| log.event(&Event::Stopped(why)).map(|()| why));
    match stopped {
        Ok(Why::Interrupted | Why::Terminated) => ExitClass::Success.number(),
        // It ended itself on a store put back, for whatever runs it to start it again; or nobody
        // read the log for a second: a note to standard error, which may be the same stream,
        // could wait on it as long, so the status alone says the log was cut.
        Ok(Why::StoreMoved) | Err(Error::Unread) => ExitClass::Generic.number(),
        Err(fault) => {
            note(streams, &fault);
            ExitClass::Generic.number()
        }
    }
}

/// Settles what is kept for the address that `start` listens at, at `port`, notes what could not be
/// done, and returns whether its token is kept there, where a command finds it by its port alone.
fn address(world: &World, start: &serve::Serve, port: u16, streams: &mut Streams<'_>) -> bool {
    match serve::settled_address(world, start, port) {
        serve::Settled::Kept => true,
        serve::Settled::Unkept => false,
        serve::Settled::Failed(said) => {
            let _ = writeln!(streams.stderr.0, "note: {said}.");
            false
        }
    }
}

/// Fronts `start` through `front`, telling `log`, and returns `0` once a signal stopped it. A
/// front that ends in a refusal has its log ended before the refusal is written, so that the
/// refusal is the last line, and no line held is lost as the program ends; where nobody read the
/// log for its bound, the status alone, `1`, says that it was cut, as at a stop.
fn fronted(
    (front, start, log): (&dyn Front, &Fronting, Log),
    (tree, words, settings): (Result<&Tree, Error>, &[String], &Settings),
    streams: &mut Streams<'_>,
) -> u8 {
    let log = Arc::new(log);
    let told: Arc<dyn Logs> = Arc::<Log>::clone(&log);
    // A note of its own, beside the one its take may have told: munus gone again since.
    match front.front(start, told, trying()) {
        Ok(_) => ExitClass::Success.number(),
        Err(Error::Unread) => ExitClass::Generic.number(),
        // The refusal, or its note, could wait on the same stream for ever.
        Err(Error::Unfronted(_)) if log.ended() == Err(Error::Unread) => {
            ExitClass::Generic.number()
        }
        Err(fault) => faulted(tree, words, settings, streams, fault),
    }
}

/// A log's stream, with its colour.
type Out = (Box<dyn Write + Send>, Colour);

/// Returns what writes the note that a command tries again after the server's address refused
/// its connection: once, on standard error, as `note: <sentence>`, so that neither a person nor
/// an agent watches silence; the one output on standard output is unchanged. A command has one;
/// a start of `front` has one more, for a munus that goes before its log opens.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: this is the one writer, here of the one note that a command tries again"
)]
fn trying() -> Arc<crate::command::Noting> {
    let told = std::sync::atomic::AtomicBool::new(false);
    Arc::new(move |sentence: &str| {
        if !told.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let _ = writeln!(std::io::stderr(), "note: {sentence}");
        }
    })
}

/// What a note of a fault of the program says before the fault's own text.
const FAULTED: &str = "`munus` stopped on a fault of its own";

/// What a note of a start refused for its port, its data directory or its store says before what
/// the start met: no fault of the program's.
const UNSTARTED: &str = "`munus serve` did not start";

/// Returns what the note of a refusal that the leaf at `path` met says before what it met, no
/// fault of the program's: that `munus serve` did not start, for a start; that `munus <path>` was
/// refused, for any other leaf, as a migration; and that `munus` was refused, where the line named
/// no leaf.
fn refused_lead(path: Option<&str>) -> String {
    match path {
        Some(serve::PATH) => UNSTARTED.to_owned(),
        Some(path) => format!("`{PROGRAM} {path}` was refused"),
        None => format!("`{PROGRAM}` was refused"),
    }
}

/// Returns the path of the leaf that `words` name on `tree`, where they name one.
fn leaf(tree: Result<&Tree, Error>, words: &[String]) -> Option<String> {
    let read = tree.ok().and_then(|tree| read(tree, words).ok())?;
    read.call()
        .map(|(command, _)| command.leaf().path.as_str().to_owned())
}

/// Writes the note of `fault`, a fault of the program, on standard error.
fn note(streams: &mut Streams<'_>, fault: &Error) {
    noted(streams, FAULTED, fault);
}

/// Writes `lead`, then the text of `fault`, as one note on standard error; a note that cannot be
/// written has no reader left.
fn noted(streams: &mut Streams<'_>, lead: &str, fault: &Error) {
    let _ = writeln!(streams.stderr.0, "note: {lead}: {fault}.");
}

/// Returns the answer to a line that met a fault: `refusal`, a start's, with the leaf's help; or,
/// where it is none, the refusal `internal_error`, with its retry; each with the arguments when the
/// line was read.
fn refused(
    tree: Result<&Tree, Error>,
    words: &[String],
    settings: &Settings,
    refusal: Option<Refusal>,
) -> Result<Answered, Error> {
    let read = tree.ok().and_then(|tree| read(tree, words).ok());
    let call = read.as_ref().and_then(|read| read.call());
    let command = call.map_or(PROGRAM, |(command, _)| command.leaf().path.as_str());
    let args = call.map(|(_, args)| args.clone());
    let human = words
        .iter()
        .take_while(|word| *word != "--")
        .any(|word| word == HUMAN);
    let form = if human {
        Some(Form::Human)
    } else {
        settings.form().ok().flatten()
    };
    let (outcome, next_actions) = match refusal {
        Some(refusal) => helped(command, args, refusal)?,
        None => retried(command, args, Refusal::internal_error(), words)?,
    };
    let output = Output::new(Text::new(command)?, outcome, next_actions)?;
    Ok(Answered::new(output, form.unwrap_or(Form::Json)))
}

/// Runs the program of the release `release`, as its host states it: answers `words` on the
/// program's tree, with the variables that `variable` gives and each limit kept by `clock`, writes the
/// answer to standard output and standard error, and returns the exit status
/// that [`run`] gives; but serves a start of `serve` through `server`, the
/// program's composition, writing the server's [`Log`] to standard output in
/// its place, and returns `0` once a signal stopped it and `1` once it ended itself; and fronts a start of `front` through
/// `front`, the program's connector, writing its log in the same way.
///
/// A word that is not UTF-8 is read with each byte it cannot spell replaced.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: this is the one writer of the one output, and of the one note of a fault"
)]
pub fn main(
    release: &'static str,
    words: impl IntoIterator<Item = OsString>,
    variable: impl Fn(&str) -> Option<OsString>,
    clock: &dyn Clock,
    server: &'static dyn Server,
    front: &'static dyn Front,
) -> ExitCode {
    let words: Vec<String> = words
        .into_iter()
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let settings = Settings::read(variable);
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    let colours = [stdout.is_terminal(), stderr.is_terminal()].map(|terminal| {
        settings.colour(if terminal {
            Stream::Terminal
        } else {
            Stream::Other
        })
    });
    // Each write takes the stream's lock for itself, as the log's writer does from its thread,
    // so neither stream is held locked while a server runs.
    let (mut stdout, mut stderr) = (stdout, stderr);
    let [stdout_colour, stderr_colour] = colours;
    let mut streams = Streams::new((&mut stdout, stdout_colour), (&mut stderr, stderr_colour));
    let world = World::system_noting(Some(trying()))
        .serving(server as &'static dyn Composition)
        .releasing(release);
    let tree = tree_in(world);
    let out: Box<dyn Write + Send> = Box::new(std::io::stdout());
    let status = served(
        tree.as_ref().map_err(Clone::clone),
        (&words, &settings, clock),
        (server, front, (out, stdout_colour)),
        &mut streams,
    );
    ExitCode::from(status)
}

#[cfg(test)]
mod tests {
    mod refused;

    use super::refused_lead;

    /// The note of a refusal a leaf met names that leaf, and a start's says it did not start.
    ///
    /// Scenario: the lead for a refusal met by `serve`, by `migrate`, by `config check`, and
    /// where the line named no leaf.
    ///
    /// Expected behavior:
    /// - `serve`'s is `` `munus serve` did not start ``;
    /// - `migrate`'s is `` `munus migrate` was refused ``;
    /// - `config check`'s is `` `munus config check` was refused ``;
    /// - with no leaf it is `` `munus` was refused ``.
    #[test]
    fn a_refusal_s_lead_names_its_leaf() {
        assert_eq!(refused_lead(Some("serve")), "`munus serve` did not start");
        assert_eq!(refused_lead(Some("migrate")), "`munus migrate` was refused");
        assert_eq!(
            refused_lead(Some("config check")),
            "`munus config check` was refused"
        );
        assert_eq!(refused_lead(None), "`munus` was refused");
    }
}
