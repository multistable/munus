// SPDX-License-Identifier: Apache-2.0
//! The door's adapter over HTTP.
//!
//! A bell is rung as a `POST` of its bytes to the door's URL through `egress`, the guarded
//! outbound call, the one way this crate reaches an address a user registered. The egress is
//! secured: a door is rung over `https`, its server's certificate checked against the adapter's
//! trust for the door's host, and in `http` only at an address of this machine or of a private
//! network that the host's policy names, so that a bell's token never crosses the internet in
//! clear.
//!
//! Each bell carries:
//! - `content-type: application/json`;
//! - `content-digest`, the SHA-256 of its bytes in RFC 9530's form, `sha-256=:<base64>:`, so that
//!   the door can hold the body to what was signed for;
//! - `authorization: Bearer <token>`, the workload's token, read from its file at every bell,
//!   since the file is projected again before the token expires; none where the host names no
//!   file, as on a laptop.
//!
//! An answer of status 200 is the door's, its body read by the plane as its reply; any other
//! status, a redirect among them, which is never followed, is no reply, and so is a call that
//! `egress` refuses or that comes to no answer. A token that cannot be read rings nothing.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use door::{Door, Rang, Ringing};
use egress::{Egress, Unanswered};

pub use door::Unrung;
pub use egress::{Caps, Connect, Connecting, Policy, Trust, Unread, Untrustworthy};

/// The door's adapter over HTTP: the guarded outbound call, and the file of the workload's token
/// where the host names one.
pub struct DoorHttp {
    /// The guarded outbound call.
    egress: Egress,
    /// The file of the token each bell carries, where there is one.
    token: Option<PathBuf>,
}

impl DoorHttp {
    /// Returns the adapter that rings under `policy` and `caps`, over `https` against `trust` and
    /// in `http` only to an address the policy names, each bell carrying the token in the file
    /// `token` names, where it names one.
    ///
    /// # Errors
    ///
    /// [`Untrustworthy`] where `trust` cannot be made.
    pub fn new(
        policy: Policy,
        caps: Caps,
        token: Option<PathBuf>,
        trust: &Trust,
    ) -> Result<Self, Untrustworthy> {
        Ok(Self {
            egress: Egress::new(policy, caps).secured(trust)?,
            token,
        })
    }

    /// Returns the same adapter, opening each bell's connection by `connector`: a test's, which
    /// proves what was asked to be connected, or that nothing was. A host gives none.
    #[must_use]
    pub fn connecting(self, connector: Arc<dyn Connect>) -> Self {
        Self {
            egress: self.egress.connecting(connector),
            ..self
        }
    }

    /// Rings the door at `url` with `bell` within `within`.
    async fn rung(&self, url: &str, bell: &str, within: Duration) -> Rang {
        let token = match self.token() {
            Ok(token) => token,
            Err(why) => return Rang::Unanswered(Unrung::Credential(why)),
        };
        let digest = digest(bell);
        let bearer = token.map(|token| format!("Bearer {token}"));
        let mut headers = vec![
            ("content-type", "application/json"),
            ("content-digest", digest.as_str()),
        ];
        if let Some(bearer) = &bearer {
            headers.push(("authorization", bearer.as_str()));
        }
        match self
            .egress
            .post(url, &headers, bell.to_owned(), within)
            .await
        {
            Ok(answer) if answer.status == 200 => Rang::Answered(answer.body),
            Ok(answer) => Rang::Unanswered(Unrung::Status(answer.status)),
            Err(unanswered) => Rang::Unanswered(unrung(unanswered)),
        }
    }

    /// Returns the token the file holds, its surrounding white space left out, or none where no
    /// file is named.
    ///
    /// # Errors
    ///
    /// Words that say why the file named gives no token: it cannot be read, or holds none.
    fn token(&self) -> Result<Option<String>, String> {
        let Some(path) = &self.token else {
            return Ok(None);
        };
        let held = std::fs::read_to_string(path)
            .map_err(|_| format!("the token's file `{}` cannot be read", path.display()))?;
        let token = held.trim();
        if token.is_empty() {
            return Err(format!(
                "the token's file `{}` holds no token",
                path.display()
            ));
        }
        Ok(Some(token.to_owned()))
    }
}

impl Door for DoorHttp {
    fn ring<'a>(&'a self, url: &'a str, bell: &'a str, within: Duration) -> Ringing<'a> {
        Box::pin(self.rung(url, bell, within))
    }

    fn admits(&self, url: &str) -> Result<(), String> {
        match self.egress.refuses(url).map(unrung) {
            None => Ok(()),
            Some(Unrung::Refused(why) | Unrung::Credential(why)) => Err(why),
            Some(
                Unrung::Status(_)
                | Unrung::TimedOut
                | Unrung::Unreached
                | Unrung::TooLarge
                | Unrung::Broken,
            ) => Err("the door's URL cannot be called".to_owned()),
        }
    }
}

/// Returns `body`'s `Content-Digest`: its SHA-256, RFC 9530's `sha-256=:<base64>:`.
///
/// # Examples
///
/// ```
/// assert_eq!(
///     munus_door_http::digest("{\"hello\": \"world\"}"),
///     "sha-256=:X48E9qOokqqrvdts8nOJRJN3OWDUoyWxBf7kbu9DBPE=:"
/// );
/// ```
#[must_use]
pub fn digest(body: &str) -> String {
    format!(
        "sha-256=:{}:",
        STANDARD.encode(hmac_sha256::Hash::hash(body.as_bytes()))
    )
}

/// Returns why a door gave no reply where `egress` came to no answer.
fn unrung(unanswered: Unanswered) -> Unrung {
    match unanswered {
        Unanswered::Address(why) => Unrung::Refused(format!("the door's URL: {why}")),
        Unanswered::Scheme(scheme) => Unrung::Refused(format!(
            "the door's URL is in `{scheme}`, and a bell is rung in `http` or `https` alone"
        )),
        Unanswered::Forbidden(address) => Unrung::Refused(format!(
            "the door's address {address} is not public, and the policy does not allow it"
        )),
        Unanswered::Unencrypted(address) => Unrung::Refused(format!(
            "the door's address {address} is not of this machine or a private network, and a \
             bell is rung there in `https` alone"
        )),
        Unanswered::Untrusted => Unrung::Refused(
            "the door's server is not trusted: its certificate is not one this server's platform \
             trusts for its host, or it speaks no TLS"
                .to_owned(),
        ),
        Unanswered::Unresolved | Unanswered::Unreached => Unrung::Unreached,
        Unanswered::TimedOut => Unrung::TimedOut,
        Unanswered::TooLarge => Unrung::TooLarge,
        Unanswered::Broken => Unrung::Broken,
        Unanswered::Header(_) => {
            Unrung::Credential("the token is not a value that a header carries".to_owned())
        }
    }
}
