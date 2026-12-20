// SPDX-License-Identifier: Apache-2.0
//! Fixture issuers: each a key made by the test, a server of its key set on a port of the
//! loopback address that counts its reads and can be made to fail or to hang, and the tokens it
//! signs; and the adapter over them, on a clock the test moves.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _, RSA_PKCS1_SHA256, RsaKeyPair,
};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use identity::{Identified, Identity as _, Presented, Unidentified};
use munus_identity_oidc::{Issuer, Oidc};
use serde_json::{Value, json};

use crate::driven::{LONGEST, within};

/// The time the tests start at, in seconds since the Unix epoch.
pub const START: u64 = 1_800_000_000;

/// The platform's `iss`.
pub const PLATFORM: &str = "https://platform.example/auth";

/// The `iss` of a platform's issuer that mints the plane's token.
pub const EXAMPLE: &str = "https://platform.example";

/// The organisation that issuer is set to require, the space's.
pub const ORG: &str = "acme";

/// An EKS cluster's `iss`, as AWS's documentation writes one.
pub const CLUSTER: &str =
    "https://oidc.eks.eu-west-1.amazonaws.com/id/EXAMPLED539D4633E53DE1B71EXAMPLE";

/// A key that signs: an issuer's own.
pub enum Signer {
    /// An EC key on P-256, signing ES256.
    Ec(EcdsaKeyPair),
    /// An RSA key of 2048 bits, signing RS256.
    Rsa(RsaKeyPair),
}

impl Signer {
    /// Returns a new EC key.
    pub fn ec() -> Self {
        Self::Ec(EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap())
    }

    /// Returns a new RSA key.
    pub fn rsa() -> Self {
        Self::Rsa(RsaKeyPair::generate(KeySize::Rsa2048).unwrap())
    }

    /// Returns the algorithm it signs in.
    pub const fn algorithm(&self) -> &'static str {
        match self {
            Self::Ec(_) => "ES256",
            Self::Rsa(_) => "RS256",
        }
    }

    /// Returns its public key as a JWK named `kid`.
    pub fn jwk(&self, kid: &str) -> Value {
        let b64 = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
        match self {
            Self::Ec(key) => {
                let point = key.public_key().as_ref();
                json!({
                    "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": kid,
                    "x": b64(&point[1..33]), "y": b64(&point[33..65]),
                })
            }
            Self::Rsa(key) => {
                let (n, e) = integers(key.public_key().as_ref());
                json!({ "kty": "RSA", "use": "sig", "alg": "RS256", "kid": kid, "n": b64(n), "e": b64(e) })
            }
        }
    }

    /// Returns its signature over `signed`.
    pub fn sign(&self, signed: &[u8]) -> Vec<u8> {
        let random = SystemRandom::new();
        match self {
            Self::Ec(key) => key.sign(&random, signed).unwrap().as_ref().to_vec(),
            Self::Rsa(key) => {
                let mut signature = vec![0; key.public_modulus_len()];
                key.sign(&RSA_PKCS1_SHA256, &random, signed, &mut signature)
                    .unwrap();
                signature
            }
        }
    }
}

/// Returns the two integers of `der`, an RSA public key as PKCS #1 writes it, a sequence of the
/// modulus and the exponent, each without the zero that keeps it positive.
fn integers(der: &[u8]) -> (&[u8], &[u8]) {
    /// Returns the length that `at` begins with, and what follows it.
    fn length(at: &[u8]) -> (usize, &[u8]) {
        match at {
            [short @ 0..=0x7f, rest @ ..] => (usize::from(*short), rest),
            [long, rest @ ..] => {
                let (bytes, rest) = rest.split_at(usize::from(long & 0x7f));
                (
                    bytes
                        .iter()
                        .fold(0, |sum, byte| sum << 8 | usize::from(*byte)),
                    rest,
                )
            }
            [] => (0, at),
        }
    }
    /// Returns the integer `at` begins with, and what follows it.
    fn integer(at: &[u8]) -> (&[u8], &[u8]) {
        let (long, rest) = length(&at[1..]);
        let (value, rest) = rest.split_at(long);
        (value.strip_prefix(&[0]).unwrap_or(value), rest)
    }
    let (_, sequence) = length(&der[1..]);
    let (n, rest) = integer(sequence);
    (n, integer(rest).0)
}

