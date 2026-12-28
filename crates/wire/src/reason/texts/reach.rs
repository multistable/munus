// SPDX-License-Identifier: Apache-2.0
//! The texts of the reasons that the command line gives about how it reaches a served munus by its
//! URL: no server named, one it cannot trust with the token, no credential, none it could get, and
//! one the server did not take. None quotes a credential: a credential is never shown.

/// What `no_server` says.
pub(super) const NO_SERVER_MESSAGE: &str = "No server is found for the command to reach.";
/// The usual causes of `no_server`.
pub(super) const NO_SERVER: &str = "The line gives neither `--data` nor `--server`, and no token is kept for the port it looks at: the line's `--port`; or, with none, port 7117, where `MUNUS_SERVER` is unset or empty and the profile names no `server`, or there is no profile where `munus config show` looks for it. A development server with no data directory keeps its token in this user's state directory as it starts, unless its port was given as `0`, an issuer names its callers, or the token could not be kept; a server started at that address since with a data directory removes it.";
/// What to do about `no_server`.
pub(super) const NO_SERVER_FIX: &str = "Name the server's URL by `--server`, or, with no `--port`, `MUNUS_SERVER` or the profile's `server`; or one on this machine by `--port`, with `--data <data>` where it has one; else start one at a free port: `munus serve --port <port>`.";
/// What `server_untrusted` says.
pub(super) const SERVER_UNTRUSTED_MESSAGE: &str =
    "The command did not call the server, because it cannot trust the server with the token.";
/// The usual causes of `server_untrusted`.
pub(super) const SERVER_UNTRUSTED: &str = "`in_clear`: the server is written `http://`, and its host is on the public internet, where the token would cross in clear. `certificate`: the server's certificate is not one this machine trusts for the server's host. It was issued by an authority the machine does not trust, it is for another host, or it is out of date; or the machine's trust could not be read. `handshake`: the server at that address speaks no TLS this client does (1.2 or 1.3), as a server speaking plain HTTP there does. In each, nothing was sent. The command line and the Rust client trust the authorities in the keychain on macOS, in the certificate store on Windows, and in the system bundle or `SSL_CERT_FILE` on Linux; the Python client trusts the context its caller gives or, by default, the bundle its Python reads or `SSL_CERT_FILE` names, with the certificate store on Windows as well, and never the keychain on macOS.";
/// What to do about `server_untrusted`.
pub(super) const SERVER_UNTRUSTED_FIX: &str = "By `cause`: `in_clear`, name it `https://` in `--server`, `MUNUS_SERVER` or the profile, then `munus register --role <role>`; `certificate`, add its issuer to this machine's trust, or tell whoever runs it; `handshake`, name its `https` port. Never write `http://` to pass.";
/// What `server_not_plain` says.
pub(super) const SERVER_NOT_PLAIN_MESSAGE: &str = "The session at the command's key names a server whose host is not plain, in itself or in an act it keeps, so the command calls no server.";
/// The usual causes of `server_not_plain`.
pub(super) const SERVER_NOT_PLAIN: &str = "An earlier release kept the session, or an act whose answer was lost, for a server whose host this release does not take, as every munus client reads a host the same way only where it is plain: an IPv6 address in brackets, an IPv4 address of four decimal numbers from 0 to 255 with no leading zero, or a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number. A host such as `127.1`, `0177.0.0.1` or a name outside ASCII is not plain. An owner's file, which `munus rule` keeps apart from every agent's session under the same state directory, `$XDG_STATE_HOME/munus`, else `~/.local/state/munus`, while its act's answer is lost, can be kept for such a server too, and names that act under `unsure`. The command sent nothing, to that host or to any other.";
/// What to do about `server_not_plain`.
pub(super) const SERVER_NOT_PLAIN_FIX: &str = "Run `munus register --role <role>` at the key, its server written plainly (outside ASCII, `xn--`); it gives up and lists acts kept for the old spelling. An owner's file has no start: remove it, giving up its act, then rerun.";

