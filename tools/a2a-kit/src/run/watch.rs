// SPDX-License-Identifier: Apache-2.0
//! What the run waits for, munus watched the while, on both sides of its container: inside, that
//! munus says it is ready, and that the kit ends; outside, that the container starts, and that the
//! kit ends. Each look asks first whether munus, or its container, has ended, and what came is
//! believed only once that is asked again, so that a munus that is gone is said within moments, by
//! its own last words, and no report is read of a run that it did not outlive.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::ending::Ending;

/// The longest the kit's run may take, in minutes: past it, a case waits on what never comes, and
/// the run has no result. A whole run takes about three minutes.
const LIMIT: u32 = 15;

/// The longest munus may take to say that it is ready, and the kit's script to be given its card.
pub const START: Duration = Duration::from_mins(2);

/// How long one look of munus's container at munus's own process is from the next.
const LOOK: Duration = Duration::from_millis(100);

/// The exit of the kit's script where no card was served: none of pytest's own, nor Docker's.
pub const NO_CARD: i32 = 64;

/// A process whose end the run looks for: munus's own, which `serve` started.
pub trait Exits {
    /// Returns how it ended, where it has.
    fn exited(&mut self) -> Option<String>;
}

/// munus's own process, as `serve` started it. No test starts one: a unit test names no process
/// (`TEST-002`), and the tool has no library through which a test of `tests/` could reach this.
impl Exits for Child {
    fn exited(&mut self) -> Option<String> {
        match self.try_wait() {
            Ok(status) => status.map(|status| status.to_string()),
            Err(error) => Some(error.to_string()),
        }
    }
}

/// Watches `server`, munus's process, while the kit runs, a `pause` between two looks, until
/// something is `heard`: what `serve` does once munus is ready.
///
/// # Errors
///
/// How munus ended, where it did; else how the agent did.
pub fn watched(
    server: &mut dyn Exits,
    heard: &Receiver<Heard>,
    pause: &mut dyn FnMut(Duration),
) -> Result<(), Ending> {
    while_it_runs(pause, &mut || server.exited(), &mut || {
        heard.try_recv().ok()
    })
}

/// What munus's container hears while the kit runs.
pub enum Heard {
    /// How the agent that answers the kit's scenarios ended.
    Agent(Result<(), Ending>),
    /// The run closed the container's input: the kit has ended.
    KitEnded,
}

/// Waits for munus's first line, which `said` gives, for at most [`START`]; `ended` says how
/// munus's process ended, where it has.
///
/// # Errors
///
/// That munus ended before it served, or said nothing in that time.
pub fn first_line(
    pause: &mut dyn FnMut(Duration),
    ended: &mut dyn FnMut() -> Option<String>,
    said: &mut dyn FnMut() -> Option<String>,
) -> Result<String, Ending> {
    let looks = u32::try_from(START.as_millis() / LOOK.as_millis()).unwrap_or(u32::MAX);
    let mut gone =
        || ended().map(|how| Ending::Unserved(format!("munus ended before it served, {how}")));
    until(looks, &mut || pause(LOOK), &mut gone, said)?.ok_or(Ending::NoCard)
}

/// Waits, while the kit runs, until something is `heard`: that the kit has ended, or how the agent
/// did; `ended` says how munus's process ended, where it has. The run sets the limit, not this.
///
/// # Errors
///
/// How munus ended, where it did, whatever was heard of it; else how the agent did.
pub fn while_it_runs(
    pause: &mut dyn FnMut(Duration),
    ended: &mut dyn FnMut() -> Option<String>,
    heard: &mut dyn FnMut() -> Option<Heard>,
) -> Result<(), Ending> {
    let mut gone =
        || ended().map(|how| Ending::Stopped(format!("munus ended during the run, {how}")));
    let came = until(u32::MAX, &mut || pause(LOOK), &mut gone, heard);
    match outlived(came, &mut || gone().map_or(Ok(()), Err))? {
        Some(Heard::Agent(came)) => came,
        Some(Heard::KitEnded) | None => Ok(()),
    }
}

