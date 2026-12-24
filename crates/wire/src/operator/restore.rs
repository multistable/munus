// SPDX-License-Identifier: Apache-2.0
//! A restore's plan: the form its digest is made of, which `munus restore --apply` names.
//!
//! Nothing keeps a plan. `--plan` prints its digest; `--apply` makes the plan again, of the store
//! and the copy as they are then, and restores only where the two digests are equal, so that a
//! store that took an act, or a copy written again, since the plan is never put back unseen. The
//! form holds the storage and its place, the copy's bytes by their SHA-256, and the store by its
//! era and its heads, which every act moves. The anchor is not in it. Its numbers are written as decimal strings, as a head's revision runs to
//! 2^63, past what a JSON number holds exactly.

use serde::Serialize;
use serde_json::Value;

use crate::ledger::digest;
use crate::{Digest, Error, Natural, Refusal, Text};

/// What a restore's plan covers, its form: the storage it puts the copy back in and where, the
/// copy, and the store it replaces as it stands; so that a plan made again of anything else has
/// another digest.
///
/// Its digest is SHA-256 of its hashed form, the form under the one key `restore_plan`, so that no
/// digest of the plane's is a restore plan's. The command makes and compares it; the plane never
/// sees it.
///
/// # Examples
///
/// ```
/// use munus_wire::{Natural, RestoreHead, RestorePlace, RestorePlan, Text};
///
/// let place = RestorePlace::Directory(Text::new("/var/lib/munus")?);
/// let head = RestoreHead::new(Text::new("dev")?, Natural::from(1), Natural::from(6));
/// let plan = RestorePlan::new(place, [0xab; 32]).standing(Natural::from(0), vec![head]);
/// assert_eq!(
///     plan.hashed()?,
///     format!(
///         r#"{{"restore_plan":{{"copy":{{"sha256":"{}"}},"place":"/var/lib/munus","storage":"directory","store":{{"era":"0","heads":[{{"generation":"1","revision":"6","space":"dev"}}],"stands":true}}}}}}"#,
///         "ab".repeat(32),
///     )
/// );
/// assert!(plan.digest()?.as_str().starts_with("sha256:"));
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestorePlan {
    /// Where the copy is put back.
    place: RestorePlace,
    /// The SHA-256 of the copy's bytes.
    copy: [u8; 32],
    /// The store as it stands, its era and its heads; none where no store stands.
    store: Option<(Natural, Vec<RestoreHead>)>,
}

/// Where a restore puts its copy back: a directory's embedded store, by its path, or a store on
/// Postgres, by its database and schema, with the directory that keeps its anchor.
///
/// A place on Postgres holds no user, no password and no address as it was typed, so a digest
/// printed says nothing of a credential.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum RestorePlace {
    /// The data directory, as `--data` or `store.data` names it, its path made whole.
    Directory(Text),
    /// The store on Postgres that the settings name.
    Postgres {
        /// The database's host, as the settings resolved it.
        host: Text,
        /// The database's port.
        port: Natural,
        /// The database's name.
        database: Text,
        /// The schema that holds the store, `store.schema`.
        schema: Text,
        /// The directory that keeps the store's anchor, `store.data`, its path made whole.
        data: Text,
    },
}

/// The head of one space of a store: its generation and its revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RestoreHead {
    /// The space.
    space: Text,
    /// Its generation.
    generation: Natural,
    /// Its last revision.
    revision: Natural,
}

impl RestoreHead {
    /// Returns the head of `space`, at `generation` and `revision`.
    #[must_use]
    pub const fn new(space: Text, generation: Natural, revision: Natural) -> Self {
        Self {
            space,
            generation,
            revision,
        }
    }
}

/// The store, as the form writes it: whether it stands, and where it does its era and its heads.
#[derive(Serialize)]
struct StoreForm<'a> {
    /// Whether a store stands.
    stands: bool,
    /// Its era, where it stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    era: Option<&'a Natural>,
    /// Its heads, where it stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    heads: Option<&'a [RestoreHead]>,
}

/// The copy, as the form writes it.
#[derive(Serialize)]
struct CopyForm {
    /// The SHA-256 of its bytes, in 64 lower-case hexadecimal digits.
    sha256: String,
}

