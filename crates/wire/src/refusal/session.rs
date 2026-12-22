// SPDX-License-Identifier: Apache-2.0
//! The constructors of the refusals that a leaf gives about its session, before or around a call:
//! no session at its key, a session whose server's host is not plain, no server at the address
//! the session names, an act whose answer was lost, and a token it could not read.
//!
//! Each carries the one value its fix needs, the key, the address, the act's id or the token's
//! path, and never the token, which no leaf prints.

use crate::{Reason, Refusal, Text};

impl Refusal {
    /// Returns the refusal of a command that found no session at its key, the key it looked at.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::no_session(&Text::new("worktree-a")?);
    /// assert_eq!(refusal.code(), Code::NotFound);
    /// assert_eq!(refusal.details()["key"], "worktree-a");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn no_session(key: &Text) -> Self {
        Self::new(Reason::NoSession, &[key])
    }

    /// Returns the refusal of a command whose session, at the key `key`, names a server whose host
    /// is not plain, in itself or in an act it keeps; with `server`, that server, where it reads as
    /// a scheme, a host and a port and nothing else, and without it otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let server = Text::new("http://127.1:7117")?;
    /// let refusal = Refusal::server_not_plain(&Text::new("ana")?, Some(&server));
    /// assert_eq!(refusal.code(), Code::Usage);
    /// assert_eq!(refusal.details()["server"], "http://127.1:7117");
    /// assert!(!Refusal::server_not_plain(&Text::new("ana")?, None).details().contains_key("server"));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn server_not_plain(key: &Text, server: Option<&Text>) -> Self {
        match server {
            Some(server) => Self::new(Reason::ServerNotPlain, &[key, server]),
            None => Self::new(Reason::ServerNotPlain, &[key]),
        }
    }

    /// Returns the refusal of a command whose session names an address at which no server
    /// answered, that address.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::not_running(&Text::new("http://127.0.0.1:7117")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["server"], "http://127.0.0.1:7117");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn not_running(server: &Text) -> Self {
        Self::new(Reason::NotRunning, &[server])
    }

    /// Returns the refusal of a wait on an id that names no task that the session sees, and no
    /// message it sees that opened one, that id.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::nothing_to_wait_on(&Text::new("0123456789abcdef")?);
    /// assert_eq!(refusal.code(), Code::NotFound);
    /// assert_eq!(refusal.details()["id"], "0123456789abcdef");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn nothing_to_wait_on(id: &Text) -> Self {
        Self::new(Reason::NothingToWaitOn, &[id])
    }

    /// Returns the refusal of an `again` whose id names no act that the session keeps as one whose
    /// answer was lost, that id.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::nothing_to_send_again(&Text::new("0123456789abcdef")?);
    /// assert_eq!(refusal.code(), Code::NotFound);
    /// assert_eq!(refusal.details()["id"], "0123456789abcdef");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn nothing_to_send_again(id: &Text) -> Self {
        Self::new(Reason::NothingToSendAgain, &[id])
    }

    /// Returns the refusal of an act whose answer was lost, so that it may or may not have landed,
    /// its id, which `munus again` takes.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::unsure(&Text::new("0123456789abcdef0123456789abcdef")?);
    /// assert_eq!(refusal.code(), Code::Transient);
    /// assert_eq!(refusal.details()["id"], "0123456789abcdef0123456789abcdef");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn unsure(id: &Text) -> Self {
        Self::new(Reason::Unsure, &[id])
    }

    /// Returns the refusal of a command that could not read the token at `path`, that path, and
    /// never the token.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::token_unreadable(&Text::new("/srv/munus/token")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["path"], "/srv/munus/token");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn token_unreadable(path: &Text) -> Self {
        Self::new(Reason::TokenUnreadable, &[path])
    }

    /// Returns the refusal of a command whose key, the worktree's name, is one at which no session
    /// can be kept, as its name, spelt as a file's name, is longer than a file's name may be.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::key_unusable(&Text::new("worktree-a")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["key"], "worktree-a");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn key_unusable(key: &Text) -> Self {
        Self::new(Reason::KeyUnusable, &[key])
    }
}
