// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::hand`, and of a door and a card of its
//! `shape::seats`: what the plane keeps of a door between its calls, and the door's and the card's
//! signals.

use kernel::shape::{hand, seats};

fields!(hand::Hands {
    outstanding,
    unreached,
    changes
});
fields!(hand::Outstanding {
    id,
    at,
    task,
    key,
    door,
    attempt,
    carries,
    counts_until
});
fields!(hand::Ended {
    id,
    task,
    key,
    door,
    attempt,
    carries,
    ended,
    reply
});
cases!(hand::Carries { Bell, Push });
cases!(hand::Reply {
    Taken,
    Refused,
    Gone
});
fields!(seats::Door {
    registration,
    address,
    carries,
    wait,
    at_once
});
fields!(seats::Card {
    repeat_safe,
    shared_state,
    wait,
    waking
});
cases!(seats::Waking {
    Not,
    WhenAsked,
    OnArrival
});