/// Returns the token whose header is `header` and claims `claims`, signed by `signer`.
pub fn signed(signer: &Signer, header: &Value, claims: &Value) -> String {
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(serde_json::to_vec(value).unwrap());
    let unsigned = format!("{}.{}", part(header), part(claims));
    let signature = URL_SAFE_NO_PAD.encode(signer.sign(unsigned.as_bytes()));
    format!("{unsigned}.{signature}")
}

/// What a server of a key set answers, and whether it holds each request unanswered until told.
struct Answering {
    /// The status of its answer's line.
    status: u16,
    /// Its answer's body.
    body: String,
    /// Whether it holds each request unanswered.
    hanging: bool,
}

/// A server of a key set on a port of the loopback address, which counts its reads, until it is
/// dropped.
pub struct KeySet {
    /// Where it listens.
    at: SocketAddr,
    /// What it answers.
    answering: Arc<Mutex<Answering>>,
    /// Wakes the requests it holds unanswered once it is told what to answer.
    told: Arc<Condvar>,
    /// How many requests it has read.
    reads: Arc<AtomicUsize>,
    /// Whether it should stop.
    stop: Arc<AtomicBool>,
    /// Its thread.
    thread: Option<JoinHandle<()>>,
}

impl KeySet {
    /// Returns a server that answers 200 with `keys`, as a key set.
    pub fn serving(keys: &[Value]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let answering = Arc::new(Mutex::new(Answering {
            status: 200,
            body: json!({ "keys": keys }).to_string(),
            hanging: false,
        }));
        let told = Arc::new(Condvar::new());
        let reads = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::spawn({
            let (answering, told) = (answering.clone(), told.clone());
            let (reads, stop) = (reads.clone(), stop.clone());
            move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(stream) = stream {
                        reads.fetch_add(1, Ordering::SeqCst);
                        answer(&stream, &answering, &told);
                    }
                }
            }
        });
        Self {
            at,
            answering,
            told,
            reads,
            stop,
            thread: Some(thread),
        }
    }

    /// Returns the address of the key set at `path`.
    pub fn address(&self, path: &str) -> String {
        format!("http://{}{path}", self.at)
    }

    /// Makes it answer `status` with `body` from now on, and the requests it holds at once.
    pub fn answer(&self, status: u16, body: String) {
        *self.answering.lock().unwrap() = Answering {
            status,
            body,
            hanging: false,
        };
        self.told.notify_all();
    }

    /// Makes it hold each request unanswered, the one it reads and those after, until it is told
    /// what to answer.
    pub fn hang(&self) {
        self.answering.lock().unwrap().hanging = true;
    }

    /// Makes it answer 200 with `keys` from now on.
    pub fn publish(&self, keys: &[Value]) {
        self.answer(200, json!({ "keys": keys }).to_string());
    }

    /// Returns how many times it was read.
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl Drop for KeySet {
    fn drop(&mut self) {
        self.answer(503, String::new());
        self.stop.store(true, Ordering::SeqCst);
        let _woken = TcpStream::connect(self.at);
        if let Some(thread) = self.thread.take() {
            let _joined = thread.join();
        }
    }
}

