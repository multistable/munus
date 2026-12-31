// SPDX-License-Identifier: Apache-2.0
//! The texts of the HTTP API's reasons, the refusals of a call before or around the plane: the
//! usual causes of each, named for its reason, so that `causes` keeps one line for each; and the
//! messages and fixes that are too long for their arms: `unavailable`'s message, `door_unreachable`'s
//! fix, and those of the two that the identity seam gives of an issuer's token.

/// The usual causes of `unauthenticated`.
pub(super) const UNAUTHENTICATED: &str = "The call carried no `authorization` header, one not written `Bearer <token>`, or a token the server did not make: another server's, or one from before a restart that made a new token.";
/// The usual causes of `foreign_host`.
pub(super) const FOREIGN_HOST: &str = "The call named no host, or came through another name for this machine, as a web page's own name does once its address is rebound here, or through a proxy that rewrote `Host`.";
/// The usual causes of `unknown_route`.
pub(super) const UNKNOWN_ROUTE: &str = "A word of the path is misspelt, its version `/v1/` is missing, or the route belongs to another version of `munus`.";
/// The usual causes of `wrong_method`.
pub(super) const WRONG_METHOD: &str = "The call used a method that the route does not take, such as a `GET` of a route that takes `POST`.";
/// The usual causes of `too_large`.
pub(super) const TOO_LARGE: &str = "An act carries a whole file, a long log or a large result as its content, or the client sent more than the body it declared.";
/// The usual causes of `malformed`.
pub(super) const MALFORMED: &str = "The body is not JSON, or not the route's shape: a field missing, of another type or not known, an `as` that is neither a seat nor `owner`, a `first` that is not a whole number from 1 to 100, an `after` that does not read as a `more` of the same read, or a `mark` that no item of the seat's `news` carries now; the header `munus-principal` is missing or not text; or a parameter lies outside its range.";
/// The usual causes of `unknown_space`.
pub(super) const UNKNOWN_SPACE: &str = "The space is misspelt, or the server was started with another `--space`: a server serves one space.";
/// The usual causes of `not_built`.
pub(super) const NOT_BUILT: &str = "The call uses an act, a form, a value, a read or a thing that this version does not take yet, or the plane refused it for a reason that the registry does not hold yet; `stop` says which.";
/// What `unavailable` says.
pub(super) const UNAVAILABLE_MESSAGE: &str =
    "The plane's store did not answer, and what was asked may or may not have been done.";
/// The usual causes of `unavailable`.
pub(super) const UNAVAILABLE: &str =
    "The store was busy or stopped, the answer to a commit was lost, or the server was stopping.";
/// The usual causes of `busy`.
pub(super) const BUSY: &str = "Many agents wait at once on one server, each wait holding a connection until what it names ends or its seconds pass, and the server keeps the rest of its connections for acts, signals and reads; or the server is stopping: it answered the waits it held when its drain began, and holds no new one until it has stopped.";
/// The usual causes of `door_unreachable`.
pub(super) const DOOR_UNREACHABLE: &str = "The URL is in a scheme other than `http` and `https`; it names a user or a password, or no host; its host is written as an address that is not public, such as this machine's, a private network's or a cloud's metadata service, which the server's `doors.allow` does not name; or it is in `http` at an address of no private network, where a bell is rung in `https` alone.";
/// What to do about `door_unreachable`.
pub(super) const DOOR_UNREACHABLE_FIX: &str = "Open the door again at an `https` URL with no user or password, or in `http` within a range the server's `doors.allow` names; for a door inside its network, ask whoever runs the server to name the range there.";
/// What `token_refused` says.
pub(super) const TOKEN_REFUSED_MESSAGE: &str =
    "The server did not take the call's token as one that an issuer it trusts made for it.";
/// The usual causes of `token_refused`.
pub(super) const TOKEN_REFUSED: &str = "The detail `check` names the check that failed. `form`: the call carries no `Bearer` token, or one that is not a JWS. `algorithm`: its header names an algorithm other than RS256 or ES256, or its `kid` names a key of the other kind. `claims`: it lacks `iss`, `sub`, `aud`, `exp` or `iat`; an `org`, `principal_kind` or `run` is not text or is empty; or a platform's token names no `principal_kind` of `user`, `operator` or `agent`, or one other than its `sub` is written under. `issuer`: its `iss` names no issuer of the server's settings. `key`: its `kid` names no key that the issuer publishes, or one first published within the last minute, since the server reads an issuer's keys at most once a minute. `signature`: its signature is not that key's. `audience`: its `aud` is not the audience the settings require of that issuer. `expired`, `early` and `issued`: it has expired, is not valid yet, or was issued ahead of the server's clock, past a leeway of 30 seconds. `org`: a platform's `org` is not the organisation the settings require of that issuer. `run`: an agent's token asserts no `run`, or a person's or an operator's asserts one. `principal`: the call states another principal in `munus-principal` than its token's.";
/// What to do about `token_refused`.
pub(super) const TOKEN_REFUSED_FIX: &str = "Get a new token from an issuer the server trusts, for the audience and organisation its settings name, naming an agent's run. Send it as `authorization: Bearer <token>`, stating no other principal. Where `check` is `key`, wait a minute first.";
/// What `keys_unavailable` says.
pub(super) const KEYS_UNAVAILABLE_MESSAGE: &str = "The keys of the token's issuer could not be read, so the server could not check the call's token.";
/// The usual causes of `keys_unavailable`.
pub(super) const KEYS_UNAVAILABLE: &str = "The address that the server's settings pin for the issuer's keys did not answer within five seconds, answered another status than 200 or a redirect, or gave no key set of at most 64 KiB; and the server has read no keys there since it started, or the last it read are an hour old. It reads them again at most once a minute.";
/// What to do about `keys_unavailable`.
pub(super) const KEYS_UNAVAILABLE_FIX: &str = "Make the same call again after a minute, unchanged; if it is refused again, tell the person who runs the server that it cannot read the keys of the issuer that `issuer` names.";
