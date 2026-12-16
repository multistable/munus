// SPDX-License-Identifier: Apache-2.0
//! The constructors of the refusals that the HTTP API gives of a call before or around the plane: who calls, its route, its form and its bounds, and what the plane could not answer.
//!
//! Each echoes only what the call itself sent, as it came; a server cuts a
//! long value before it is given here, and never echoes a token.

use crate::{Reason, Refusal, Text};

impl Refusal {
    /// Returns the refusal of a call that the server did not let in; it declares no key, and says nothing more, whatever the call.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::unauthenticated();
    /// assert_eq!(refusal.code(), Code::Unauthenticated);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn unauthenticated() -> Self {
        Self::new(Reason::Unauthenticated, &[])
    }

    /// Returns the refusal of a door whose URL is one at which the plane never rings a bell; it
    /// declares `url`, as it came, and `why`, in the server's words.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::door_unreachable(&Text::new("https://door.example/bell")?, &Text::new("not http")?);
    /// assert_eq!(refusal.code(), Code::InvalidInput);
    /// assert_eq!(refusal.details()["url"], "https://door.example/bell");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn door_unreachable(url: &Text, why: &Text) -> Self {
        Self::new(Reason::DoorUnreachable, &[url, why])
    }

    /// Returns the refusal of a call whose token the server did not take as one that an issuer it
    /// trusts made for it; it declares `check`, the check the token failed, and nothing of the
    /// token.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::token_refused(&Text::new("audience")?);
    /// assert_eq!(refusal.code(), Code::Unauthenticated);
    /// assert_eq!(refusal.details()["check"], "audience");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn token_refused(check: &Text) -> Self {
        Self::new(Reason::TokenRefused, &[check])
    }

    /// Returns the refusal of a call whose token's issuer's keys could not be read; it declares
    /// `issuer`, that issuer's `iss` as the server's settings name it.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::keys_unavailable(&Text::new("https://issuer.example")?);
    /// assert_eq!(refusal.code(), Code::Transient);
    /// assert_eq!(refusal.details()["issuer"], "https://issuer.example");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn keys_unavailable(issuer: &Text) -> Self {
        Self::new(Reason::KeysUnavailable, &[issuer])
    }

    /// Returns the refusal of a call that named a host other than `127.0.0.1` or `localhost`; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::foreign_host().code(), Code::Usage);
    /// ```
    #[must_use]
    pub fn foreign_host() -> Self {
        Self::new(Reason::ForeignHost, &[])
    }

    /// Returns the refusal of a call to a path that no route of the API has.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_route(&munus_wire::Text::new("/v1/space/dev/acts")?);
    /// assert_eq!(refusal.details()["path"], "/v1/space/dev/acts");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn unknown_route(path: &Text) -> Self {
        Self::new(Reason::UnknownRoute, &[path])
    }

    /// Returns the refusal of a call of a method that its route does not take; the answer's `Allow` header names the one it takes.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::wrong_method(&munus_wire::Text::new("GET")?);
    /// assert_eq!(refusal.details()["method"], "GET");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn wrong_method(method: &Text) -> Self {
        Self::new(Reason::WrongMethod, &[method])
    }

    /// Returns the refusal of a call whose body is longer than the server takes, `bound` bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::too_large(&Text::new("1048576")?);
    /// assert_eq!(refusal.code(), Code::InvalidInput);
    /// assert_eq!(refusal.details()["bound"], "1048576");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn too_large(bound: &Text) -> Self {
        Self::new(Reason::TooLarge, &[bound])
    }

    /// Returns the refusal of a call that is not in the form that its route takes, with what the server's reader `said` of it.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::malformed(&Text::new("missing field `of`")?);
    /// assert_eq!(refusal.code(), Code::InvalidInput);
    /// assert_eq!(refusal.details()["said"], "missing field `of`");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn malformed(said: &Text) -> Self {
        Self::new(Reason::Malformed, &[said])
    }

    /// Returns the refusal of a call to a space that the server does not serve.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_space(&munus_wire::Text::new("deev")?);
    /// assert_eq!(refusal.details()["space"], "deev");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn unknown_space(space: &Text) -> Self {
        Self::new(Reason::UnknownSpace, &[space])
    }

    /// Returns the refusal of a call that asks for what the plane has not built, with the plane's own words of the `stop`.
    ///
    /// It never says that nothing changed: an act may meet such a stop after
    /// the plane committed what fell due on its author's own facts.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::not_built(&Text::new("an act that names a capacity")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["stop"], "an act that names a capacity");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn not_built(stop: &Text) -> Self {
        Self::new(Reason::NotBuilt, &[stop])
    }

    /// Returns the refusal of a call that the plane's store did not answer, which may or may not have been done; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::unavailable().code(), Code::Transient);
    /// ```
    #[must_use]
    pub fn unavailable() -> Self {
        Self::new(Reason::Unavailable, &[])
    }

    /// Returns the refusal of a `rule` that names a role the server's settings declare, in
    /// `charter.roles`, which alone change it; it declares `role`, the role, as the act named it.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::chartered(&Text::new("agent")?);
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["role"], "agent");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn chartered(role: &Text) -> Self {
        Self::new(Reason::Chartered, &[role])
    }

    /// Returns the refusal of a `rule` that sets a line of §6.7 the server's settings set, in
    /// `charter.limits`, which alone change it; it declares `line`, the first such line the act
    /// sets.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::limit_chartered(&Text::new("rate")?);
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["line"], "rate");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn limit_chartered(line: &Text) -> Self {
        Self::new(Reason::LimitChartered, &[line])
    }

    /// Returns the refusal of a wait that the server did not hold, as it holds as many waits as it
    /// takes; it declares no key, and the answer's `Retry-After` gives a pause.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::busy();
    /// assert_eq!(refusal.code(), Code::Transient);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn busy() -> Self {
        Self::new(Reason::Busy, &[])
    }
}