/// The form, as it is written.
#[derive(Serialize)]
struct Form<'a> {
    /// `directory` or `postgres`.
    storage: &'static str,
    /// Where.
    place: &'a RestorePlace,
    /// The copy.
    copy: CopyForm,
    /// The store.
    store: StoreForm<'a>,
}

/// A restore plan's hashed form, before it is written: its form under its one key.
#[derive(Serialize)]
struct Wrapped<'a> {
    /// The form.
    restore_plan: Form<'a>,
}

impl RestorePlan {
    /// Returns the form of a plan that puts back at `place` the copy whose bytes have the SHA-256
    /// `copy`, where no store stands.
    #[must_use]
    pub const fn new(place: RestorePlace, copy: [u8; 32]) -> Self {
        Self {
            place,
            copy,
            store: None,
        }
    }

    /// Returns the form, replacing the store that stands at the era `era` with the heads `heads`,
    /// one head for each space, which it holds in the order of their spaces, whatever order they
    /// are given in.
    #[must_use]
    pub fn standing(mut self, era: Natural, mut heads: Vec<RestoreHead>) -> Self {
        heads.sort_by(|one, other| one.space.as_str().cmp(other.space.as_str()));
        self.store = Some((era, heads));
        self
    }

    /// Returns the refusal of an apply that names `planned`, where this plan, made again of the
    /// store and the copy as they are now, is another: `restore_moved`, with this plan's digest as
    /// `now` and its store, as the form writes it, as `store`.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] where its form cannot be written, which a form of texts never meets.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Digest, Natural, RestoreHead, RestorePlace, RestorePlan, Text};
    ///
    /// let head = RestoreHead::new(Text::new("dev")?, Natural::from(1), Natural::from(6));
    /// let place = RestorePlace::Directory(Text::new("/var/lib/munus")?);
    /// let now = RestorePlan::new(place, [0; 32]).standing(Natural::from(0), vec![head]);
    /// let planned = Digest::new(&format!("sha256:{}", "0".repeat(64)))?;
    /// let refusal = now.moved(&planned)?;
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["now"], now.digest()?.as_str());
    /// assert_eq!(refusal.details()["store"]["heads"][0]["revision"], "6");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn moved(&self, planned: &Digest<Self>) -> Result<Refusal, Error> {
        let now = self.digest()?;
        let (planned, now) = (Text::new(planned.as_str())?, Text::new(now.as_str())?);
        Ok(Refusal::restore_moved(&planned, &now, self.store()?))
    }

    /// Returns the store as its form writes it: `stands`, and where it stands its era and its heads:
    /// what the digest covers of it, and what `munus restore` prints of it, from this one writer.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] where it cannot be written, which a form of texts never meets.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{RestorePlace, RestorePlan, Text};
    ///
    /// let plan = RestorePlan::new(RestorePlace::Directory(Text::new("/srv/munus")?), [0; 32]);
    /// assert_eq!(plan.store()?, serde_json::json!({ "stands": false }));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn store(&self) -> Result<Value, Error> {
        serde_json::to_value(self.store_form()).map_err(|_| Error::NotHashable)
    }

    /// Returns its hashed form: `{"restore_plan":` and its form in the form of RFC 8785, then `}`.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] where the form cannot be written, which a form of texts never meets.
    pub fn hashed(&self) -> Result<String, Error> {
        let storage = match self.place {
            RestorePlace::Directory(_) => "directory",
            RestorePlace::Postgres { .. } => "postgres",
        };
        let copy = CopyForm {
            sha256: (self.copy.iter())
                .flat_map(|byte| [byte >> 4, byte & 0xf])
                .filter_map(|digit| char::from_digit(u32::from(digit), 16))
                .collect(),
        };
        digest::hashed(&Wrapped {
            restore_plan: Form {
                storage,
                place: &self.place,
                copy,
                store: self.store_form(),
            },
        })
    }

    /// Returns its digest, which `--plan` prints and `--apply` names.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] where its hashed form cannot be written, as [`RestorePlan::hashed`].
    pub fn digest(&self) -> Result<Digest<Self>, Error> {
        self.hashed().map(|hashed| Digest::of(&hashed))
    }

    /// The store, as its form writes it.
    fn store_form(&self) -> StoreForm<'_> {
        StoreForm {
            stands: self.store.is_some(),
            era: self.store.as_ref().map(|(era, _)| era),
            heads: self.store.as_ref().map(|(_, heads)| heads.as_slice()),
        }
    }
}
