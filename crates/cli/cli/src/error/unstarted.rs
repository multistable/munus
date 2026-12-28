// SPDX-License-Identifier: Apache-2.0
//! Why a server's start did not come to listen, each with the change that clears it, and the refusal
//! of a port that is taken, which names its setting.

use std::fmt;

use wire::{Refusal, Text};

/// Why a server's start did not come to listen, each with the change that clears it.
///
/// Each is refused with the reason of what it met, [`Error::refusal`](crate::Error::refusal) says which, and its note
/// says the change; but [`Unstarted::Unbound`], [`Unstarted::Unrun`] and [`Unstarted::Untrusting`],
/// which no change of the line clears, are answered as faults, each note saying what it met.
///
/// # Examples
///
/// ```
/// let taken = munus_cli::Error::Unstarted(munus_cli::Unstarted::Taken);
/// assert!(taken.to_string().starts_with("another program listens at the port"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unstarted {
    /// Another program listens at the port that the start names, on the address it listens on:
    /// `127.0.0.1` in development, `listen.address` in production.
    Taken,
    /// Another program listens at the port that A2A is served on, at the same address.
    TakenA2a,
    /// The system refused to let the start listen at its address and port, and did not say that
    /// the port is in use.
    Unbound,
    /// The store or the anchor of the data directory could not be opened or made, or its file could
    /// not be locked; or one of the two is there without the other, which the start never makes again
    /// beside it. Beside a store on Postgres, the anchor.
    Unopened,
    /// The store or the anchor refused to make the space, or to read whether it is made.
    Unmade,
    /// The data directory's volume, or this user's quota on it, has no room for the store or the
    /// anchor that the start keeps there, as the step that writes them said.
    Full,
    /// The data directory holds a store or an anchor at another version or format than this
    /// program reads, as the crate that opens it said.
    Version,
    /// The store, in the data directory or on Postgres, keeps a time ahead of the system's clock, by
    /// more than the lead allowed for the clock's skew: served on that clock, its time would stand
    /// still until the clock caught up.
    Ahead,
    /// The server's runtime, its threads or its store in memory could not be started.
    Unrun,
    /// The platform's certificate roots could not be read, so no door over `https` could be
    /// trusted.
    Untrusting,
}

impl fmt::Display for Unstarted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Taken => {
                "another program listens at the port that the start names, on the address it listens on: stop it, or name another port with `--port`, `0` for one the system chooses"
            }
            Self::TakenA2a => {
                "another program listens at the port that this start serves A2A on, which a setting names or, in production, the one after the API's: stop it, or name another port with `a2a.port`, as in `MUNUS_A2A_PORT`, `0` for one the system chooses"
            }
            Self::Unbound => {
                "the system refused to let this start listen at the address and the port that it names, and did not say that the port is in use"
            }
            Self::Unopened => {
                "the store or the anchor of the data directory could not be opened or made, or one is there without the other: keep this directory, which may hold what was served, and, where the store is a directory, name another with `--data`"
            }
            Self::Unmade => {
                "the store or the anchor would not make the space served, or read whether it is made: start again, or, where the store is a directory, name another with `--data`, keeping this one"
            }
            Self::Full => {
                "the data directory's volume, or this user's quota on it, has no room for the store or the anchor that the start keeps there: free space there, or, where the store is a directory, name with `--data` a directory on another volume"
            }
            Self::Version => {
                "the data directory holds a store or an anchor at a version that this `munus` does not read: serve it with the version that wrote it, or, where the store is a directory, name another with `--data`, keeping this one"
            }
            Self::Ahead => {
                "the store keeps a time ahead of this system's clock, and on that clock its time would stand still until the clock caught up: start again once the clock has caught up or is set right, or, in development with a store in a directory, serve it with `--clock held`"
            }
            Self::Unrun => {
                "the server's runtime, its threads or its store in memory could not be started: start again"
            }
            Self::Untrusting => {
                "the platform's certificate roots cannot be read, so no door over `https` could be trusted: install the system's CA certificates, or on Linux name a PEM bundle in `SSL_CERT_FILE` or folders of certificates in `SSL_CERT_DIR`, then start again"
            }
        })
    }
}

/// Returns the refusal of a start whose port, the one that `setting` names, another program
/// listens at.
pub(super) fn taken(setting: &str) -> Refusal {
    // A text is refused only empty, and no setting's path is.
    Text::new(setting).map_or_else(
        |_| Refusal::port_taken(),
        |setting| Refusal::port_taken_at(&setting),
    )
}

#[cfg(test)]
mod tests {
    use super::Unstarted;
    use crate::Unkept;

    /// No note of a start offers `--data` but where the store is a directory, since a start whose
    /// store is on Postgres is refused it; and the note of a store or an anchor not opened says
    /// first that the directory, which may hold what was served, is kept.
    ///
    /// Scenario: the words of each state of the store and the directory that a start on Postgres
    /// meets as one on a directory does, `Unstarted`'s and a full volume's of `Unkept`.
    ///
    /// Expected behavior:
    /// - each names `--data` once, after `where the store is a directory`;
    /// - those of `Unopened` say to keep the directory before they name another, and those of
    ///   `Unmade` and `Version` beside it.
    #[test]
    fn a_note_offers_another_directory_only_where_the_store_is_one() {
        let notes = [
            Unstarted::Unopened.to_string(),
            Unstarted::Unmade.to_string(),
            Unstarted::Full.to_string(),
            Unstarted::Version.to_string(),
            Unkept::Full.to_string(),
        ];

        for note in &notes {
            let (before, _) = note.split_once("`--data`").unwrap();
            assert!(before.contains("where the store is a directory"), "{note}");
            assert_eq!(note.matches("--data").count(), 1, "{note}");
        }
        let [unopened, unmade, _, version, _] = &notes;
        let kept = "keep this directory, which may hold what was served, and, where the store";
        assert!(unopened.contains(kept), "{unopened}");
        for note in [unmade, version] {
            assert!(note.ends_with("`--data`, keeping this one"), "{note}");
        }
    }

    /// A start whose platform's certificate roots cannot be read says so, and the move that mends
    /// it, never that its runtime could not be started.
    ///
    /// Scenario: the words of `Untrusting`.
    ///
    /// Expected behavior:
    /// - they name the roots, the doors over `https` they leave untrusted, the system's CA
    ///   certificates, the two variables a bundle is named by on Linux, and a start again.
    #[test]
    fn a_start_whose_roots_cannot_be_read_names_them_and_the_move() {
        let said = Unstarted::Untrusting.to_string();

        let named = [
            "the platform's certificate roots cannot be read",
            "no door over `https` could be trusted",
            "install the system's CA certificates",
            "`SSL_CERT_FILE`",
            "`SSL_CERT_DIR`",
            "then start again",
        ]
        .map(|words| said.contains(words));

        assert_eq!(named, [true; 6], "{said}");
    }
}
