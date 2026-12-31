// SPDX-License-Identifier: Apache-2.0
//! The store's reads the answers rest on, each pinning its head: a fact by its id, the facts an
//! index finds, the entries recorded under an id; and the answers that are such a read and a
//! filter by the kernel's own predicates: an entry by its author, a role by its name, the tasks a
//! message opened, and the entry of the act that made a message.
//!
//! A read by id is kept in the conversation (`Asking::rows`, `Asking::recorded`), at its one head,
//! and never made twice in it; those a round's questions make are gathered first, into one read
//! of the facts and one of the entries ([`Machine::gather`]).

use std::collections::BTreeSet;

use kernel::acts;
use kernel::saying::task;
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Bookmark, Entry, Fact, Id, Name};
use kernel::shape::parties::{Author, Principal};
use kernel::shape::saying::Message;
use kernel::shape::seats::Seat;
use store::{Anchor, Beside, By, Era, Ledger, Row};

use super::{as_message, as_role};
use crate::converse::{Asking, Halt};
use crate::machine::Machine;
use crate::spell;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// The rows a read of the space by `by` finds, its head pinned.
    pub(crate) async fn rows(&self, asking: &mut Asking<'_>, by: By) -> Result<Vec<Row>, Halt> {
        let read = self.store.read(&self.setting.space, by).await?;
        asking.pin(read.era, read.head)?;
        Ok(read.rows)
    }

    /// The facts a read of the space by `by` finds, each read back from its bytes: what the plane
    /// keeps of a door between its calls, which the facts' table holds beside them, is no fact,
    /// and is left out (`spell::door`).
    pub(crate) async fn facts(&self, asking: &mut Asking<'_>, by: By) -> Result<Vec<Fact>, Halt> {
        let rows = self.rows(asking, by).await?;
        let mut facts = Vec::with_capacity(rows.len());
        for row in &rows {
            match read_row(&row.written)? {
                spell::door::Row::Fact(fact) => facts.push(*fact),
                spell::door::Row::Hands(..) | spell::door::Row::Ended(_) => {}
            }
        }
        Ok(facts)
    }

    /// Answers the facts due by `at` (§8.2) and, from the same read, the doors whose hands ran out
    /// by then, whose rows it finds beside them (`spell::door`): a pass reads its due list once,
    /// whichever of the two it asks first. A pass over one row alone is answered that row
    /// (`Asking::meets`).
    pub(super) async fn due(
        &self,
        asking: &mut Asking<'_>,
        at: kernel::shape::ledger::Time,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        if known.get::<kind::Due>(&at).is_some() {
            return Ok(());
        }
        let rows = self.rows(asking, By::Due(at)).await?;
        let mut facts = Vec::with_capacity(rows.len());
        let mut doors = Vec::new();
        for row in &rows {
            if !asking.meets(&row.id) {
                continue;
            }
            match read_row(&row.written)? {
                spell::door::Row::Fact(fact) => facts.push(*fact),
                spell::door::Row::Hands(registration, hands) => {
                    let hands = (self.reopened(asking, &registration, hands, known)).await?;
                    doors.push((registration, hands));
                }
                spell::door::Row::Ended(_) => {}
            }
        }
        known.put::<kind::Due>(at, facts);
        known.put::<kind::RunOut>(at, doors);
        Ok(())
    }

    /// Answers the entries recorded under `id` (§9, clause 3).
    pub(super) async fn entries_under(
        &self,
        asking: &mut Asking<'_>,
        id: &Id,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let entries = self.entries(asking, id).await?;
        known.put::<kind::Entries>(id.clone(), entries);
        Ok(())
    }

    /// The fact under `id`, where one is: a row of what the plane keeps of a door is none.
    pub(crate) async fn fact(
        &self,
        asking: &mut Asking<'_>,
        id: &Id,
    ) -> Result<Option<Fact>, Halt> {
        let kept = self.kept_rows(asking, std::slice::from_ref(id)).await?;
        match kept.into_iter().flatten().next() {
            Some(bytes) => match read_row(&bytes)? {
                spell::door::Row::Fact(fact) => Ok(Some(*fact)),
                spell::door::Row::Hands(..) | spell::door::Row::Ended(_) => Ok(None),
            },
            None => Ok(None),
        }
    }

    /// The bytes kept in the facts' table under each of `ids`, in that order, none where nothing
    /// is: what the conversation has not read yet in one read, the rest as it read it.
    pub(crate) async fn kept_rows(
        &self,
        asking: &mut Asking<'_>,
        ids: &[Id],
    ) -> Result<Vec<Option<Vec<u8>>>, Halt> {
        let unread: BTreeSet<&Id> = (ids.iter())
            .filter(|id| !asking.rows.contains_key(*id))
            .collect();
        if !unread.is_empty() {
            let unread: Vec<Id> = unread.into_iter().cloned().collect();
            let rows = self.rows(asking, By::Facts(unread.clone())).await?;
            asking.rows.extend(unread.into_iter().map(|id| (id, None)));
            asking
                .rows
                .extend(rows.into_iter().map(|row| (row.id, Some(row.written))));
        }
        Ok((ids.iter())
            .map(|id| asking.rows.get(id).cloned().flatten())
            .collect())
    }

    /// Reads the entries recorded under each of `ids` that the conversation has not read yet, in
    /// one read, and keeps them by their ids.
    pub(crate) async fn recorded_under(
        &self,
        asking: &mut Asking<'_>,
        ids: &[Id],
    ) -> Result<(), Halt> {
        let unread: BTreeSet<&Id> = (ids.iter())
            .filter(|id| !asking.recorded.contains_key(*id))
            .collect();
        if unread.is_empty() {
            return Ok(());
        }
        let unread: Vec<Id> = unread.into_iter().cloned().collect();
        let rows = self.rows(asking, By::Entries(unread.clone())).await?;
        asking
            .recorded
            .extend(unread.into_iter().map(|id| (id, Vec::new())));
        for row in rows {
            asking.recorded.entry(row.id).or_default().push(row.written);
        }
        Ok(())
    }

    /// Reads together what the questions `asked` read by id and the conversation has not read yet:
    /// the facts' rows in one read, and the entries in another, so that one round of questions
    /// costs the store one read of each kind, however many ids it names.
    pub(crate) async fn gather(
        &self,
        asking: &mut Asking<'_>,
        asked: &[&Question],
    ) -> Result<(), Halt> {
        let (mut facts, mut entries) = (Vec::new(), Vec::new());
        for question in asked {
            match read_by(question) {
                Some(ById::Fact(id)) => facts.push(id),
                Some(ById::Entries(id)) => entries.push(id),
                Some(ById::Record(id, plane)) => entries.extend([id, plane]),
                None => {}
            }
        }
        self.kept_rows(asking, &facts).await?;
        self.recorded_under(asking, &entries).await
    }

    /// The era and the head the conversation reads at: the ones pinned, or, where no read has
    /// pinned them yet, those a read of no fact finds, pinned.
    pub(crate) async fn pinned(&self, asking: &mut Asking<'_>) -> Result<(Era, Bookmark), Halt> {
        if let Some(pinned) = asking.pinned {
            return Ok(pinned);
        }
        self.rows(asking, By::Facts(Vec::new())).await?;
        asking
            .pinned
            .ok_or_else(|| Halt::fault("a read pinned no head".to_owned()))
    }

    /// Answers the entry recorded under a key (§9, clause 3): its author's under the key's id, the
    /// principal as the seat it named or as none for the scope's owner, or the plane's that is all
    /// its act recorded, under the id derived from the key, as the kernel says
    /// (`acts::is_recorded_under`).
    pub(super) async fn entry(
        &self,
        asking: &mut Asking<'_>,
        key: &(Principal, Option<Seat>, Id),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let mut entries = self.entries(asking, &key.2).await?;
        entries.extend(self.entries(asking, &acts::recorded_for(key)).await?);
        let found = (entries.into_iter()).find(|entry| acts::is_recorded_under(entry, key));
        known.put::<kind::Entry>(key.clone(), found);
        Ok(())
    }

    /// Answers a role by its name: the fact kept under the role's key (§3.2).
    pub(super) async fn role(
        &self,
        asking: &mut Asking<'_>,
        name: &Name,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let found = self
            .fact(asking, &spell::role(name))
            .await?
            .and_then(as_role);
        known.put::<kind::Role>(name.clone(), found);
        Ok(())
    }

    /// Answers the name of every role the space holds, each once, and from the same read the
    /// principal that declared each: the facts whose keys start as a role's do, read as roles
    /// (§3.2, §8.1). While its host's settings declare a role, the space's owner is among the
    /// principals that declared one, whoever declared that role first (§13): a register then
    /// declares none.
    pub(super) async fn roles(
        &self,
        asking: &mut Asking<'_>,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (names, mut declarers): (Vec<Name>, Vec<Principal>) = (self
            .facts(asking, By::Begins(spell::ROLES.to_owned()))
            .await?)
            .into_iter()
            .filter_map(as_role)
            .map(|role| (role.name, role.declarer))
            .unzip();
        if !self.charter.is_empty() {
            declarers.push(self.setting.owner.clone());
        }
        known.put::<kind::Roles>((), names);
        known.put::<kind::Declarers>((), declarers);
        Ok(())
    }

    /// Answers the tasks a message opened, in the order the entry that made it names them: the
    /// entry of the message's act, by its author, and each fact among its effects that is a task
    /// of the message (§4.7).
    pub(crate) async fn copies(
        &self,
        asking: &mut Asking<'_>,
        id: &Id,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let made = match self.fact(asking, id).await?.and_then(as_message) {
            Some(message) => {
                let source = &message.envelope.source;
                let entries = self.entries(asking, &source.act).await?;
                entries.into_iter().find(|entry| {
                    entry.author == source.author
                        && entry.effects.iter().any(|effect| effect.fact == *id)
                })
            }
            None => None,
        };
        let mut copies = Vec::new();
        for effect in made.iter().flat_map(|entry| &entry.effects) {
            if let Some(found) = self
                .fact(asking, &effect.fact)
                .await?
                .and_then(|fact| task::of(&fact).cloned())
                && task::message(&found) == id
            {
                copies.push(found);
            }
        }
        known.put::<kind::Copies>(id.clone(), copies);
        Ok(())
    }

    /// The act's own entry of the act that made `message`: of the entries recorded under the key
    /// of its source, its author and its act's id, the last, after any take the act landed on its
    /// way (§9, clause 3), as a retry reads it; the one its content is kept with. None where the
    /// plane made it.
    pub(crate) async fn own_entry(
        &self,
        asking: &mut Asking<'_>,
        message: &Message,
    ) -> Result<Option<Entry>, Halt> {
        let source = &message.envelope.source;
        self.own_entry_of(asking, &source.author, &source.act).await
    }

    /// The own entry of the act `act` by `author`: of the entries recorded under its key, the
    /// last, as [`Machine::own_entry`] reads a message's; none where the plane made it.
    pub(crate) async fn own_entry_of(
        &self,
        asking: &mut Asking<'_>,
        author: &Author,
        act: &Id,
    ) -> Result<Option<Entry>, Halt> {
        let Some(key) = acts::keyed(author, act) else {
            return Ok(None);
        };
        let entries = self.entries(asking, act).await?;
        Ok((entries.into_iter()).rfind(|entry| acts::recorded_under(entry).as_ref() == Some(&key)))
    }

    /// The entries recorded under `id`, of whichever author, each read back from its bytes.
    pub(crate) async fn entries(
        &self,
        asking: &mut Asking<'_>,
        id: &Id,
    ) -> Result<Vec<Entry>, Halt> {
        self.recorded_under(asking, std::slice::from_ref(id))
            .await?;
        (asking.recorded.get(id).into_iter().flatten())
            .map(|bytes| read_entry(bytes))
            .collect()
    }
}