/// munus's container, as the run started it: its `docker run`, and the log that holds its words.
pub struct Served<'a> {
    /// The container's `docker run`, which ends as the container does.
    pub child: &'a mut Child,
    /// The container's standard error.
    pub log: &'a Path,
}

impl Served<'_> {
    /// Returns how the container ended, where it has.
    fn ended(&mut self) -> Option<Ending> {
        match self.child.try_wait() {
            Ok(None) => None,
            Ok(Some(status)) => Some(self.told(status)),
            Err(error) => Some(Ending::Machine(error.to_string())),
        }
    }

    /// Returns what the container said as it ended with `status`.
    fn told(&self, status: ExitStatus) -> Ending {
        let log = std::fs::read_to_string(self.log).unwrap_or_default();
        Ending::told(status.code(), &status.to_string(), &log)
    }

    /// Waits, for a minute at most, until the container `name` runs: the kit's container joins its
    /// loopback, which only a running container has.
    ///
    /// # Errors
    ///
    /// How the container ended before it was seen to run, or that it did not start in that time.
    pub fn running(&mut self, name: &str) -> Result<(), Ending> {
        until(
            240,
            &mut || pause(Duration::from_millis(250)),
            &mut || self.ended(),
            &mut || {
                let state = Command::new("docker")
                    .args(["inspect", "--format", "{{.State.Running}}", name])
                    .output();
                state
                    .is_ok_and(|state| String::from_utf8_lossy(&state.stdout).trim() == "true")
                    .then_some(())
            },
        )?
        .ok_or_else(|| {
            Ending::Machine(format!(
                "munus's container, `{name}`, did not start within a minute"
            ))
        })
    }

    /// Asks munus's container, once the kit has ended, whether munus still ran: its input is
    /// closed, at which it looks at munus once more and ends, by its exit.
    fn asked(&mut self) -> Result<(), Ending> {
        drop(self.child.stdin.take());
        let ended = until(
            120,
            &mut || pause(Duration::from_millis(250)),
            &mut || None,
            &mut || self.child.try_wait().transpose(),
        )?;
        match ended {
            Some(Ok(status)) if status.success() => Ok(()),
            Some(Ok(status)) => Err(self.told(status)),
            Some(Err(error)) => Err(Ending::Machine(error.to_string())),
            None => Err(Ending::Machine(
                "munus's container did not say, within half a minute of the kit's end, whether munus still ran"
                    .to_owned(),
            )),
        }
    }

    /// Runs the kit's `command`, its container named `name`, its lines passed on to standard error
    /// as they come, for at most [`LIMIT`] minutes: past it the container is removed, and the case
    /// that was running is named. Then asks whether munus still ran.
    ///
    /// # Errors
    ///
    /// How munus or its container ended, where either did; that the kit did not start; that no
    /// card was served; or that the limit passed.
    #[expect(
        clippy::disallowed_methods,
        reason = "OUT-001: the kit's own lines, as they come"
    )]
    pub fn kit(&mut self, command: &mut Command, name: &str) -> Result<(), Ending> {
        let mut child = command.stdout(Stdio::piped()).spawn().map_err(|error| {
            Ending::Machine(format!("the kit's container did not start: {error}"))
        })?;
        let stdout = child.stdout.take();
        let running = Arc::new(Mutex::new(String::new()));
        let seen = Arc::clone(&running);
        let reader = std::thread::spawn(move || {
            if let Some(mut stdout) = stdout {
                passed_on(&mut stdout, &mut std::io::stderr(), &seen);
            }
        });
        let came = until(
            LIMIT * 60,
            &mut || pause(Duration::from_secs(1)),
            &mut || self.ended(),
            &mut || child.try_wait().transpose(),
        );
        removed(name);
        let _ = child.wait();
        let _ = reader.join();
        match outlived(came, &mut || self.asked())? {
            // The kit's own exit tells only that a case failed; the report, read next, says which.
            Some(Ok(status)) if status.code() == Some(NO_CARD) => Err(Ending::NoCard),
            Some(Ok(_)) => Ok(()),
            Some(Err(error)) => Err(Ending::Machine(error.to_string())),
            None => {
                let line = running
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                Err(Ending::NoResult(format!(
                    "the kit ran past its limit of {LIMIT} minutes, and was stopped in the case `{}`",
                    line.split_whitespace().next().unwrap_or("none named")
                )))
            }
        }
    }
}

