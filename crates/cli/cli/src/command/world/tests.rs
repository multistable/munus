// SPDX-License-Identifier: Apache-2.0
//! The tests of what a failure of the client says once sorted: whether no server answers, or the
//! call is unsure.

use std::net::SocketAddr;

use client::{Class, Retry, Server, Transport};
use wire::{Act, ActName, MadeAs, Text};

use super::{Landed, Unanswered};

/// A failure with no connection is unreached only where no attempt of its call may have landed.
///
/// Scenario: the failure of an act, which hands its retry back, and that of a call that is no
/// act, each ending with no connection: its address refused it, its host is out of reach, none
/// was made in time, or none was made for another cause; first where no attempt before the last
/// may have landed, then where one may have, as after a lost answer, or for a retry sent again.
///
/// Expected behavior:
/// - where none may have, each is unreached, which a leaf answers `not_running`;
/// - where one may have, each is unsure, whatever the last attempt met: an act's leaf answers
///   `unsure`, with `munus again <id>`, and a call's `unavailable`.
#[test]
fn a_failure_with_no_connection_is_unreached_only_where_no_attempt_may_have_landed() {
    let ends = [
        Transport::Refused,
        Transport::Nowhere,
        Transport::Unconnected,
        Transport::Unreached,
    ];

    let server = Server::from(SocketAddr::from(([127, 0, 0, 1], 7117)));
    let dev = Text::new("dev").unwrap();
    let act = Act::new(Text::new("a1").unwrap(), ActName::Attend, MadeAs::Owner);
    let retry = Retry::of(&server, None, &dev, &act).unwrap();

    for transport in ends {
        let class = Class::Transport(transport);
        let sorted = [Landed::No, Landed::Maybe].map(|landed| {
            (
                Unanswered::of_act(&class, Some(&retry), landed),
                Unanswered::of_called(&class, landed),
            )
        });

        assert_eq!(
            sorted,
            [
                (Unanswered::Unreached, Unanswered::Unreached),
                (Unanswered::Unsure, Unanswered::Unsure)
            ],
            "{transport:?}"
        );
    }
}
