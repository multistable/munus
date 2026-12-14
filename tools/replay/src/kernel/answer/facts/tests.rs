// SPDX-License-Identifier: Apache-2.0
//! The driver's answers to a set by its id, and to the gated acts that wait on a set's close.

use kernel::saying::send::{Addressed, Closing};
use kernel::saying::set::Opening;
use kernel::shape::act::{Gated, Opens, Send, Waiting, Waits};
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Digest, Fact, Id, Name, Space, Time};
use kernel::shape::parties::{Author, Plane, Principal};
use kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use kernel::shape::seats::Seat;
use kernel::shape::task::Stamp;
use serde_json::Map;

use crate::driver::Built;
use crate::kernel::answer::{Handed, answer};
use crate::kernel::new;

/// Returns the seat the kit writes as `text`, in its space.
fn seat(text: &str) -> Seat {
    crate::kernel::spell::seat(&serde_json::json!(text), &Space(Name("kit".to_owned()))).unwrap()
}

/// Returns a gated send, `id`, that waits for `waits`.
fn waiting(id: &str, waits: Waits) -> Fact {
    Fact::Gated(Gated::Waiting(Waiting {
        id: Id(id.to_owned()),
        act: Id(format!("{id}-act")),
        author: Author::Plane(Plane),
        digest: Digest(String::new()),
        waits,
        expires: Time(100),
        admitted: Time(0),
        opens: Opens::Send(Send {
            to: seat("agent/bo"),
            content: Digest("x".to_owned()),
            deadline: Time(100),
            parent: None,
            stamp: Stamp::default(),
            turn: None,
            budgets: Vec::new(),
            wake: false,
        }),
    }))
}

/// A set is answered as the state holds it, none where it holds none, and what waits on a set's
/// close is each gated act still waiting on that set alone.
///
/// Scenario: a space that holds `set-1`, open, and three gated acts: `gated-1` and `gated-3`, which
/// wait on the close of `set-1`, and `gated-2`, which waits on an approval; the driver answers
/// `set-1` and `set-2`, and what waits on each (§4.7, §5).
///
/// Expected behavior:
/// - `set-1` is answered as the state holds it, and `set-2` as none;
/// - what waits on `set-1` is `gated-1` and `gated-3`, in the order of their ids, and on `set-2`
///   nothing.
#[test]
fn a_set_and_what_waits_on_its_close_are_answered_from_the_state() {
    let Ok(Built::Answered(mut space)) = new(&Map::new()) else {
        panic!("no space");
    };
    let opening = Opening {
        id: Id("set-1".to_owned()),
        root: Id("message-1".to_owned()),
        sender: seat("agent/cy"),
        principal: Principal(Name("cy".to_owned())),
        copies: vec![Id("task-1".to_owned()), Id("task-2".to_owned())],
        to: Addressed::Seat(seat("agent/bo")),
    };
    let closing = Closing {
        line: ClosingRule::One,
        rest: Rest::Cancel,
        default: SetDefault::Stop,
    };
    let set = kernel::saying::set::opened(opening, closing, Time(100));
    let facts = &mut space.state.facts;
    facts.insert(Id("set-1".to_owned()), Fact::Set(set.clone()));
    facts.insert(
        Id("gated-1".to_owned()),
        waiting("gated-1", Waits::Set(Id("set-1".to_owned()))),
    );
    facts.insert(
        Id("gated-2".to_owned()),
        waiting("gated-2", Waits::Approval(Vec::new())),
    );
    facts.insert(
        Id("gated-3".to_owned()),
        waiting("gated-3", Waits::Set(Id("set-1".to_owned()))),
    );
    let mut known = Answers::default();
    let mut handed = Handed::new();

    for id in ["set-1", "set-2"] {
        let id = Id(id.to_owned());
        answer(&space, &mut handed, &Question::Set(id.clone()), &mut known).unwrap();
        answer(&space, &mut handed, &Question::Waiting(id), &mut known).unwrap();
    }

    assert_eq!(
        known.get::<kind::Set>(&Id("set-1".to_owned())),
        Some(&Some(set))
    );
    assert_eq!(known.get::<kind::Set>(&Id("set-2".to_owned())), Some(&None));
    assert_eq!(
        known.get::<kind::Waiting>(&Id("set-1".to_owned())),
        Some(&vec![Id("gated-1".to_owned()), Id("gated-3".to_owned())])
    );
    assert_eq!(
        known.get::<kind::Waiting>(&Id("set-2".to_owned())),
        Some(&Vec::new())
    );
}
