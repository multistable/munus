// SPDX-License-Identifier: Apache-2.0
//! A door on the loopback address, in `http` or over TLS, that answers each bell as its test
//! scripts, and keeps what each bell carried; the authority that signs a door's certificate; and
//! what connects in a test of an address off this machine, opening nothing.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use munus_door_http::{Connect, Connecting, Trust};
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};

/// A certificate authority made for one test run, which signs doors' certificates.
pub struct Authority(CertifiedIssuer<'static, KeyPair>);

impl Authority {
    /// Makes one.
    pub fn new() -> Self {
        let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        Self(CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap())
    }

    /// The trust that holds it alone.
    pub fn trust(&self) -> Trust {
        Trust::Bundle(self.0.pem().into_bytes())
    }

    /// The server's side of TLS for a door whose certificate it signed for `host`.
    pub fn served(&self, host: &str) -> Arc<ServerConfig> {
        let key = KeyPair::generate().unwrap();
        let signed = (CertificateParams::new(vec![host.to_owned()]).unwrap())
            .signed_by(&key, &self.0)
            .unwrap();
        let der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let builder = ServerConfig::builder_with_provider(Arc::new(default_provider()));
        Arc::new(
            (builder.with_safe_default_protocol_versions().unwrap())
                .with_no_client_auth()
                .with_single_cert(vec![signed.der().clone()], der)
                .unwrap(),
        )
    }
}

/// A bell as the door read it: its request line, its headers by their names in lower case, and
/// its body.
#[derive(Clone, Debug, Default)]
pub struct Bell {
    /// The request's line.
    pub line: String,
    /// The headers.
    pub headers: BTreeMap<String, String>,
    /// The body.
    pub body: String,
}

/// A scripted door, until it is dropped.
pub struct Scripted {
    /// Its URL.
    pub url: String,
    /// Each bell it read.
    bells: Arc<Mutex<Vec<Bell>>>,
    /// Dropped with the door, which lets a door that holds its answer go.
    _release: Sender<()>,
}

impl Scripted {
    /// Returns a door in `http` that answers each bell with `status`, `headers` and `body`, or
    /// holds it unanswered where `status` is none.
    pub fn answering(status: Option<u16>, headers: &str, body: &str) -> Self {
        Self::started(None, status, headers, body)
    }

    /// Returns a door over TLS, its side of TLS `served`, that answers each bell 200 with `body`.
    pub fn secured(served: Arc<ServerConfig>, body: &str) -> Self {
        Self::started(Some(served), Some(200), "", body)
    }

    /// Returns the door, over TLS where `served` says, answering as [`Scripted::answering`].
    fn started(
        served: Option<Arc<ServerConfig>>,
        status: Option<u16>,
        headers: &str,
        body: &str,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let scheme = if served.is_some() { "https" } else { "http" };
        let url = format!("{scheme}://{}/bell", listener.local_addr().unwrap());
        let bells = Arc::new(Mutex::new(Vec::new()));
        let (release, released) = channel::<()>();
        let script = Script {
            status,
            headers: headers.to_owned(),
            body: body.to_owned(),
            kept: Arc::clone(&bells),
            released: Mutex::new(released),
        };
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                match &served {
                    None => script.answer(stream),
                    Some(served) => {
                        if let Ok(connection) = ServerConnection::new(Arc::clone(served)) {
                            script.answer(StreamOwned::new(connection, stream));
                        }
                    }
                }
            }
        });
        Self {
            url,
            bells,
            _release: release,
        }
    }

    /// Returns each bell it read.
    pub fn bells(&self) -> Vec<Bell> {
        self.bells.lock().unwrap().clone()
    }
}

/// How a door answers, and what it keeps.
struct Script {
    /// The status it answers, or none, to hold a bell unanswered.
    status: Option<u16>,
    /// The headers it answers with, each line ended.
    headers: String,
    /// The body it answers with.
    body: String,
    /// Each bell it read.
    kept: Arc<Mutex<Vec<Bell>>>,
    /// Given up when the door is dropped, which lets a bell held go.
    released: Mutex<Receiver<()>>,
}

impl Script {
    /// Reads a bell off `stream` and answers it, or holds it; a connection that carries no bell,
    /// as one whose handshake failed, is kept as nothing.
    fn answer<S: Read + Write>(&self, mut stream: S) {
        let bell = heard(&mut stream);
        if bell.line.is_empty() {
            return;
        }
        self.kept.lock().unwrap().push(bell);
        let Some(status) = self.status else {
            let _released = self.released.lock().unwrap().recv();
            return;
        };
        let answer = format!(
            "HTTP/1.1 {status} Door\r\n{}content-length: {}\r\nconnection: close\r\n\r\n{}",
            self.headers,
            self.body.len(),
            self.body
        );
        let _sent = stream.write_all(answer.as_bytes());
        let _flushed = stream.flush();
    }
}

/// Reads a bell off `stream`: its head, then as much body as it declares.
fn heard<S: Read>(stream: &mut S) -> Bell {
    let mut reader = BufReader::new(stream);
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) <= 2 {
            break;
        }
        lines.push(line.trim_end().to_owned());
    }
    let mut bell = Bell {
        line: lines.first().cloned().unwrap_or_default(),
        ..Bell::default()
    };
    for header in lines.iter().skip(1) {
        if let Some((name, value)) = header.split_once(':') {
            bell.headers
                .insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let declared: usize = (bell.headers.get("content-length"))
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; declared];
    let _read = reader.read_exact(&mut body);
    bell.body = String::from_utf8_lossy(&body).into_owned();
    bell
}

/// What opens a bell's connection in a test of an address off this machine: it keeps each address
/// it is asked, and opens nothing, so that no bell can reach that address, whatever the code does.
#[derive(Default)]
pub struct Counting(Mutex<Vec<SocketAddr>>);

impl Counting {
    /// Returns each address it was asked to connect to.
    pub fn asked(&self) -> Vec<SocketAddr> {
        self.0.lock().unwrap().clone()
    }
}

impl Connect for Counting {
    fn connect(&self, address: SocketAddr) -> Connecting<'_> {
        self.0.lock().unwrap().push(address);
        Box::pin(async { Err(std::io::Error::from(std::io::ErrorKind::ConnectionRefused)) })
    }
}
