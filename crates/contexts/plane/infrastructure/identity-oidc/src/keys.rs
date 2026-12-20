// SPDX-License-Identifier: Apache-2.0
//! An issuer's keys: read from the address its settings pin, held by `kid`, and read again when
//! they are old or lack a token's `kid`, never twice within [`FLOOR`]; the last keys read kept for
//! [`KEPT`] while a read fails. A read runs beside the calls: one whose key is held never waits
//! for it, those that wait for it share it, and none is in flight beside another.
//!
//! A key set is a JSON object whose `keys` hold JWKs. A key is held where it names a `kid`, is for
//! signing or says nothing of its use, and is an RSA key, or an EC key on P-256; an `alg` it names
//! must be RS256 for the one and ES256 for the other. Any other key is passed over, so that a set
//! that also publishes keys of other kinds is read whole.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_FIXED, RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents, UnparsedPublicKey,
};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::{Client, StatusCode, Url};
use serde_json::Value;
use tokio::runtime::Handle;
use tokio::sync::Notify;

use crate::{FLOOR, FRESH, KEPT};

/// The longest a read of the keys waits, whole.
pub(crate) const WAITED: Duration = Duration::from_secs(5);

/// The largest key set read, in bytes.
const LARGEST: usize = 64 * 1_024;

/// The two algorithms a token is taken in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Algorithm {
    /// RSASSA-PKCS1-v1_5 with SHA-256, on an RSA key of 2048 bits or more.
    Rs256,
    /// ECDSA on P-256 with SHA-256.
    Es256,
}

/// A key of an issuer's set: its `kid`, its algorithm, and the public key itself.
#[derive(Clone, Debug)]
pub(crate) struct Key {
    /// Its `kid`.
    kid: String,
    /// The algorithm it signs in.
    pub(crate) algorithm: Algorithm,
    /// The public key: an RSA key's modulus and exponent, or an EC key's point, uncompressed.
    public: Public,
}

/// A public key, as it verifies.
#[derive(Clone, Debug)]
enum Public {
    /// An RSA key's modulus and exponent, big-endian.
    Rsa { n: Vec<u8>, e: Vec<u8> },
    /// An EC key's point on P-256, uncompressed: `04`, then `x`, then `y`.
    Ec(Vec<u8>),
}

impl Key {
    /// Whether `signature` is this key's over `signed`.
    pub(crate) fn verifies(&self, signed: &[u8], signature: &[u8]) -> bool {
        match &self.public {
            Public::Rsa { n, e } => RsaPublicKeyComponents { n, e }
                .verify(&RSA_PKCS1_2048_8192_SHA256, signed, signature)
                .is_ok(),
            Public::Ec(point) => UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point)
                .verify(signed, signature)
                .is_ok(),
        }
    }
}

/// An issuer's keys: the address they are read from, and what was last read there.
pub(crate) struct Keys {
    /// The address of the key set.
    address: Url,
    /// What was last read there, shared with the read in flight, if one is.
    shared: Arc<Shared>,
}

/// What an issuer's keys hold, and how the calls that wait for a read learn that it has ended.
#[derive(Debug, Default)]
struct Shared {
    /// What was last read, and whether a read is in flight: locked to look or to change, and never
    /// across the network.
    held: Mutex<Held>,
    /// Wakes every call that waits for the read in flight, once it ends.
    ended: Notify,
}

impl Shared {
    /// Returns what is held, locked. Nothing that holds the lock panics, so the lock is never
    /// poisoned, and what it held is taken as it is if it ever were.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What an issuer's keys were when last read, and when.
#[derive(Debug, Default)]
struct Held {
    /// The keys last read.
    keys: Vec<Key>,
    /// When they were read, where a read has succeeded.
    read: Option<u64>,
    /// When a read was last tried, where one has been.
    tried: Option<u64>,
    /// Whether a read is in flight, so that there is never a second beside it.
    reading: bool,
}

impl Held {
    /// Returns the key that `kid` names at `now`; none where the keys hold no such key.
    ///
    /// # Errors
    ///
    /// `()` where no keys can be used: none was ever read, or the last read is [`KEPT`] old.
    fn key(&self, kid: &str, now: u64) -> Result<Option<Key>, ()> {
        if self
            .read
            .is_none_or(|read| now >= read.saturating_add(KEPT))
        {
            return Err(());
        }
        Ok(self.keys.iter().find(|key| key.kid == kid).cloned())
    }

    /// Whether a read may begin at `now`: none is in flight, and none was tried within [`FLOOR`].
    fn due(&self, now: u64) -> bool {
        !self.reading
            && self
                .tried
                .is_none_or(|tried| now >= tried.saturating_add(FLOOR))
    }

