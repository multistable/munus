// SPDX-License-Identifier: Apache-2.0
//! The constructors of the refusals that the command line gives about how it reaches a served
//! munus by its URL: no server named, a server it cannot trust with the token, no credential, a
//! credential that gave no token, and a token the server did not take.
//!
//! Each carries where the credential came from and why, and never the token, nor anything the
//! credential's command printed.

use crate::{Reason, Refusal, Text};

impl Refusal {
    /// Returns the refusal of a command that has no server to reach: none named on the line, in the
    /// environment or in the profile.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::no_server();
    /// assert_eq!(refusal.code(), Code::Usage);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn no_server() -> Self {
        Self::new(Reason::NoServer, &[])
    }

    /// Returns the refusal of a command that did not call the server it reaches by its URL, as it
    /// cannot trust the server with the token, for `cause`: `in_clear`, a server written `http://`
    /// whose host is on the public internet; `certificate`, a certificate this machine does not
    /// trust for the server's host; or `handshake`, no TLS this client speaks. Nothing was sent.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::server_untrusted(&Text::new("in_clear")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["cause"], "in_clear");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn server_untrusted(cause: &Text) -> Self {
        Self::new(Reason::ServerUntrusted, &[cause])
    }

    /// Returns the refusal of a command that has no credential for the server it reaches by its
    /// URL.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::no_credential();
    /// assert_eq!(refusal.code(), Code::Usage);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn no_credential() -> Self {
        Self::new(Reason::NoCredential, &[])
    }

    /// Returns the refusal of a command whose credential, at `source`, gave no token it can send,
    /// for the reason `why`; never what the credential printed.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::credential_unusable(&Text::new("signer")?, &Text::new("it printed nothing")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["source"], "signer");
    /// assert_eq!(refusal.details()["why"], "it printed nothing");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn credential_unusable(source: &Text, why: &Text) -> Self {
        Self::new(Reason::CredentialUnusable, &[source, why])
    }

    /// Returns the refusal of a runtime's start that cannot front its agent: `why`, one of
    /// `unreached`, `no_interface`, `scheme`, `address` or `credential`, and what it `named`; never
    /// a credential.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::agent_unfit(&Text::new("scheme")?, &Text::new("oauth2")?);
    /// assert_eq!(refusal.details()["named"], "oauth2");
    /// assert_eq!(refusal.code(), Code::Generic);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn agent_unfit(why: &Text, named: &Text) -> Self {
        Self::new(Reason::AgentUnfit, &[why, named])
    }

    /// Returns the refusal of a command whose token, from the credential at `source`, the server
    /// did not take; never the token.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::credential_refused(&Text::new("MUNUS_TOKEN")?);
    /// assert_eq!(refusal.code(), Code::Unauthenticated);
    /// assert_eq!(refusal.details()["source"], "MUNUS_TOKEN");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn credential_refused(source: &Text) -> Self {
        Self::new(Reason::CredentialRefused, &[source])
    }
}
