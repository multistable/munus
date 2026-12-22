// SPDX-License-Identifier: Apache-2.0
//! The literal retry of an act: everything that names the act at its server, and the bytes it was first sent as, in a form that outlives the process.
//!
//! An id is scoped to its author, the principal and the seat it named (§9,
//! clause 3), so the same bytes sent by another principal are another act. A
//! retry therefore names its server, by its URL, and its principal beside its
//! space, its id and its bytes, and only a client of both sends it: the
//! principal its client stated, or none where the client's token names it. It never
//! holds the token, which is the client's own. It holds the act's bytes whole,
//! its content among them, so its `Debug` leaves them out.

use std::fmt;

use serde::{Deserialize, Serialize, Serializer};
use wire::{Act, Digest, Receipt, Text};

use crate::server::{Server, Uncallable};

/// The literal retry of an act: its server, the principal it was made by, its space, its id and the bytes it was first sent as, which a retry sends again.
///
/// It is written as the wire's [`wire::Retry`], the shape every client keeps
/// (`retry.v1`): one JSON object of those five, `server`, the URL of the
/// [`Server`] in its one written form, `principal`, left out where the client
/// stated none, `space`, `id` and `body`, the bytes as a text, so that a
/// command can print it as its next action and a later process, of any
/// client, can read it back and send it with
/// [`Client::again`](crate::Client::again). It never holds the token. A text
/// is refused whose `server` is no URL a client calls, whose `body` is not an
/// act, or is an act of another id than `id`; a field that this version does
/// not know is ignored, as the digest a client of an earlier release kept.
///
/// It holds the act whole, the message's content among it: written, it is as
/// private as the message, so a command shows it only where the message
/// itself may be shown, and keeps it out of a log. Its `Debug`, and a
/// [`Failure`](crate::Failure)'s that carries it, leave the act's bytes out,
/// and show what names it: its server, principal, space, id and digest.
///
/// # Examples
///
/// ```
/// use std::net::SocketAddr;
/// use std::num::NonZeroU32;
/// use munus_client::{Client, Retry};
/// use wire::{Act, ActName, MadeAs, Text};
///
/// let nobody = SocketAddr::from(([127, 0, 0, 1], 1));
/// let client = Client::new(nobody, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
/// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Owner);
/// let failure = client.act(&Text::new("dev")?, &act).unwrap_err();
/// let printed = serde_json::to_string(failure.retry().unwrap())?;
/// assert_eq!(printed, r#"{"server":"http://127.0.0.1:1","principal":"ana","space":"dev","id":"a1","body":"{\"id\":\"a1\",\"act\":\"attend\",\"as\":\"owner\",\"declared\":[]}"}"#);
///
/// let retry: Retry = serde_json::from_str(&printed)?;
/// assert_eq!(client.again(&retry).unwrap_err().retry(), Some(&retry));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "wire::Retry")]
pub struct Retry {
    /// The retry as the wire keeps it, its `server` the URL of [`Self::server`] in its one
    /// written form.
    kept: wire::Retry,
    /// The server that `kept` names, as the client calls it.
    server: Server,
    /// The digest of the act that `kept` holds the bytes of.
    digest: Digest<Act>,
}

impl Serialize for Retry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.kept.serialize(serializer)
    }
}

impl fmt::Debug for Retry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Retry")
            .field("kept", &self.kept)
            .field("digest", &self.digest)
            .finish_non_exhaustive()
    }
}

impl TryFrom<wire::Retry> for Retry {
    type Error = String;

    /// Returns the retry that the wire's `kept` holds, its server read as a [`Server`] and written again in its one form, and its digest taken from its body, which the wire read as an act of its id.
    fn try_from(kept: wire::Retry) -> Result<Self, String> {
        let server: Server =
            (kept.server.as_str().parse()).map_err(|said: Uncallable| said.to_string())?;
        let (_, digest) = named(kept.body.as_str())
            .map_err(|said| format!("the retry's `body` is not an act: {said}"))?;
        let kept = wire::Retry::new(
            written(&server)?,
            kept.principal,
            kept.space,
            kept.id,
            kept.body,
        );
        Ok(Self {
            kept,
            server,
            digest,
        })
    }
}

