// SPDX-License-Identifier: Apache-2.0
//! The server a client calls, named by its URL, in one written form, so that a retry names its server as its caller did and two spellings of one URL are one server.
//!
//! A server is named by its URL and not by an address, because an address is
//! what a name resolved to once: a later process may resolve it to another,
//! and would withhold every retry of the first. So the URL is the server's
//! name in a literal retry, and a client's server is the same URL or another
//! server. The client parses the URL itself, with hyper's reader of URIs, and
//! takes only what it can call: `https` or `http`, a host and a port. The
//! scheme is part of the name: `http://h:p` and `https://h:p` are two servers.

use std::fmt;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::str::FromStr;

use hyper::Uri;
use hyper::http::uri::Scheme;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use wire::Text;

/// The port of a URL of `http` that names none.
const HTTP_PORT: u16 = 80;

/// The port of a URL of `https` that names none.
const HTTPS_PORT: u16 = 443;

/// The server a client calls, named by its URL: `https://` or `http://`, a host, which is a name or an address, and a port.
///
/// It is written in one form, `<scheme>://<host>:<port>`: the scheme and
/// the host in lower case, an address as the standard library writes it, one
/// of IPv6 in brackets, and the port always, 443 for `https` and 80 for `http`
/// where the URL names none. Two URLs that differ only in those ways are one
/// server; a name and the address it resolves to are two, and so are the same
/// host and port under the two schemes. It is read from a URL of `https` or
/// `http` with a host, a port written in digits alone from 1 to 65535 or none,
/// and nothing after them but a `/`: no user, no path, query or fragment, since
/// a server of the API's version 1 is called at its root. A port written
/// otherwise is refused, never read as none, so that no call goes to a port its
/// caller did not name.
///
/// A host is taken only where it is plain, so that every client, in any
/// language, reads it as the one host it connects to, and none rewrites it: an
/// IPv6 address in brackets; an IPv4 address written as four decimal numbers
/// from 0 to 255 with no leading zero; or a name of ASCII letters, digits and
/// `-._~!$&'()*+,;=`, whose last label is no number. A name outside ASCII is
/// written in its `xn--` form. A host that a reader of URLs would take for an
/// IPv4 address written otherwise, short, octal, hexadecimal or with a last
/// dot, is refused, since readers disagree on the address it is.
///
/// # Examples
///
/// ```
/// use std::net::SocketAddr;
/// use munus_client::{Server, Uncallable};
///
/// let server: Server = "HTTP://LocalHost:7117/".parse()?;
/// assert_eq!(server.to_string(), "http://localhost:7117");
///
/// let address = Server::from(SocketAddr::from(([127, 0, 0, 1], 7117)));
/// assert_eq!(address, "http://127.0.0.1:7117".parse()?);
/// assert_ne!(address, server);
///
/// let secured: Server = "https://munus.example".parse()?;
/// assert_eq!(secured.to_string(), "https://munus.example:443");
/// assert_ne!(secured, "http://munus.example:443".parse()?);
///
/// assert_eq!("ftp://localhost:7117".parse::<Server>(), Err(Uncallable));
/// assert_eq!("http://localhost:71170".parse::<Server>(), Err(Uncallable));
/// # Ok::<(), Uncallable>(())
/// ```
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Server {
    /// Whether the server is called over TLS: written `https`.
    secured: bool,
    /// The host as the URL is written with it: a name in lower case, or an address, IPv6 in brackets.
    host: String,
    /// The port.
    port: u16,
}

impl Server {
    /// Returns the server's host and port as a `host` header states them, which is also what a connection is made to: an address, or each address a name resolves to.
    pub(crate) fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// Says whether the server is called over TLS: its URL is `https`.
    pub(crate) const fn secured(&self) -> bool {
        self.secured
    }

    /// Returns the host as a certificate names it: a name, or an address with no brackets.
    pub(crate) fn host(&self) -> &str {
        (self.host.strip_prefix('['))
            .and_then(|inner| inner.strip_suffix(']'))
            .unwrap_or(&self.host)
    }
}

/// A text that names no server the client calls: no URL, or one of another scheme than `https` and `http`, with no host, with a port that is not digits alone from 1 to 65535, or with a user, a path, a query or a fragment.
///
/// It says what the client calls, and echoes nothing of the text, which may
/// hold a user's secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uncallable;

impl fmt::Display for Uncallable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "The server is no URL the client calls. Write it `https://<host>` or `https://<host>:<port>`, or `http://<host>:<port>` for a server on this machine or a private network, the port in digits from 1 to 65535, with no user, path, query or fragment; its host an IPv6 address in brackets, an IPv4 address of four decimal numbers from 0 to 255 with no leading zero, or a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number, a name outside ASCII written in its `xn--` form.",
        )
    }
}

impl std::error::Error for Uncallable {}

impl From<SocketAddr> for Server {
    /// Returns the server at `address`, whose URL is `http://` and the address.
    fn from(address: SocketAddr) -> Self {
        Self {
            secured: false,
            host: written(address.ip()),
            port: address.port(),
        }
    }
}

impl FromStr for Server {
    type Err = Uncallable;