/// Removes the container `name`, where there is one.
pub fn removed(name: &str) {
    let _ = Command::new("docker")
        .args(["rm", "--force", name])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Passes what comes `from` the kit on `to` the run's own lines as it comes, and keeps in
/// `running` the line not yet ended. pytest names a case when it starts and ends the line when it
/// has run, so that line is the case running; where the kit is stopped within it, it is ended
/// here, since the tool's own last line is found by how it opens.
fn passed_on(from: &mut dyn Read, to: &mut dyn Write, running: &Mutex<String>) {
    let mut buffer = [0_u8; 4096];
    let mut unfinished = false;
    while let Ok(read) = from.read(&mut buffer) {
        let Some(came) = buffer.get(..read).filter(|came| !came.is_empty()) else {
            break;
        };
        let _ = to.write_all(came);
        unfinished = !came.ends_with(b"\n");
        let mut line = running.lock().unwrap_or_else(PoisonError::into_inner);
        line.push_str(&String::from_utf8_lossy(came));
        if let Some(end) = line.rfind('\n') {
            line.drain(..=end);
        }
    }
    if unfinished {
        let _ = to.write_all(b"\n");
    }
}

/// Returns what a wait came to, `came`, once munus is `asked` after: one that did not outlive the
/// wait is what happened, whatever came. A wait that ended in an ending has asked already.
fn outlived<T>(
    came: Result<Option<T>, Ending>,
    asked: &mut dyn FnMut() -> Result<(), Ending>,
) -> Result<Option<T>, Ending> {
    let came = came?;
    asked()?;
    Ok(came)
}

/// Looks, `looks` times at most and with a `pause` after each, whether munus's container has
/// `ended`, and then whether what is waited for `came`, which it returns; none where the looks ran
/// out.
fn until<T>(
    looks: u32,
    pause: &mut dyn FnMut(),
    ended: &mut dyn FnMut() -> Option<Ending>,
    came: &mut dyn FnMut() -> Option<T>,
) -> Result<Option<T>, Ending> {
    for _ in 0..looks {
        if let Some(ending) = ended() {
            return Err(ending);
        }
        if let Some(came) = came() {
            return Ok(Some(came));
        }
        pause();
    }
    Ok(None)
}

/// Waits `long` between two looks: what every wait here is given but a test's.
#[expect(
    clippy::disallowed_methods,
    reason = "the pause between two looks at a container or a process, which has no bell"
)]
pub fn pause(long: Duration) {
    std::thread::sleep(long);
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use std::sync::mpsc::channel;

    use super::{
        Ending, Exits, Heard, first_line, outlived, passed_on, until, watched, while_it_runs,
    };

    /// A process of munus's that has ended by the look `ends`, counted from the first.
    struct Munus {
        ends: u32,
        asked: u32,
    }

    impl Exits for Munus {
        fn exited(&mut self) -> Option<String> {
            self.asked += 1;
            (self.asked >= self.ends).then(|| "signal: 9 (SIGKILL)".to_owned())
        }
    }

    /// Returns what came of looking `looks` times at a container that ends at the look `ends`, and
    /// at what is waited for, which comes at the look `comes`; and how many pauses that took.
    fn looked(
        looks: u32,
        (ends, comes): (Option<u32>, Option<u32>),
    ) -> (Result<Option<u32>, Ending>, u32) {
        let (mut paused, mut asked, mut waited) = (0, 0, 0);
        let came = until(
            looks,
            &mut || paused += 1,
            &mut || {
                asked += 1;
                (ends == Some(asked)).then(|| Ending::Stopped("munus ended".to_owned()))
            },
            &mut || {
                waited += 1;
                (comes == Some(waited)).then_some(waited)
            },
        );
        (came, paused)
    }

    /// A munus that has ended is said at the look that finds it so, never once the wait runs out.
    ///
    /// Scenario: 240 looks at most, what is waited for never coming, at a container that has ended
    /// before the first look and at one that ends at the third; then, what is waited for coming at
    /// the same look as the container's end; then a container that never ends, where it comes at
    /// the second look, and where it does not come.
    ///
    /// Expected behavior:
    /// - the first is its ending with no pause, and the second with two;
    /// - the container's end is said before what came at the same look;
    /// - what comes is returned at its look, after one pause;
    /// - nothing is returned once the 240 looks have passed.
    #[test]
    fn a_munus_that_ends_is_said_at_once() {
        let ended = || Err(Ending::Stopped("munus ended".to_owned()));

        assert_eq!(looked(240, (Some(1), None)), (ended(), 0));
        assert_eq!(looked(240, (Some(3), None)), (ended(), 2));
        assert_eq!(looked(240, (Some(2), Some(2))), (ended(), 1));
        assert_eq!(looked(240, (None, Some(2))), (Ok(Some(2)), 1));
        assert_eq!(looked(240, (None, None)), (Ok(None), 240));
    }

    /// munus's own process is watched while the agent works, and is asked about once more before
    /// the kit's end is believed, so that a munus that ends during the run is what is said.
    ///
    /// Scenario: five runs, each by the look at which munus ends and the one at which something is
    /// heard: munus ends at the third look while the agent, which tries again, says nothing until
    /// the ninth; munus ends as the agent loses it; munus ends between the look at it and the word
    /// that the kit has ended; the kit ends with munus running; and the agent fails with munus
    /// running.
    ///
    /// Expected behavior:
    /// - the first is a munus that ended, by its exit, after two pauses of a tenth of a second;
    /// - the second and the third are too, whatever was heard;
    /// - the fourth is a run that ended well;
    /// - the fifth is the agent's own ending.
    #[test]
    fn a_munus_that_ends_during_the_run_is_what_is_said() {
        let lost = || Heard::Agent(Err(Ending::Stopped("the agent lost munus".to_owned())));
        let ran = |ends: Option<u32>, (at, word): (u32, fn() -> Heard)| {
            let (mut paused, mut asked, mut looked) = (Duration::ZERO, 0, 0);
            let came = while_it_runs(
                &mut |long| paused += long,
                &mut || {
                    asked += 1;
                    ends.is_some_and(|ends| asked >= ends)
                        .then(|| "signal: 9 (SIGKILL)".to_owned())
                },
                &mut || {
                    looked += 1;
                    (looked == at).then(word)
                },
            );
            (came, paused)
        };
        let gone = || {
            Err(Ending::Stopped(
                "munus ended during the run, signal: 9 (SIGKILL)".to_owned(),
            ))
        };

        assert_eq!(
            ran(Some(3), (9, lost)),
            (gone(), Duration::from_millis(200))
        );
        assert_eq!(ran(Some(2), (1, lost)).0, gone());
        assert_eq!(ran(Some(2), (1, || Heard::KitEnded)).0, gone());
        assert_eq!(ran(None, (1, || Heard::KitEnded)).0, Ok(()));
        assert_eq!(
            ran(None, (1, lost)).0,
            Err(Ending::Stopped("the agent lost munus".to_owned()))
        );
    }

    /// `serve`'s watch looks at munus's own process, before what it heard and after it.
    ///
    /// Scenario: munus's process, that has ended at the first look, while the kit's end is already
    /// heard; one that ends at the second look, after the kit's end was heard at the first; and
    /// one that never ends, the kit's end heard.
    ///
    /// Expected behavior:
    /// - the first two are a munus that ended during the run, by its signal;
    /// - the third is a run that ended well.
    #[test]
    fn serve_s_watch_looks_at_munus_s_own_process() {
        let watch = |ends: u32| {
            let (says, heard) = channel();
            let _ = says.send(Heard::KitEnded);
            let mut munus = Munus { ends, asked: 0 };
            watched(&mut munus, &heard, &mut |_| {})
        };
        let gone = || {
            Err(Ending::Stopped(
                "munus ended during the run, signal: 9 (SIGKILL)".to_owned(),
            ))
        };

        assert_eq!(watch(1), gone());
        assert_eq!(watch(2), gone());
        assert_eq!(watch(u32::MAX), Ok(()));
    }

    /// The run asks whether munus still ran before it makes anything of the kit's end.
    ///
    /// Scenario: the kit ended, and munus's container then says that munus had ended; the kit
    /// ended, and it says that munus ran; the kit passed its limit, and munus ran; and a wait that
    /// the container's own end had stopped.
    ///
    /// Expected behavior:
    /// - the first is a munus that ended;
    /// - the second and the third are what the wait came to;
    /// - the fourth is what stopped it, and nothing is asked again.
    #[test]
    fn the_kit_s_end_is_believed_once_munus_is_asked_about() {
        let gone = || Ending::Stopped("munus ended during the run, exit status: 1".to_owned());

        assert_eq!(
            outlived(Ok(Some(1)), &mut || Err(gone())),
            Err::<Option<i32>, _>(gone())
        );
        assert_eq!(outlived(Ok(Some(1)), &mut || Ok(())), Ok(Some(1)));
        assert_eq!(outlived(Ok(None::<i32>), &mut || Ok(())), Ok(None));
        assert_eq!(
            outlived(Err::<Option<i32>, _>(gone()), &mut || Err(Ending::NoCard)),
            Err(gone())
        );
    }

    /// A munus that never says it is ready has served no card, once two minutes have passed.
    ///
    /// Scenario: a munus that runs and says nothing; one that ends at the second look, having said
    /// nothing; and one that says its first line at the second look.
    ///
    /// Expected behavior:
    /// - the first is a munus that served no card, after pauses of two minutes in all;
    /// - the second is a munus that ended before it served, by its exit;
    /// - the third gives the line.
    #[test]
    fn a_munus_that_is_never_ready_has_served_no_card() {
        let start = |ends: Option<u32>, says: Option<u32>| {
            let (mut paused, mut asked, mut looked) = (Duration::ZERO, 0, 0);
            let came = first_line(
                &mut |long| paused += long,
                &mut || {
                    asked += 1;
                    (ends == Some(asked)).then(|| "exit status: 1".to_owned())
                },
                &mut || {
                    looked += 1;
                    (says == Some(looked)).then(|| "ready".to_owned())
                },
            );
            (came, paused)
        };

        assert_eq!(
            start(None, None),
            (Err(Ending::NoCard), Duration::from_mins(2))
        );
        assert_eq!(
            start(Some(2), None).0,
            Err(Ending::Unserved(
                "munus ended before it served, exit status: 1".to_owned()
            ))
        );
        assert_eq!(start(None, Some(2)).0, Ok("ready".to_owned()));
    }

    /// The kit's lines are passed on as they came, and one that the kit was stopped within is
    /// ended, so that what the tool says next opens a line of its own.
    ///
    /// Scenario: the lines of a kit that ended by itself; and those of one stopped in a case, whose
    /// name pytest writes before it runs it and ends the line of after.
    ///
    /// Expected behavior:
    /// - the first are passed on byte for byte, and no case is kept as running;
    /// - the second are too, with one line's end after them, and the case is kept.
    #[test]
    fn a_line_the_kit_left_unfinished_is_ended() {
        let passed = |said: &str| {
            let (mut to, running) = (Vec::new(), Mutex::new(String::new()));
            passed_on(&mut said.as_bytes(), &mut to, &running);
            (
                String::from_utf8(to).unwrap(),
                running.into_inner().unwrap(),
            )
        };

        assert_eq!(
            passed("test_a PASSED\n"),
            ("test_a PASSED\n".to_owned(), String::new())
        );
        assert_eq!(
            passed("test_a PASSED\ntest_b[jsonrpc] "),
            (
                "test_a PASSED\ntest_b[jsonrpc] \n".to_owned(),
                "test_b[jsonrpc] ".to_owned()
            )
        );
    }
}