/// Reads a request's head from `stream`, and writes what `answering` says, once it is not hanging.
fn answer(stream: &TcpStream, answering: &Mutex<Answering>, told: &Condvar) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
        line.clear();
    }
    let (status, body) = {
        let held = answering.lock().unwrap();
        let answering = told
            .wait_while(held, |answering| answering.hanging)
            .unwrap();
        (answering.status, answering.body.clone())
    };
    let mut written = stream;
    let _sent = write!(
        written,
        "HTTP/1.1 {status} Fixture\r\nlocation: http://127.0.0.1:9/elsewhere\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// A fixture issuer: its settings, its key and its key set's server.
pub struct Fixture {
    /// The issuer as the adapter's settings name it.
    pub issuer: Issuer,
    /// Its key.
    pub signer: Signer,
    /// The `kid` its key is published under.
    pub kid: String,
    /// The server of its key set.
    pub keys: KeySet,
}

impl Fixture {
    /// Returns the platform's shape: ES256, `iss` `https://platform.example/auth`, its key set at
    /// `/auth/jwks.json`, `aud` `munus-dev`, under the prefix `pl`.
    pub fn platform() -> Self {
        Self::of(Signer::ec(), PLATFORM, "/auth/jwks.json", "munus-dev", "pl")
    }

    /// Returns the shape of a platform's issuer that mints the plane's token: ES256, `iss`
    /// [`EXAMPLE`], its key set at `/keys`, `aud` `munus-dev`, under the prefix `pf`, requiring
    /// the `org` [`ORG`].
    pub fn minting() -> Self {
        let mut minting = Self::of(Signer::ec(), EXAMPLE, "/keys", "munus-dev", "pf");
        minting.issuer.org = Some(ORG.to_owned());
        minting
    }

    /// Returns an EKS cluster's shape: RS256, `iss` an OIDC address, its key set at
    /// `/openid/v1/jwks`, `aud` `munus`, under the prefix `eks`.
    pub fn cluster() -> Self {
        Self::of(Signer::rsa(), CLUSTER, "/openid/v1/jwks", "munus", "eks")
    }

    /// Returns an issuer of `iss` whose key is `signer`, its set at `path`, requiring
    /// `audience`, under `prefix`.
    fn of(signer: Signer, iss: &str, path: &str, audience: &str, prefix: &str) -> Self {
        let kid = format!("{prefix}-key-1");
        let keys = KeySet::serving(&[signer.jwk(&kid)]);
        Self {
            issuer: Issuer {
                issuer: iss.to_owned(),
                jwks: keys.address(path),
                audience: audience.to_owned(),
                prefix: prefix.to_owned(),
                org: None,
            },
            signer,
            kid,
            keys,
        }
    }

    /// Returns the header of its tokens.
    pub fn header(&self) -> Value {
        json!({ "alg": self.signer.algorithm(), "typ": "JWT", "kid": self.kid })
    }

    /// Returns the claims of a token of it for `sub`, as its issuer writes them, issued at
    /// [`START`] for an hour: of the issuer that mints the plane's token, in [`ORG`], its
    /// `principal_kind` the kind `sub` is written under.
    pub fn claims(&self, sub: &str) -> Value {
        let mut claims = json!({
            "iss": self.issuer.issuer, "sub": sub,
            "iat": START, "exp": START + 3_600,
        });
        if self.issuer.issuer == PLATFORM {
            claims["aud"] = json!(self.issuer.audience);
            claims["auth_time"] = json!(START);
            claims["principal_kind"] = json!("operator");
        } else if self.issuer.issuer == EXAMPLE {
            claims["aud"] = json!(self.issuer.audience);
            claims["org"] = json!(ORG);
            claims["principal_kind"] = json!(sub.split_once(':').map_or(sub, |(kind, _)| kind));
        } else {
            claims["aud"] = json!([self.issuer.audience]);
            claims["nbf"] = json!(START);
            claims["kubernetes.io"] =
                json!({ "namespace": "runtime", "serviceaccount": { "name": "registrar" } });
        }
        claims
    }

    /// Returns its token for `sub`, as it issues one.
    pub fn token(&self, sub: &str) -> String {
        signed(&self.signer, &self.header(), &self.claims(sub))
    }

    /// Returns its token for `sub`, acting in the run `run`, as it issues one.
    pub fn run_token(&self, sub: &str, run: &str) -> String {
        self.changed(sub, |claims| claims["run"] = json!(run))
    }

    /// Returns its token for `sub`, issued `seconds` past [`START`] for an hour.
    pub fn token_at(&self, sub: &str, seconds: u64) -> String {
        self.changed(sub, |claims| {
            claims["iat"] = json!(START + seconds);
            claims["exp"] = json!(START + seconds + 3_600);
        })
    }

    /// Returns its token with `claims` changed by `change`.
    pub fn changed(&self, sub: &str, change: impl FnOnce(&mut Value)) -> String {
        let mut claims = self.claims(sub);
        change(&mut claims);
        signed(&self.signer, &self.header(), &claims)
    }
}

/// The adapter over fixture issuers, on a clock the test moves, and a runtime to ask it on.
pub struct Adapter {
    /// The adapter.
    pub oidc: Arc<Oidc>,
    /// The time its clock reads.
    now: Arc<AtomicU64>,
    /// The runtime it is asked on.
    pub runtime: tokio::runtime::Runtime,
}

impl Adapter {
    /// Returns the adapter that trusts each of `fixtures`, its clock at [`START`].
    pub fn over(fixtures: &[&Fixture]) -> Self {
        let now = Arc::new(AtomicU64::new(START));
        let issuers = fixtures
            .iter()
            .map(|fixture| fixture.issuer.clone())
            .collect();
        let clock = {
            let now = now.clone();
            Box::new(move || now.load(Ordering::SeqCst))
        };
        Self {
            oidc: Arc::new(Oidc::new(issuers, clock).unwrap()),
            now,
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap(),
        }
    }

    /// Sets its clock to `seconds` past [`START`].
    pub fn at(&self, seconds: u64) {
        self.now.store(START + seconds, Ordering::SeqCst);
    }

    /// Returns what it answers a call that carries `authorization` and states `stated`, but for how
    /// long the token still holds, which [`Adapter::lasting`] answers.
    pub fn presented(
        &self,
        authorization: &[&str],
        stated: &[&str],
    ) -> Result<Identified, Unidentified> {
        let bytes = |values: &[&str]| {
            values
                .iter()
                .map(|value| value.as_bytes().to_vec())
                .collect()
        };
        let presented = Presented::new(bytes(authorization), bytes(stated));
        self.answered(&presented).map(unlasting)
    }

    /// Returns how long the token `token`, carried as `Bearer`, still holds by what the adapter
    /// answers: [`Adapter::presented`] answers the rest, and leaves that out, as it changes with
    /// the clock.
    pub fn lasting(&self, token: &str) -> Option<Duration> {
        let identified = self.answered(&bearer(token));
        identified.ok().and_then(|identified| identified.lasts)
    }

    /// Returns what it answers `presented`, once every read of keys it began has ended, so that a
    /// read begun beside a call is counted before the test reads on; a call not answered within
    /// [`LONGEST`] fails the test.
    fn answered(&self, presented: &Presented) -> Result<Identified, Unidentified> {
        let call = within(LONGEST, self.oidc.identify(presented));
        let identified = self.runtime.block_on(call);
        assert!(self.settled(), "a read of keys has not ended");
        identified.unwrap_or_else(|| panic!("the adapter did not answer within {LONGEST:?}"))
    }

    /// Returns what it answers a call that carries `token` as `Bearer` and states no principal.
    pub fn identify(&self, token: &str) -> Result<Identified, Unidentified> {
        self.presented(&[&format!("Bearer {token}")], &[])
    }
}

/// Returns what carries `token` as `Bearer`, stating no principal.
pub fn bearer(token: &str) -> Presented {
    Presented::new(vec![format!("Bearer {token}").into_bytes()], Vec::new())
}

/// Returns `identified` but for how long its token still holds, which changes with the clock.
pub fn unlasting(identified: Identified) -> Identified {
    Identified {
        lasts: None,
        ..identified
    }
}

/// Returns the identity named `principal`, for which nothing is asserted.
pub fn principal(principal: &str) -> Identified {
    Identified {
        principal: principal.to_owned(),
        asserted: BTreeMap::new(),
        lasts: None,
    }
}

/// Returns the identity named `principal`, for which the run `run` is asserted.
pub fn in_run(principal: &str, run: &str) -> Identified {
    Identified {
        principal: principal.to_owned(),
        asserted: BTreeMap::from([("run".to_owned(), run.to_owned())]),
        lasts: None,
    }
}
