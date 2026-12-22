// SPDX-License-Identifier: Apache-2.0
//! What a failure of the client says of the server: whether the client did not call it, as it
//! cannot trust it with the token, and whether no attempt of the call reached it.

use client::{Class, Distrust, Transport, Withheld};

use super::Landed;

/// Returns the cause, as the wire's `server_untrusted` names it, of a call the client did not make
/// as it cannot trust the server with the token; none for any other.
pub(super) const fn untrusted(class: &Class) -> Option<&'static str> {
    match class {
        Class::Transport(Transport::Untrusted { cause }) => match cause {
            Distrust::Certificate => Some("certificate"),
            Distrust::Handshake => Some("handshake"),
            // A cause a later client adds names none the wire knows.
            _ => None,
        },
        Class::Withheld(withheld) => match withheld {
            Withheld::InClear => Some("in_clear"),
            Withheld::TooLarge
            | Withheld::Unreadable { .. }
            | Withheld::AnotherServer
            | Withheld::AnotherPrincipal
            | Withheld::TooLong => None,
            // A reason a later client adds names no cause the wire knows.
            #[expect(
                clippy::match_same_arms,
                reason = "the wildcard stands alone, so that clippy names this match when the client adds a member"
            )]
            _ => None,
        },
        Class::Refused(_)
        | Class::Unauthenticated
        | Class::Transport(_)
        | Class::NotTheShape { .. } => None,
        // A class a later client adds names no cause the wire knows.
        #[expect(
            clippy::match_same_arms,
            reason = "the wildcard stands alone, so that clippy names this match when the client adds a member"
        )]
        _ => None,
    }
}

/// Says whether no attempt of a call reached the server, its last failing for `transport`, and
/// `landed` saying whether one may have landed: the last made no connection, as its address
/// refused it, none was made within the time to connect, its host cannot be reached, or none was
/// made for another cause; and none before it may have landed. Not where the call was never
/// sent, or no whole answer came, or a server over `https` was reached and not trusted; nor where
/// an earlier attempt's answer was lost, whatever the last met.
pub(super) const fn unreached(transport: Transport, landed: Landed) -> bool {
    match transport {
        Transport::Unreached | Transport::Refused | Transport::Nowhere | Transport::Unconnected => {
            matches!(landed, Landed::No)
        }
        Transport::Unsent | Transport::Dropped | Transport::Late | Transport::Untrusted { .. } => {
            false
        }
        // A transport a later client adds is never taken for one that reached nothing.
        #[expect(
            clippy::match_same_arms,
            reason = "the wildcard stands alone, so that clippy names this match when the client adds a member"
        )]
        _ => false,
    }
}