    /// Returns the server that the URL `text` names.
    ///
    /// # Errors
    ///
    /// [`Uncallable`] where `text` is no URL of `https` or `http` with a host, names a
    /// port that is not digits alone from 1 to 65535, or names a user, a path,
    /// a query or a fragment.
    fn from_str(text: &str) -> Result<Self, Uncallable> {
        let url: Uri = text.parse().map_err(|_| Uncallable)?;
        let authority = url.authority().ok_or(Uncallable)?;
        let secured = url.scheme() == Some(&Scheme::HTTPS);
        let whole = (secured || url.scheme() == Some(&Scheme::HTTP))
            && !authority.as_str().contains('@')
            && url.path() == "/"
            && url.query().is_none()
            && !text.contains('#')
            && !authority.host().is_empty();
        if !whole {
            return Err(Uncallable);
        }
        let host = authority.host();
        let inner = (host.strip_prefix('[')).and_then(|inner| inner.strip_suffix(']'));
        let host = match inner {
            Some(inner) => written(IpAddr::V6(
                inner.parse::<Ipv6Addr>().map_err(|_| Uncallable)?,
            )),
            None if plain(host) => host
                .parse::<IpAddr>()
                .map_or_else(|_| host.to_ascii_lowercase(), written),
            None => return Err(Uncallable),
        };
        let named = if secured { HTTPS_PORT } else { HTTP_PORT };
        Ok(Self {
            secured,
            port: port(authority.as_str(), authority.host(), named)?,
            host,
        })
    }
}

/// Returns the port that `authority` names after its host `host`: `named`, the scheme's own,
/// where nothing follows the host, and where a port does, that port, read as it is written. A user before the host is no
/// part of it, as for hyper's reader of the host: the reading of a server refuses one on its own.
///
/// # Errors
///
/// [`Uncallable`] where what follows the host is not `:` and digits alone of a whole number from
/// 1 to 65535: no sign, no letter, no empty port and no port 0, each of which a reader of numbers
/// might take for another port or for none.
fn port(authority: &str, host: &str, named: u16) -> Result<u16, Uncallable> {
    let host_and_port = authority.rsplit('@').next().unwrap_or(authority);
    let after = host_and_port.strip_prefix(host).ok_or(Uncallable)?;
    if after.is_empty() {
        return Ok(named);
    }
    let digits = after.strip_prefix(':').ok_or(Uncallable)?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Uncallable);
    }
    match digits.parse::<u16>() {
        Ok(0) | Err(_) => Err(Uncallable),
        Ok(port) => Ok(port),
    }
}

impl fmt::Display for Server {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let scheme = if self.secured { "https" } else { "http" };
        write!(formatter, "{scheme}://{}:{}", self.host, self.port)
    }
}

impl fmt::Debug for Server {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("Server")
            .field(&format_args!("{self}"))
            .finish()
    }
}

impl Serialize for Server {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Server {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// Whether `host`, a host written outside brackets, is plain: a name of ASCII letters, digits and
/// `-._~!$&'()*+,;=` whose last label, a last dot aside, is no number as the URL standard reads one
/// (digits, or `0x` and hexadecimal digits); or an IPv4 address of four decimal numbers from 0 to
/// 255, each with no leading zero, and no last dot. Every client takes the same hosts.
fn plain(host: &str) -> bool {
    let named = host
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=".contains(&byte));
    let last = (host.strip_suffix('.').unwrap_or(host).rsplit('.').next()).unwrap_or_default();
    let hexadecimal = last.strip_prefix("0x").or_else(|| last.strip_prefix("0X"));
    let numeric = (!last.is_empty() && last.bytes().all(|byte| byte.is_ascii_digit()))
        || hexadecimal.is_some_and(|digits| digits.bytes().all(|byte| byte.is_ascii_hexdigit()));
    named && (!numeric || dotted(host))
}

/// Whether `host` is four decimal numbers from 0 to 255 joined by dots, each with no leading zero.
fn dotted(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|part| {
            (1..=3).contains(&part.len())
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && (part.len() == 1 || !part.starts_with('0'))
                && part.parse::<u16>().is_ok_and(|number| number <= 255)
        })
}

/// Returns `address` as a URL's host writes it: as the standard library writes it, one of IPv6 in brackets.
fn written(address: IpAddr) -> String {
    match address {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => format!("[{v6}]"),
    }
}

/// Returns the path of the route `name` of the space `space`, the space written so that any text is one segment of it.
pub(crate) fn route(space: &Text, name: &str) -> String {
    format!("/v1/spaces/{}/{name}", segment(space.as_str()))
}

/// Returns `text` as one segment of a path: each byte but a letter, a digit, `-`, `.`, `_` and `~` written `%` and two hexadecimal digits (RFC 3986, section 2.1).
fn segment(text: &str) -> String {
    let mut segment = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            segment.push(char::from(byte));
        } else {
            segment.push('%');
            for half in [byte >> 4, byte & 0x0F] {
                if let Some(digit) = char::from_digit(u32::from(half), 16) {
                    segment.push(digit.to_ascii_uppercase());
                }
            }
        }
    }
    segment
}
