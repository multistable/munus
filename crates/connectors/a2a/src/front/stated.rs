// SPDX-License-Identifier: Apache-2.0
//! The agent's card, stated at munus: at start, before `front.ready`, what the agent's card says of
//! it becomes the card of the front's registration, so that whoever reads the address's card, an
//! A2A client among them, reads the agent's name, description, version, skills and media types,
//! not what the address's name alone gives. The agent's card is read once, at start: a change to
//! it is stated at the next start.
//!
//! A start whose card is not stated never serves: an address that showed munus's own card would
//! tell every caller something false of who answers there, and whoever runs the front must hear
//! that munus refused it. The start ends with munus's refusal as the command's one line, its code,
//! reason and fix with it, and no `front.ready`: the log writes nothing before `front.ready`, so a
//! `front.failed` told then would never be written.
//!
//! A munus that does not answer is waited for, and said once, on standard error, as the CLI says
//! it of any command's server: the log could not, and a start that tries in silence looks like one
//! that hangs.

use std::time::Duration;

use cli::{Noting, trying_again};
use wire::{Purpose, Refusal};

use super::munus::{Carded, Missed};
use super::{Fronted, backoff};

/// States `purpose` at munus as the card of the front's registration, trying again while munus
/// does not answer or takes no call, paced as the front's other calls are, and telling `noting`
/// so the first time.
///
/// # Errors
///
/// The refusal that ends the start before it serves: munus's own, where munus refused the card;
/// `unauthenticated`, where munus did not take the session's credential; `internal_error`, where
/// the front could not make the call.
pub(super) async fn stated(
    front: &Fronted,
    purpose: Purpose,
    noting: &Noting,
) -> Result<(), Box<Refusal>> {
    kept(
        &front.start.server,
        async || front.munus.card(&front.start.hold, purpose.clone()).await,
        async |pause| front.paused(pause).await,
        noting,
    )
    .await
}

/// Calls `state`, a pause of `paused` between, until munus at `server` kept the card or what it
/// came to ends the start, as [`stated`] says.
async fn kept(
    server: &str,
    state: impl AsyncFn() -> Result<Carded, Missed>,
    paused: impl AsyncFn(Duration) -> Result<(), String>,
    noting: &Noting,
) -> Result<(), Box<Refusal>> {
    let mut tries = 0_u32;
    loop {
        let (asked, said) = match state().await {
            Ok(Carded::Kept) => return Ok(()),
            Ok(Carded::Refused(refusal)) | Err(Missed::Ended(refusal)) => return Err(refusal),
            // `card` answers munus's refusal whole, as `Carded::Refused`.
            Err(Missed::Refused(..) | Missed::Unmade(_)) => {
                return Err(Box::new(Refusal::internal_error()));
            }
            Ok(Carded::Unanswered) => (Duration::ZERO, trying_again(server, None)),
            Err(Missed::Later(asked, _)) => (
                asked,
                format!("The server at `{server}` takes no call now; trying again until it does."),
            ),
        };
        if tries == 0 {
            noting(&said);
        }
        tries = tries.saturating_add(1);
        paused(backoff(asked, tries))
            .await
            .map_err(|_| Box::new(Refusal::internal_error()))?;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::super::munus::Away;
    use super::{Carded, Missed, kept};

    /// Returns what stating the card comes to where its calls come to each of `came`, in order,
    /// with each note told and each pause, in seconds.
    fn told(
        came: Vec<Result<Carded, Missed>>,
    ) -> (Result<(), Box<wire::Refusal>>, Vec<String>, Vec<u64>) {
        let came = RefCell::new(came.into_iter());
        let pauses = RefCell::new(Vec::new());
        let notes = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&notes);
        let noting = move |said: &str| heard.lock().unwrap().push(said.to_owned());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();

        let ended = runtime.block_on(kept(
            "http://munus",
            async || came.borrow_mut().next().unwrap(),
            async |pause: Duration| {
                pauses.borrow_mut().push(pause.as_secs());
                Ok(())
            },
            &noting,
        ));

        let notes = notes.lock().unwrap().clone();
        (ended, notes, pauses.into_inner())
    }

    /// A munus that does not answer is said once, however often the card is stated again, and the
    /// start goes on once munus keeps it.
    ///
    /// Scenario: three calls that nothing answers, then one that munus keeps.
    ///
    /// Expected behavior:
    /// - the card is kept, after pauses of 1, 2 and 4 seconds;
    /// - one note: no server answers, trying again until one does.
    #[test]
    fn a_munus_that_does_not_answer_is_said_once() {
        let (ended, notes, pauses) = told(vec![
            Ok(Carded::Unanswered),
            Ok(Carded::Unanswered),
            Ok(Carded::Unanswered),
            Ok(Carded::Kept),
        ]);

        assert_eq!(ended, Ok(()));
        assert_eq!(pauses, [1, 2, 4]);
        assert_eq!(
            notes,
            ["No server answers at `http://munus`; trying again until one does."]
        );
    }

    /// A munus that answers that it takes no call now is not said to be gone, and one that keeps
    /// the card at once is said nothing of.
    ///
    /// Scenario: a call munus asks to be made again after 3 seconds, then one it keeps; and one it
    /// keeps at once.
    ///
    /// Expected behavior:
    /// - the first is paused 3 seconds, its one note that the server takes no call now;
    /// - the second has no note and no pause.
    #[test]
    fn a_munus_that_takes_no_call_now_is_not_said_to_be_gone() {
        let (later, notes, pauses) = told(vec![
            Err(Missed::Later(Duration::from_secs(3), Away::Unreached)),
            Ok(Carded::Kept),
        ]);
        let (at_once, none, unpaused) = told(vec![Ok(Carded::Kept)]);

        assert_eq!((later, at_once), (Ok(()), Ok(())));
        assert_eq!(pauses, [3]);
        assert_eq!(
            notes,
            ["The server at `http://munus` takes no call now; trying again until it does."]
        );
        assert!(none.is_empty() && unpaused.is_empty());
    }
}
