// SPDX-License-Identifier: Apache-2.0
//! The keys of the details of a refusal about a command's session: `server_not_plain`'s.

/// The keys that `server_not_plain` declares: the key the session is kept at, and the server it
/// names, given only where it reads as a URL's scheme, host and port and nothing else.
pub(super) const SERVER_NOT_PLAIN: &[(&str, &str)] = &[
    (
        "key",
        "The key the session is kept at: `MUNUS_KEY`, or the worktree's name where it is unset.",
    ),
    (
        "server",
        "The server the session names, or one an act it keeps was sent to, whose host is not plain; given only where it reads as a scheme, a host and a port and nothing else, and left out otherwise.",
    ),
];