impl Retry {
    /// Returns the retry of `act`, to be sent to the space `space` of the server `server` by `principal`, or by the principal its client's token names where it is none: the one a [`Failure`](crate::Failure) of the act would hand back, so that a caller may keep it before the act's first attempt, and send it with [`Client::again`](crate::Client::again) whatever that attempt came to.
    ///
    /// # Errors
    ///
    /// What the wire says of an act that it could not read back, as one that
    /// holds a whole number past ±9007199254740991: no server could read it,
    /// and it has no digest to know its receipt by.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::num::NonZeroU32;
    /// use munus_client::{Client, Retry, Server};
    /// use wire::{Act, ActName, MadeAs, Text};
    ///
    /// let nobody = SocketAddr::from(([127, 0, 0, 1], 1));
    /// let (ana, dev) = (Text::new("ana")?, Text::new("dev")?);
    /// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Owner);
    /// let kept = Retry::of(&Server::from(nobody), Some(&ana), &dev, &act)?;
    ///
    /// let client = Client::new(nobody, "dev_0123", &ana)?.attempts(NonZeroU32::MIN);
    /// assert_eq!(client.act(&dev, &act).unwrap_err().retry(), Some(&kept));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn of(
        server: &Server,
        principal: Option<&Text>,
        space: &Text,
        act: &Act,
    ) -> Result<Self, String> {
        let body = serde_json::to_string(act).map_err(|said| said.to_string())?;
        let (id, digest) = named(&body)?;
        let body = Text::new(&body).map_err(|said| said.to_string())?;
        Ok(Self {
            kept: wire::Retry::new(
                written(server)?,
                principal.cloned(),
                space.clone(),
                id,
                body,
            ),
            server: server.clone(),
            digest,
        })
    }

    /// Says what of `receipt` names another act than this one, and nothing where its id and its digest are this act's (§9, clause 3).
    pub(crate) fn amiss(&self, receipt: &Receipt) -> Option<String> {
        if receipt.id != self.kept.id {
            Some("the receipt is of another act's id".to_owned())
        } else if receipt.digest != self.digest {
            Some("the receipt is of another act, by its digest, under the act's id".to_owned())
        } else {
            None
        }
    }

    /// Returns the server the act was sent to, as the client it was sent by named it.
    #[must_use]
    pub const fn server(&self) -> &Server {
        &self.server
    }

    /// Returns the principal the act was made by, to which its id is scoped (§9, clause 3): the
    /// one its client stated, or none where the client's token names it.
    #[must_use]
    pub const fn principal(&self) -> Option<&Text> {
        self.kept.principal.as_ref()
    }

    /// Returns the space the act was sent to.
    #[must_use]
    pub const fn space(&self) -> &Text {
        &self.kept.space
    }

    /// Returns the act's id, which its author made before it was first sent.
    #[must_use]
    pub const fn id(&self) -> &Text {
        &self.kept.id
    }

    /// Returns the bytes the act was first sent as, which a retry sends again, byte for byte: the message's content among them, as private as the message.
    #[must_use]
    pub fn body(&self) -> &str {
        self.kept.body.as_str()
    }
}

/// Returns the URL of `server` in its one written form, as a text.
fn written(server: &Server) -> Result<Text, String> {
    Text::new(&server.to_string()).map_err(|said| said.to_string())
}

/// Returns the id and the digest of the act that `body` is, read as a server reads it.
fn named(body: &str) -> Result<(Text, Digest<Act>), String> {
    let act: Act = serde_json::from_str(body).map_err(|said| said.to_string())?;
    let digest = act.digest().map_err(|said| said.to_string())?;
    Ok((act.id, digest))
}
