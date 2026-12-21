// SPDX-License-Identifier: Apache-2.0
//! The doors' adapter over HTTP that a start's settings say, and why a start cannot make it.

use cli::serve::Doors;
use cli::{Error, Unstarted};
use door_http::{Caps, DoorHttp, Policy, Trust, Untrustworthy};

/// Returns the door's adapter over HTTP that `doors` say: the addresses that are not public which
/// a bell may reach, in `http` the private ones among them alone, a door over `https` trusted by
/// the platform's roots, under the standard caps, each bell carrying the token in `doors`' file.
///
/// # Errors
///
/// [`Unstarted::Unrun`] where a range is no range, which the settings' check has refused before;
/// and what [`untrusting`] says where the platform's roots cannot be read.
pub(super) fn rung(doors: &Doors) -> Result<DoorHttp, Error> {
    let allow: Vec<&str> = doors.allow.iter().map(String::as_str).collect();
    let policy = Policy::read(&allow).map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
    DoorHttp::new(
        policy,
        Caps::STANDARD,
        doors.token.clone(),
        &Trust::Platform,
    )
    .map_err(untrusting)
}

/// Returns the start's failure where the platform's roots cannot be read, whatever `_why` they
/// gave: no door over `https` could be trusted, which the system's certificates mend.
fn untrusting(_why: Untrustworthy) -> Error {
    Error::Unstarted(Unstarted::Untrusting)
}

#[cfg(test)]
mod tests {
    use cli::{Error, Unstarted};
    use door_http::Untrustworthy;

    use super::untrusting;

    /// A trust the platform's roots cannot make refuses the start for its roots, never as a
    /// runtime that could not be started.
    ///
    /// Scenario: the trust refused in the platform verifier's own words.
    ///
    /// Expected behavior:
    /// - the start is refused `Untrusting`.
    #[test]
    fn roots_that_cannot_be_read_refuse_the_start_for_its_roots() {
        let why = Untrustworthy("No CA certificates were loaded from the system".to_owned());

        let refused = untrusting(why);

        assert_eq!(refused, Error::Unstarted(Unstarted::Untrusting));
    }
}