/// What `no_credential` says.
pub(super) const NO_CREDENTIAL_MESSAGE: &str =
    "The command has no credential for the server it reaches.";
/// The usual causes of `no_credential`.
pub(super) const NO_CREDENTIAL: &str = "The command reaches a server by its URL, which takes a credential that an issuer made, not a token from a data directory; `MUNUS_TOKEN` is unset or empty, and the profile names no `credential` command, or there is no profile.";
/// What to do about `no_credential`.
pub(super) const NO_CREDENTIAL_FIX: &str = "Name, as `credential` in the profile, a command that prints a credential for the server, or set `MUNUS_TOKEN` to one; never write the credential itself in the profile or on the line.";
/// What `credential_unusable` says.
pub(super) const CREDENTIAL_UNUSABLE_MESSAGE: &str =
    "The command got no credential that it can send.";
/// The usual causes of `credential_unusable`.
pub(super) const CREDENTIAL_UNUSABLE: &str = "The profile's `credential` command names no program as its first word, as where the credential itself was written there; or it could not be started, was stopped by a signal, exited with another status than 0, did not end within the profile's `credential_wait`, 30 seconds unless it says, and was killed with every program it started, or printed on its standard output nothing, more than one line, a space, a control or a character beyond ASCII inside the credential, or more than 8 KiB; or `MUNUS_TOKEN` holds more than one line, such a character or more than 8 KiB. The command's standard error is never read, and nothing it printed is shown.";
/// What to do about `credential_unusable`.
pub(super) const CREDENTIAL_UNUSABLE_FIX: &str = "Where `source` is the profile's `credential`, make its first word a program, never the credential; where `MUNUS_TOKEN`, put the credential alone; where a command, run it and sign in, or raise `credential_wait` if it timed out. Then call again.";
/// What `credential_refused` says.
pub(super) const CREDENTIAL_REFUSED_MESSAGE: &str =
    "The server did not take the credential that the command sent.";
/// The usual causes of `credential_refused`.
pub(super) const CREDENTIAL_REFUSED: &str = "The credential has expired, or was made for another server: by an issuer, for an audience or for an organisation that the server's settings do not trust. One that the profile's `credential` command printed was got again once, at the server's first refusal, and refused again.";
/// What to do about `credential_refused`.
pub(super) const CREDENTIAL_REFUSED_FIX: &str = "Where `source` names a command, sign in again through it; where it is `MUNUS_TOKEN`, set a new credential there. Then call again; if refused again, tell whoever runs the server which issuer made the credential.";

pub(super) const AGENT_UNFIT_MESSAGE: &str = "The agent at the card's URL cannot be fronted: its card, its interface, its credential or its address is one this runtime cannot use.";

pub(super) const AGENT_UNFIT: &str = "`munus front` stopped: at its start, reading the agent's card once, or while it ran, on what no wait mends. `why` says what it met. `unreached`, the card could not be fetched, or did not read as a card; `no_interface`, the card names no interface in JSON-RPC or HTTP+JSON at `1.0`, `named` listing those it names; `scheme`, the card asks for a credential in a scheme other than HTTP's bearer or an API key in a header, `named` naming it; `address`, an address the card or its interface resolves to is not public and no `--allow` range holds it, is a cloud's metadata service, which none may allow, or is reached over `http` and is neither the machine's own loopback nor in an `--allow` range, so that the agent's credential would go in clear, `named` naming it; `credential`, the file `--agent-token` names is missing or unreadable, the card asks for a credential and none is named, or the agent refused its credential twice in a row while the front ran, the file read again between. Nothing is said of the credential itself.";

pub(super) const AGENT_UNFIT_FIX: &str = "By `why`: `unreached`, serve the card there; `no_interface`, offer JSON-RPC or HTTP+JSON at `1.0`; `scheme`, ask for a bearer or header key; `address`, serve over `https`, or else allow its range; `credential`, name a readable `--agent-token`.";
