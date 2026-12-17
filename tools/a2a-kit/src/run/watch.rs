// SPDX-License-Identifier: Apache-2.0
//! What the run waits for, munus's container watched the while: that it starts, and that the kit
//! ends. Each look asks first whether munus's container has ended, so that a munus that is gone is
//! said at once, by its own last words, and the kit never runs on against nothing.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use crate::ending::Ending;

/// The longest the kit's run may take, in minutes: past it, a case waits on what never comes, and
/// the run has no result. A whole run takes about three minutes.
const LIMIT: u32 = 15;

/// The exit of the kit's script where no card was served: none of pytest's own, nor Docker's.
pub const NO_CARD: i32 = 64;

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
            Ok(Some(status)) => {
                let log = std::fs::read_to_string(self.log).unwrap_or_default();
                Some(Ending::told(status.code(), &status.to_string(), &log))
            }
            Err(error) => Some(Ending::Machine(error.to_string())),
        }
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

    /// Runs the kit's `command`, its container named `name`, its lines passed on to standard error
    /// as they come, for at most [`LIMIT`] minutes: past it the container is removed, and the case
    /// that was running is named.
    ///
    /// # Errors
    ///
    /// How munus's container ended, where it did; that the kit did not start; that no card was
    /// served; or that the limit passed.
    #[expect(
        clippy::disallowed_methods,
        reason = "OUT-001: the kit's own lines, as they come"
    )]
    pub fn kit(&mut self, command: &mut Command, name: &str) -> Result<(), Ending> {
        use std::io::Write as _;
        let mut child = command.stdout(Stdio::piped()).spawn().map_err(|error| {
            Ending::Machine(format!("the kit's container did not start: {error}"))
        })?;
        let stdout = child.stdout.take();
        let running = Arc::new(std::sync::Mutex::new(String::new()));
        let seen = Arc::clone(&running);
        // pytest names a case when it starts and ends the line when it has run: the line not yet
        // ended is the case running.
        let reader = std::thread::spawn(move || {
            use std::io::Read as _;
            let Some(mut stdout) = stdout else {
                return;
            };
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
        let came = until(
            LIMIT * 60,
            &mut || pause(Duration::from_secs(1)),
            &mut || self.ended(),
            &mut || child.try_wait().transpose(),
        );
        removed(name);
        let _ = child.wait();
        let _ = reader.join();
        match came? {
            // The kit's own exit tells only that a case failed; the report, read next, says which.
            Some(Ok(status)) if status.code() == Some(NO_CARD) => Err(Ending::NoCard),
            Some(Ok(_)) => Ok(()),
            Some(Err(error)) => Err(Ending::Machine(error.to_string())),
            None => {
                let line = running
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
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

/// Waits `long` between two looks.
#[expect(
    clippy::disallowed_methods,
    reason = "the pause between two looks at a container, which has no bell"
)]
fn pause(long: Duration) {
    std::thread::sleep(long);
}

#[cfg(test)]
mod tests {
    use super::{Ending, until};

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
}
