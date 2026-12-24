// SPDX-License-Identifier: Apache-2.0
//! A data directory's files, held in memory: the disk the restore's tests run on, through the one
//! port a start and a restore reach the directory by ([`Disk`]), so that what they hold is the
//! order of the steps, not what a file system does. A step may fail as the system would answer it.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use store::{Advance, Anchor, Anchored, Capability, Checkpoint, MemoryAnchor, Store};
use store_embedded::Memory;

use super::super::super::clock::Hands;
use super::super::super::kept::{Disk, Locked, Place, Unopened};

/// How a volume fails, where it does: each as the system or the crate it calls would answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fails {
    /// Another holds the lock of the token's file.
    Locked,
    /// The ledger is at a version before the one this program reads.
    Behind,
    /// The ledger cannot be read.
    Unreadable,
    /// No ledger can be made in the directory: another cause than room, as a directory this user
    /// cannot write in answers.
    Unwritten,
    /// No ledger can be made: the volume has no room for it.
    Full,
    /// A draft cannot be moved into place, as a directory this user cannot write in answers: a
    /// write after the port's restore has landed in the draft.
    Unmoved,
    /// No anchor can be made, as a full volume answers: a write after the port's restore has
    /// landed in the ledger.
    Unanchored,
    /// No raise of a generation lands in the anchor, as a store that does not answer: the last
    /// raise, after the port's restore has landed in the ledger.
    Unraised,
}

/// What a file of a volume holds.
enum Held {
    /// A ledger: one place in memory, which every start that opens it shares.
    Ledger(Arc<Memory<Hands>>),
    /// An anchor.
    Anchor(Shared),
}

/// A data directory's files, held in memory under their paths, and how it fails.
pub(super) struct Volume {
    /// What each path holds.
    files: Mutex<BTreeMap<PathBuf, Held>>,
    /// The word its ledgers' places are named for, which no other volume of the process has.
    word: String,
    /// How many ledgers it has made, which names the next.
    made: Mutex<u64>,
    /// How it fails, where it does, until it is told otherwise; its anchors fail so too.
    fails: Arc<Mutex<Option<Fails>>>,
}

impl Volume {
    /// Returns a volume that holds nothing, its places named for `word`, failing as `fails` says.
    pub(super) fn new(word: &str, fails: Option<Fails>) -> Self {
        Self {
            files: Mutex::new(BTreeMap::new()),
            word: word.to_owned(),
            made: Mutex::new(0),
            fails: Arc::new(Mutex::new(fails)),
        }
    }

    /// Has it fail as `fails` says from now on: none, where it no longer fails.
    pub(super) fn failing(&self, fails: Option<Fails>) {
        *self.fails.lock().unwrap() = fails;
    }

    /// Returns how it fails now, where it does.
    fn fails(&self) -> Option<Fails> {
        *self.fails.lock().unwrap()
    }

    /// Removes what `path` holds, if anything.
    pub(super) fn removed(&self, path: &Path) {
        self.files.lock().unwrap().remove(path);
    }

    /// Returns the ledger at `path`.
    fn ledger(&self, path: &Path) -> Result<Place, Unopened> {
        match self.files.lock().unwrap().get(path) {
            Some(Held::Ledger(memory)) => Ok(Place::Memory(Arc::clone(memory))),
            Some(Held::Anchor(_)) | None => Err(Unopened::Other),
        }
    }
}

impl Disk for Volume {
    type Anchor = Shared;

    fn lock(&self, _: &Path) -> io::Result<Locked> {
        Ok(Locked(None))
    }

    fn try_lock(&self, _: &Path) -> io::Result<Option<Locked>> {
        Ok((self.fails() != Some(Fails::Locked)).then_some(Locked(None)))
    }

    fn holds(&self, path: &Path) -> io::Result<bool> {
        Ok(self.files.lock().unwrap().contains_key(path))
    }

    fn anchor_at(&self, path: &Path) -> Result<Shared, Unopened> {
        match self.files.lock().unwrap().get(path) {
            Some(Held::Anchor(anchor)) => Ok(anchor.clone()),
            Some(Held::Ledger(_)) | None => Err(Unopened::Other),
        }
    }

    fn anchor_made(&self, path: &Path) -> Result<Shared, Unopened> {
        if self.fails() == Some(Fails::Unanchored) {
            return Err(Unopened::Full);
        }
        if self.files.lock().unwrap().contains_key(path) {
            // As the anchor's file is made: never over one that stands.
            return Err(Unopened::Other);
        }
        let anchor = Shared {
            anchor: Arc::default(),
            fails: Arc::clone(&self.fails),
        };
        let held = Held::Anchor(anchor.clone());
        self.files.lock().unwrap().insert(path.to_owned(), held);
        Ok(anchor)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.removed(path);
        Ok(())
    }

    fn ledger_made(&self, path: &Path, hands: &Hands) -> Result<(), Unopened> {
        match self.fails() {
            Some(Fails::Full) => return Err(Unopened::Full),
            Some(Fails::Unwritten) => return Err(Unopened::Other),
            _ => {}
        }
        let mut made = self.made.lock().unwrap();
        *made += 1;
        let name = format!("{} {} {made}", self.word, path.display());
        let memory = Memory::new(&name, hands.clone()).map_err(|_| Unopened::Other)?;
        let held = Held::Ledger(Arc::new(memory));
        self.files.lock().unwrap().insert(path.to_owned(), held);
        Ok(())
    }

    fn moved(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.fails() == Some(Fails::Unmoved) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut files = self.files.lock().unwrap();
        let held = files.remove(from).ok_or(io::ErrorKind::NotFound)?;
        files.insert(to.to_owned(), held);
        Ok(())
    }

    fn flushed(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn ledger_at(&self, path: &Path, _: Hands) -> Result<Place, Unopened> {
        self.ledger(path)
    }

    fn ledger_standing(&self, path: &Path, _: Hands) -> Result<Place, Unopened> {
        match self.fails() {
            Some(Fails::Behind) => Err(Unopened::Version),
            Some(Fails::Unreadable) => Err(Unopened::Other),
            Some(
                Fails::Locked
                | Fails::Unwritten
                | Fails::Full
                | Fails::Unmoved
                | Fails::Unanchored
                | Fails::Unraised,
            )
            | None => self.ledger(path),
        }
    }
}

/// An anchor in memory that every start that opens its file shares, failing as its volume does.
#[derive(Clone, Debug)]
pub(super) struct Shared {
    /// The anchor.
    anchor: Arc<MemoryAnchor>,
    /// How its volume fails, where it does.
    fails: Arc<Mutex<Option<Fails>>>,
}

impl Anchor for Shared {
    fn read(&self) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        self.anchor.read()
    }

    async fn advance(&self, to: Advance) -> Result<Anchored, store::Error> {
        let unraised = *self.fails.lock().unwrap() == Some(Fails::Unraised);
        if unraised && !to.generations.is_empty() {
            return Err(store::Error::Unavailable);
        }
        self.anchor.advance(to).await
    }

    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        self.anchor.record(checkpoint)
    }
}

impl Store for Shared {
    fn lacks(&self) -> &[Capability] {
        self.anchor.lacks()
    }
}
