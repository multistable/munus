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
            "The server is no URL the client calls. Write it `https://<host>` or `https://<host>:<port>`, or `http://<host>:<port>` for a server on this machine or a private network, the port in digits from 1 to 65535, with no user, path, query or fragment.",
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
            None => host
                .parse::<IpAddr>()
                .map_or_else(|_| host.to_ascii_lowercase(), written),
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

#[cfg(test)]
mod tests {
    use super::{Server, Uncallable};

    /// A URL is read as the server it names, in one written form, and a URL the client cannot call
    /// is refused.
    ///
    /// Scenario: URLs of `http` and of `https`, of a name and of addresses of both kinds, with and
    /// without a port and a last `/`, in upper case and lower, the ports 1 and 65535 among them;
    /// and URLs of either scheme that name a port past 65535, of letters, of letters after digits,
    /// 0, with a sign or empty, another scheme, no scheme, a user, a path, a query, a fragment, no
    /// host, or an address of IPv6 that is not one.
    ///
    /// Expected behavior:
    /// - each of the first is the server written with its scheme in lower case, the host in lower
    ///   case or as the standard library writes its address, and the port: 443 for `https` and 80
    ///   for `http` where none is named;
    /// - each of the second is refused as a URL the client does not call, and none is read as
    ///   either scheme's port.
    #[test]
    fn a_url_is_read_as_the_server_it_names_in_one_form_and_one_the_client_cannot_call_is_refused()
    {
        let read = [
            ("http://127.0.0.1:7117", "http://127.0.0.1:7117"),
            ("http://127.0.0.1:7117/", "http://127.0.0.1:7117"),
            ("HTTP://LocalHost:7117", "http://localhost:7117"),
            ("http://munus.example", "http://munus.example:80"),
            ("http://localhost:65535", "http://localhost:65535"),
            ("http://localhost:1", "http://localhost:1"),
            ("http://[::1]:7117", "http://[::1]:7117"),
            ("http://[0:0:0:0:0:0:0:1]:7117", "http://[::1]:7117"),
            (
                "http://[::FFFF:127.0.0.1]:7117",
                "http://[::ffff:127.0.0.1]:7117",
            ),
            ("https://munus.example", "https://munus.example:443"),
            ("https://munus.example/", "https://munus.example:443"),
            ("https://munus.example:8443", "https://munus.example:8443"),
            ("HTTPS://Munus.Example:8443", "https://munus.example:8443"),
            ("https://127.0.0.1:7117", "https://127.0.0.1:7117"),
            ("https://[::1]", "https://[::1]:443"),
        ];
        let refused = [
            "http://localhost:65536",
            "http://localhost:99999999999",
            "http://localhost:abc",
            "http://localhost:7117abc",
            "http://localhost:0",
            "http://localhost:+7117",
            "http://localhost:-7117",
            "http://localhost:",
            "http://[::1]:abc",
            "ftp://127.0.0.1:7117",
            "ws://127.0.0.1:7117",
            "127.0.0.1:7117",
            "localhost",
            "http://ana@127.0.0.1:7117",
            "http://127.0.0.1:7117/v1",
            "http://127.0.0.1:7117/?a=b",
            "http://127.0.0.1:7117/#top",
            "http://:7117",
            "http://[::g]:7117",
            "https://munus.example:0",
            "https://munus.example:",
            "https://munus.example:443x",
            "https://ana@munus.example",
            "https://ana:secret@munus.example:8443",
            "https://munus.example/v1",
            "https://munus.example/?a=b",
            "https://munus.example/#top",
            "https://:8443",
            "",
        ];

        for (url, written) in read {
            assert_eq!(
                url.parse::<Server>().map(|server| server.to_string()),
                Ok(written.to_owned()),
                "{url}"
            );
        }
        for url in refused {
            assert_eq!(url.parse::<Server>(), Err(Uncallable), "{url}");
        }
    }
}
