// SPDX-License-Identifier: Apache-2.0
//! The texts of the reasons that the command line gives about how it reaches a served munus by its
//! URL: no server named, no credential, none it could get, and one the server did not take. None
//! quotes a credential: a credential is never shown.

/// What `no_server` says.
pub(super) const NO_SERVER_MESSAGE: &str = "No server is named for the command to reach.";
/// The usual causes of `no_server`.
pub(super) const NO_SERVER: &str = "The line gives neither `--data`, for a development server on this machine, nor `--server`; `MUNUS_SERVER` is unset or empty; and the profile names no `server`, or there is no profile where `munus config show` looks for it.";
/// What to do about `no_server`.
pub(super) const NO_SERVER_FIX: &str = "Name the server's URL with `--server`, with `MUNUS_SERVER`, or as `server` in the profile; or name a development server's data directory with `--data`.";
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
pub(super) const CREDENTIAL_UNUSABLE_FIX: &str = "Where `source` names a command, run it yourself, which says why it printed none, and sign in where it asks; if it timed out, raise `credential_wait`; where it is `credential`, make the first word of that list in the profile a program, by its path or its name, that prints the credential, and if a credential was written there, take it out; where it is `MUNUS_TOKEN`, set that to the credential alone. Then call again.";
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
