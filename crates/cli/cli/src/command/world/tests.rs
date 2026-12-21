// SPDX-License-Identifier: Apache-2.0
//! The tests of what a failure of the client says once sorted: whether no server answers, the
//! server is not trusted with the token, or the call is unsure.

use client::{Class, Distrust, Retry, Server, Transport, Withheld};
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

    let server: Server = "http://127.0.0.1:7117".parse().unwrap();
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

/// A server the client does not trust with the token, or one written `http` at a public address,
/// is untrusted, with its cause, unless an earlier attempt of the act may have landed.
///
/// Scenario: the failure of an act and that of a call that is no act, each ending as a server
/// whose certificate is not trusted, one whose handshake failed, and one in clear at a public
/// address; first where no attempt before the last may have landed, the act sure and handing back
/// no retry; then where one may have, the act handing its retry back.
///
/// Expected behavior:
/// - where none may have, each is untrusted, its cause `certificate`, `handshake` and `in_clear`;
/// - where one may have, the act is unsure, and the call untrusted as before: a call that is no
///   act is made again whole.
#[test]
fn a_server_not_trusted_with_the_token_is_untrusted_with_its_cause() {
    let ends = [
        (
            Class::Transport(Transport::Untrusted {
                cause: Distrust::Certificate,
            }),
            "certificate",
        ),
        (
            Class::Transport(Transport::Untrusted {
                cause: Distrust::Handshake,
            }),
            "handshake",
        ),
        (Class::Withheld(Withheld::InClear), "in_clear"),
    ];

    let server: Server = "http://127.0.0.1:7117".parse().unwrap();
    let dev = Text::new("dev").unwrap();
    let act = Act::new(Text::new("a1").unwrap(), ActName::Attend, MadeAs::Owner);
    let retry = Retry::of(&server, None, &dev, &act).unwrap();

    for (class, cause) in ends {
        let sorted = [
            Unanswered::of_act(&class, None, Landed::No),
            Unanswered::of_called(&class, Landed::No),
            Unanswered::of_act(&class, Some(&retry), Landed::Maybe),
            Unanswered::of_called(&class, Landed::Maybe),
        ];

        let untrusted = Unanswered::Untrusted { cause };
        assert_eq!(
            sorted,
            [
                untrusted.clone(),
                untrusted.clone(),
                Unanswered::Unsure,
                untrusted
            ],
            "{class:?}"
        );
    }
}