/// What a question reads by id: a row of the facts' table, or the entries recorded under an id,
/// or under each of two.
enum ById {
    /// The row under this id.
    Fact(Id),
    /// The entries under this id.
    Entries(Id),
    /// The entries under an act's id and under the id of the plane's entry that may be all the
    /// act recorded (`acts::recorded_for`).
    Record(Id, Id),
}

// jscpd:ignore-start: the closed sum of the kernel's questions, matched in full as the workspace
// asks, as `answer` matches it to answer each
/// Returns what `question` reads first by id, where it reads by one; none for a question answered
/// by another read, or by none.
fn read_by(question: &Question) -> Option<ById> {
    match question {
        Question::Hold(id)
        | Question::Task(id)
        | Question::Message(id)
        | Question::Set(id)
        | Question::Gated(id)
        | Question::Copies(id)
        | Question::Sourced(id)
        | Question::Shown(id) => Some(ById::Fact(id.clone())),
        Question::OpenTurn((registration, _)) => Some(ById::Fact(registration.clone())),
        Question::Role(name) => Some(ById::Fact(spell::role(name))),
        Question::Plan((seat, digest)) => Some(ById::Fact(spell::plan(seat, digest))),
        Question::Wakes(seat) => Some(ById::Fact(kernel::rules::wakes::key(seat))),
        Question::Hands(registration) => Some(ById::Fact(spell::door::hands_key(registration))),
        Question::Keyed((registration, seat)) => {
            Some(ById::Fact(spell::door::ended_key(registration, seat)))
        }
        Question::Entry(key) => Some(ById::Record(key.2.clone(), acts::recorded_for(key))),
        Question::Entries(id) => Some(ById::Entries(id.clone())),
        Question::Principal(_)
        | Question::Owner(_)
        | Question::Chain(_)
        | Question::Begun(_)
        | Question::Revoked(_)
        | Question::Offered(_)
        | Question::Holders(_)
        | Question::Overlapping(_)
        | Question::Held(_)
        | Question::Rules(_)
        | Question::Measure(_)
        | Question::Without(_)
        | Question::Sum(_)
        | Question::Head(_)
        | Question::Turn(_)
        | Question::Place(_)
        | Question::Reported(_)
        | Question::Door(_)
        | Question::Card(_)
        | Question::RunOut(_)
        | Question::Doors(())
        | Question::Under(_)
        | Question::Capped(_)
        | Question::Owed(_)
        | Question::Waking(_)
        | Question::Looked(_)
        | Question::Signal(_)
        | Question::Worked(_)
        | Question::Revision(())
        | Question::Due(_)
        | Question::Made(_)
        | Question::Roles(())
        | Question::Declarers(())
        | Question::Epochs(_)
        | Question::Authorization(_)
        | Question::Members(_)
        | Question::Grant(_)
        | Question::Waiting(_)
        | Question::Budget(_)
        | Question::Meter(_)
        | Question::Live(_)
        | Question::Nearest(_)
        | Question::Condition(_)
        | Question::Digest(_)
        | Question::PlanDigest(_)
        | Question::Draw(_) => None,
    }
}
// jscpd:ignore-end

/// A row of the facts' table read back from the bytes the store holds of it.
fn read_row(bytes: &[u8]) -> Result<spell::door::Row, Halt> {
    spell::door::read_row(bytes).map_err(|spell::Unread(what)| Halt::fault(unread(&what)))
}

/// An entry read back from the bytes the store holds of it.
fn read_entry(bytes: &[u8]) -> Result<Entry, Halt> {
    spell::read_entry(bytes).map_err(|spell::Unread(what)| Halt::fault(unread(&what)))
}

/// The words of a held value that does not read back.
fn unread(what: &str) -> String {
    format!("a value the store holds does not read back: {what}")
}
