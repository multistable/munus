// SPDX-License-Identifier: Apache-2.0
//! An issuer's keys: read from the address its settings pin, held by `kid`, and read again when
//! they are old or lack a token's `kid`, never twice within [`FLOOR`]; the last keys read kept for
//! [`KEPT`] while a read fails.
//!
//! A key set is a JSON object whose `keys` hold JWKs. A key is held where it names a `kid`, is for
//! signing or says nothing of its use, and is an RSA key, or an EC key on P-256; an `alg` it names
//! must be RS256 for the one and ES256 for the other. Any other key is passed over, so that a set
//! that also publishes keys of other kinds is read whole.

use std::time::Duration;

use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_FIXED, RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents, UnparsedPublicKey,
};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::{Client, StatusCode, Url};
use serde_json::Value;
use tokio::sync::Mutex;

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
    /// What was last read, held while a read is made, so that two calls never read at once.
    held: Mutex<Held>,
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
            held: Mutex::new(Held::default()),
        })
    }

    /// Returns the key that `kid` names at `now`, reading the set again first where the keys are
    /// [`FRESH`] old or lack it and no read was tried within [`FLOOR`]; none where the set holds
    /// no such key.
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
        let mut held = self.held.lock().await;
        let old = held
            .read
            .is_none_or(|read| now >= read.saturating_add(FRESH));
        let lacking = !held.keys.iter().any(|key| key.kid == kid);
        let tried = held
            .tried
            .is_some_and(|tried| now < tried.saturating_add(FLOOR));
        if (old || lacking) && !tried {
            held.tried = Some(now);
            if let Some(keys) = read(client, &self.address).await {
                held.keys = keys;
                held.read = Some(now);
            }
        }
        if held
            .read
            .is_none_or(|read| now >= read.saturating_add(KEPT))
        {
            return Err(());
        }
        Ok(held.keys.iter().find(|key| key.kid == kid).cloned())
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
