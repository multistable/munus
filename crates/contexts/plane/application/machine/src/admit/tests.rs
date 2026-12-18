// SPDX-License-Identifier: Apache-2.0
//! What the identity seam asserts for an act is what the kernel is answered of who makes it.

use kernel::acts::{Canceling, Made, Stated};
use kernel::admit::Admit;
use kernel::shape::ask::kind;
use kernel::shape::ledger::{Digest, Id, Name, Space, Time};
use kernel::shape::parties::{Attributes, Credential, Principal};
use store::MemoryAnchor;
use store_embedded::Memory;

use crate::converse::Conversed;
use crate::machine::{Machine, Setting};
use crate::tests::{Still, ready};

/// The kernel's question of who makes an act is answered with the attributes the seam asserted
/// for it, and with none where it asserted none.
///
/// Scenario: a space `work` made in memory, owned by `owner`; a cancel of the task `task-1`, made
/// with the credential `pf:agent:acme/desk/researcher`, conversed with the kernel's `Admit` as that
/// principal with `run` asserted as `run-42`, then with nothing asserted.
///
/// Expected behavior:
/// - each conversation gives its output;
/// - the first's answers hold, for the act's credential, the principal with `run` `run-42`;
/// - the second's hold the principal with no attribute.
#[test]
fn the_kernel_is_answered_the_attributes_the_seam_asserts_for_an_act() {
    let name = |text: &str| Name(text.to_owned());
    let space = Space(name("work"));
    let place = Memory::new("asserted", Still).unwrap();
    let setting = Setting::new(space.clone(), Principal(name("owner")));
    let machine = Machine::new(place.open().unwrap(), MemoryAnchor::default(), setting);
    ready(machine.make()).unwrap();
    let credential = Credential("pf:agent:acme/desk/researcher".to_owned());
    let made = Made {
        credential: credential.clone(),
        space,
        seat: None,
        capacity: None,
        under: None,
        id: Id("act-1".to_owned()),
        digest: Digest("act-1's".to_owned()),
        stated: Stated::Cancel(Canceling::Task(Id("task-1".to_owned()))),
    };
    let acting = Principal(name(&credential.0));
    let run = Attributes::from([(name("run"), "run-42".to_owned())]);

    let answered = |asserted: &Attributes| {
        let conversed = ready(machine.converse::<Admit>(&made, &acting, asserted, Time(0)));
        let Ok(Conversed::Gave { known, .. }) = conversed else {
            panic!("the conversation came to {conversed:?}");
        };
        known.get::<kind::Principal>(&credential).cloned()
    };

    assert_eq!(answered(&run), Some((acting.clone(), run.clone())));
    assert_eq!(
        answered(&Attributes::new()),
        Some((acting.clone(), Attributes::new()))
    );
}
