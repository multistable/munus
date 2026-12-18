// SPDX-License-Identifier: Apache-2.0
//! The process whose end the run looks for, munus's own, and how one look at it reads: the look
//! is the process's, and what it found is told here, where a test needs no process to hold it.

use std::io;
use std::process::{Child, ExitStatus};

/// A process whose end the run looks for: munus's own, which `serve` started.
pub trait Exits {
    /// Returns how it ended, where it has.
    fn exited(&mut self) -> Option<String>;
}

impl Exits for Child {
    fn exited(&mut self) -> Option<String> {
        how(self.try_wait())
    }
}

/// Returns how a process ended, by what one look at it, `looked`, found: nothing while it runs,
/// and the look's own failure where it failed.
fn how(looked: io::Result<Option<ExitStatus>>) -> Option<String> {
    match looked {
        Ok(status) => status.map(|status| status.to_string()),
        Err(error) => Some(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::os::unix::process::ExitStatusExt as _;

    use super::{ExitStatus, how};

    /// A look at munus's process says how it ended, by its exit or its signal, and nothing while
    /// it runs.
    ///
    /// Scenario: four looks: at a process that exited 3; at one that the signal 9 ended; at one
    /// that still runs; and a look that itself failed.
    ///
    /// Expected behavior:
    /// - the first says its exit, and the second its signal;
    /// - the third says nothing;
    /// - the fourth says the look's own failure.
    #[test]
    fn a_look_at_munus_s_process_says_how_it_ended() {
        // A wait's status holds an exit in its second byte, and a signal in its first.
        let (exited, killed) = (ExitStatus::from_raw(3 << 8), ExitStatus::from_raw(9));

        assert_eq!(how(Ok(Some(exited))), Some("exit status: 3".to_owned()));
        assert_eq!(
            how(Ok(Some(killed))),
            Some("signal: 9 (SIGKILL)".to_owned())
        );
        assert_eq!(how(Ok(None)), None);
        assert_eq!(
            how(Err(io::Error::other("the look failed"))),
            Some("the look failed".to_owned())
        );
    }
}
