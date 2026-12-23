// SPDX-License-Identifier: Apache-2.0
//! A backup and a restore through the machine (§9, clause 4). A backup is the store's own, through
//! its port, kept in memory beside the kernel's state the driver folded then; the last one only,
//! and nothing is recorded. A restore puts it back through the port at the store's next era, then
//! does what a start does, `Machine::restored`, on the vector's own machine: its observation is
//! what the restore's reaction recorded, read by the replayer's own `observe` over the state the
//! backup kept, and folded into it by the kernel's own `reacted`.

use kernel::ledger::{self, State};
use machine::Found;
use replay::driver::{Built, Fault, Observation};
use replay::kernel::observe;
use serde_json::{Map, Value};
use store::{Era, Error, Operator, Sink, Supply};

use super::{Space, answered, fault, stopped};

/// A backup as the driver keeps it: the store's bytes, and the kernel's state the driver folded
/// when it was taken.
pub struct Kept {
    /// The bytes the store's backup wrote.
    bytes: Vec<u8>,
    /// The state the driver had folded.
    state: State,
}

/// The bytes of a backup, which a restore reads once.
#[derive(Default)]
struct Bytes {
    /// The bytes.
    bytes: Vec<u8>,
    /// Whether a restore read them.
    read: bool,
}

impl Sink for Bytes {
    fn write(&mut self, chunk: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        self.bytes.extend_from_slice(chunk);
        std::future::ready(Ok(()))
    }
}

impl Supply for Bytes {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        let chunk = (!self.read).then(|| self.bytes.clone());
        self.read = true;
        std::future::ready(Ok(chunk))
    }
}

/// Not built, for a step of `word` that states a field beyond `do`.
fn beyond(word: &str, input: &Map<String, Value>) -> Option<Built<(Space, Observation)>> {
    (input.keys())
        .find(|key| key.as_str() != "do")
        .map(|field| Built::NotBuilt(format!("{word}: the field `{field}`")))
}

/// Takes a backup, `{"do": "backup"}`: the store's own through its port, kept with the state the
/// driver folded; nothing is recorded.
///
/// # Errors
///
/// A [`Fault`] where the store cannot be opened or refuses the backup.
pub fn backup(
    mut space: Space,
    input: &Map<String, Value>,
) -> Result<Built<(Space, Observation)>, Fault> {
    if let Some(stop) = beyond("backup", input) {
        return Ok(stop);
    }
    let mut bytes = Bytes::default();
    answered(space.place.open().map_err(fault)?.backup(&mut bytes)).map_err(fault)?;
    space.kept = Some(Kept {
        bytes: bytes.bytes,
        state: space.folded.state.clone(),
    });
    Ok(Built::Answered((space, observe::nothing())))
}

/// Takes a restore, `{"do": "restore"}`: the last backup put back through the store's port at its
/// next era, then recorded by `Machine::restored`, as a start records it. A restore with no backup
/// before it is not built.
///
/// # Errors
///
/// A [`Fault`] where the store refuses the restore, the start finds anything but a restore owed,
/// or the start fails otherwise than at what the machine has not built.
pub fn restore(
    mut space: Space,
    input: &Map<String, Value>,
) -> Result<Built<(Space, Observation)>, Fault> {
    if let Some(stop) = beyond("restore", input) {
        return Ok(stop);
    }
    let Some(kept) = space.kept.as_ref() else {
        return Ok(Built::NotBuilt(
            "restore: a restore with no backup before it".to_owned(),
        ));
    };
    let mut bytes = Bytes {
        bytes: kept.bytes.clone(),
        read: false,
    };
    let state = kept.state.clone();
    space.era = space.era.saturating_add(1);
    let store = space.place.open().map_err(fault)?;
    answered(store.restore(&mut bytes, Era(space.era))).map_err(fault)?;
    match answered(space.machine.restored()) {
        Ok(Found::Reacted { recorded, .. }) => {
            let observed = observe::reacted(&recorded, &state)?;
            space.folded.state = ledger::reacted(state, &recorded);
            Ok(Built::Answered((space, observed)))
        }
        Ok(found) => Err(Fault(format!("restore: the start found {found:?}"))),
        Err(failed) => stopped("restore", failed),
    }
}