    /// Whether the keys are [`FRESH`] old at `now`, or none was read.
    fn old(&self, now: u64) -> bool {
        self.read
            .is_none_or(|read| now >= read.saturating_add(FRESH))
    }
}

impl Keys {
    /// Returns the keys of the set at `address`, none read yet.
    ///
    /// # Errors
    ///
    /// Words that say why `address` is not one a key set is read from.
    pub(crate) fn at(address: &str) -> Result<Self, String> {
        let address = Url::parse(address)
            .map_err(|error| format!("the key set's address `{address}`: {error}"))?;
        Ok(Self {
            address,
            shared: Arc::new(Shared::default()),
        })
    }

    /// Returns the key that `kid` names at `now`; none where the set holds no such key.
    ///
    /// A key held among keys younger than [`KEPT`] is returned at once; where they are [`FRESH`]
    /// old, a read begins beside it. A `kid` they lack, or keys that cannot be used, wait for a
    /// read: the one in flight, or one that begins now. A read begins only where none is in flight
    /// and none was tried within [`FLOOR`]; otherwise the keys held answer at once.
    ///
    /// # Errors
    ///
    /// `()` where no keys can be used: none was ever read, or the last read is [`KEPT`] old.
    pub(crate) async fn key(
        &self,
        client: &Client,
        kid: &str,
        now: u64,
    ) -> Result<Option<Key>, ()> {
        let (key, begins, ended) = {
            let mut held = self.shared.held();
            let key = held.key(kid, now);
            let known = matches!(key, Ok(Some(_)));
            let begins = held.due(now) && (!known || held.old(now));
            if begins {
                held.reading = true;
                held.tried = Some(now);
            }
            let waits = held.reading && !known;
            // Made here, under the lock and before `begin`, so it is woken by the read's end
            // however soon that comes: `notify_waiters` wakes only a `Notified` made before it, and
            // with no runtime the read ends inside `begin`.
            (key, begins, waits.then(|| self.shared.ended.notified()))
        };
        if begins {
            self.begin(client, now);
        }
        let Some(ended) = ended else {
            return key;
        };
        ended.await;
        self.shared.held().key(kid, now)
    }

    /// Begins the read of the set asked for at `now`, a task of the call's runtime that runs beside
    /// the call; with no runtime, the read ends at once, having read nothing.
    fn begin(&self, client: &Client, now: u64) {
        let reading = Reading(Arc::clone(&self.shared));
        let (client, address) = (client.clone(), self.address.clone());
        if let Ok(runtime) = Handle::try_current() {
            drop(runtime.spawn(async move {
                let keys = read(&client, &address).await;
                reading.ended(keys, now);
            }));
        }
    }
}

/// A read in flight. However it ends, with keys, with none, or dropped with its runtime, it is
/// no longer in flight, and the calls that wait for it are woken.
struct Reading(Arc<Shared>);

impl Reading {
    /// Ends the read begun at `now`, keeping `keys` where they were read.
    fn ended(self, keys: Option<Vec<Key>>, now: u64) {
        if let Some(keys) = keys {
            let mut held = self.0.held();
            held.keys = keys;
            held.read = Some(now);
        }
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        self.0.held().reading = false;
        self.0.ended.notify_waiters();
    }
}

/// Returns the keys that the set at `address` holds, or none where it cannot be read: no answer
/// in time, a status other than 200, a body past [`LARGEST`], or no key set.
async fn read(client: &Client, address: &Url) -> Option<Vec<Key>> {
    let mut answer = client.get(address.clone()).send().await.ok()?;
    if answer.status() != StatusCode::OK {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.ok()? {
        body.extend_from_slice(&chunk);
        if body.len() > LARGEST {
            return None;
        }
    }
    let set: Value = serde_json::from_slice(&body).ok()?;
    let keys = set.get("keys")?.as_array()?;
    Some(keys.iter().filter_map(key).collect())
}

/// Returns the key that `jwk` writes, where it is one that is held.
fn key(jwk: &Value) -> Option<Key> {
    let text = |name: &str| jwk.get(name).and_then(Value::as_str);
    let bytes = |name: &str| text(name).and_then(|text| URL_SAFE_NO_PAD.decode(text).ok());
    if text("use").is_some_and(|used| used != "sig") {
        return None;
    }
    let (algorithm, public) = match (text("kty")?, text("crv")) {
        ("RSA", _) => (
            Algorithm::Rs256,
            Public::Rsa {
                n: bytes("n")?,
                e: bytes("e")?,
            },
        ),
        ("EC", Some("P-256")) => {
            let (x, y) = (bytes("x")?, bytes("y")?);
            if x.len() != 32 || y.len() != 32 {
                return None;
            }
            (Algorithm::Es256, Public::Ec([&[4][..], &x, &y].concat()))
        }
        _ => return None,
    };
    let named = match algorithm {
        Algorithm::Rs256 => "RS256",
        Algorithm::Es256 => "ES256",
    };
    if text("alg").is_some_and(|alg| alg != named) {
        return None;
    }
    Some(Key {
        kid: text("kid")?.to_owned(),
        algorithm,
        public,
    })
}
