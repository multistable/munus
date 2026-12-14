// SPDX-License-Identifier: Apache-2.0
//! Whether a role the space holds stands as a charter says: who may take it compared as a set.

use kernel::seats::declare::{self, Declaration};
use kernel::shape::ledger::Name;
use kernel::shape::parties::Principal;
use kernel::shape::seats::{Eligible, Role};
use wire::Text;

use super::{Admits, Said, stands};

/// The role `agent`, its seats its keys, matched exactly, no lease, which `eligible` may take.
fn held(eligible: Eligible) -> Role {
    let declaration = Declaration {
        keys: Some(true),
        eligible: Some(eligible),
        ..Declaration::default()
    };
    let mut role = declare::role(
        Name("agent".to_owned()),
        &declaration,
        Principal(Name("owner".to_owned())),
    )
    .unwrap();
    role.lease = None;
    role
}

/// `agent` as a charter says it, which `principals` may take.
fn said(principals: &[&str]) -> Said {
    Said {
        role: Text::new("agent").unwrap(),
        keys: true,
        matching: Text::new("exact").unwrap(),
        eligible: Admits::Principals(
            (principals.iter())
                .map(|principal| Text::new(principal).unwrap())
                .collect(),
        ),
    }
}

/// The principals.
fn principals(names: &[&str]) -> Eligible {
    Eligible::Principals(
        (names.iter())
            .map(|name| Principal(Name((*name).to_owned())))
            .collect(),
    )
}

/// Who may take a role is compared as a set: the same principals in another order stand, and
/// fewer, more or any do not.
///
/// Scenario: `agent` held for `app:b` then `app:a`; and a charter that says `app:a` then `app:b`,
/// `app:a` alone, and `app:a`, `app:b` and `app:c`; then `agent` held for any principal against
/// the first (§3.2, `eligible`).
///
/// Expected behavior:
/// - the role stands as the first says, and not as the second or the third;
/// - a role any principal may take does not stand as a list says.
#[test]
fn who_may_take_a_role_is_compared_as_a_set() {
    let listed = held(principals(&["app:b", "app:a"]));

    let same = stands(&listed, &said(&["app:a", "app:b"]));
    let fewer = stands(&listed, &said(&["app:a"]));
    let more = stands(&listed, &said(&["app:a", "app:b", "app:c"]));
    let any = stands(&held(Eligible::Any), &said(&["app:a", "app:b"]));

    assert_eq!([same, fewer, more, any], [true, false, false, false]);
}
