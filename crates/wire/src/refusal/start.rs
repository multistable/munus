// SPDX-License-Identifier: Apache-2.0
//! The constructors of the refusals that a server's start gives where it does not come to listen:
//! its port, its data directory, its store, the volume the directory is on, and its settings;
//! and of those `munus migrate` shares with it, of the store's database; and of a backup's copy
//! that `munus backup` could not write, or of the store it could not read for it.
//!
//! Each but the settings', `store_untrusted`, `schema_unmigrated`, `schema_locked`,
//! `database_refused`, `anchor_unmatched`, `anchor_behind`, `era_behind`, `charter_refused`,
//! `copy_unwritten` and `store_uncopied` declares no key: what the start met is the program's
//! note to say, in its own words, and each fix is the one change that clears every case of its
//! reason. A refused setting declares which, where its value came from and the change it needs,
//! since each setting has a change of its own; a store that is not trusted, or whose database
//! refuses, declares what the store found, since its causes need each its own change; an
//! unmigrated schema declares the version it holds and the one read; a locked one, the schema and
//! how long the migration waited for its lock; a charter that could not stand, the role and what
//! kept it from standing; an anchor behind its store, the store's head and what the anchor holds;
//! and a store behind its anchor's era, both eras.

use crate::{Reason, Refusal, Text, Unusable};

impl Refusal {
    /// Returns the refusal of a start whose server could not listen at the port it names; it
    /// declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::port_taken();
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn port_taken() -> Self {
        Self::new(Reason::PortTaken, &[])
    }

    /// Returns the refusal of a start whose server could not listen at the port that `setting`
    /// names, where it listens at more than one; it carries `setting`, the setting's path, beyond
    /// the keys its reason declares, which a reader takes as it takes any it does not know.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Refusal, Text};
    ///
    /// let refusal = Refusal::port_taken_at(&Text::new("a2a.port")?);
    /// assert_eq!(refusal.details()["setting"], "a2a.port");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn port_taken_at(setting: &Text) -> Self {
        let mut refusal = Self::port_taken();
        (refusal.details).insert("setting".to_owned(), setting.as_str().into());
        refusal
    }

    /// Returns the refusal of a start that cannot serve its data directory as the directory
    /// stands; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::data_unusable().code(), Code::Generic);
    /// ```
    #[must_use]
    pub fn data_unusable() -> Self {
        Self::new(Reason::DataUnusable, &[])
    }

    /// Returns the refusal of a start, or of a restore, that cannot serve its data directory as the
    /// directory stands, for `cause`; it carries `cause`, the member's text, beyond the keys its
    /// reason declares, which a reader takes as it takes any it does not know.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Refusal, Unusable};
    ///
    /// let refusal = Refusal::data_unusable_for(Unusable::Shared);
    /// assert_eq!(refusal.details()["cause"], Unusable::Shared.text());
    /// ```
    #[must_use]
    pub fn data_unusable_for(cause: Unusable) -> Self {
        Self::data_unusable().carrying("cause", cause.text())
    }

    /// Returns the refusal of a start that could not open the store or the anchor its data
    /// directory keeps, or make its space there; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::store_unopened().code(), Code::Generic);
    /// ```
    #[must_use]
    pub fn store_unopened() -> Self {
        Self::new(Reason::StoreUnopened, &[])
    }

    /// Returns the refusal of a start, or of a command that opens a store, on a store that a
    /// later release wrote: what is ahead (`of`), the version or the spelling the store is at
    /// (`holds`) and the newest this release reads (`reads`).
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::store_ahead(&Text::new("spelling")?, &Text::new("7")?, &Text::new("6")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["holds"], "7");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn store_ahead(of: &Text, holds: &Text, reads: &Text) -> Self {
        Self::new(Reason::StoreAhead, &[of, holds, reads])
    }

    /// Returns the refusal of a start whose data directory's volume, or this user's quota on it,
    /// has no room left; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::volume_full().code(), Code::Generic);
    /// ```
    #[must_use]
    pub fn volume_full() -> Self {
        Self::new(Reason::VolumeFull, &[])
    }

    /// Returns the refusal of a start whose settings hold a value that its mode does not serve, or
    /// that no setting takes; it declares `setting`, the setting's path, `source`, where its value
    /// came from, and `change`, the change it needs.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::settings_refused(
    ///     &Text::new("clock")?,
    ///     &Text::new("flag")?,
    ///     &Text::new("Serve production on the system's clock.")?,
    /// );
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["setting"], "clock");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn settings_refused(setting: &Text, source: &Text, change: &Text) -> Self {
        Self::new(Reason::SettingsRefused, &[setting, source, change])
    }

    /// Returns the refusal of a start that cannot trust its store's server as the store's
    /// address asks; it declares `cause`, what the store found, in words.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::store_untrusted(&Text::new("the server speaks no TLS")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["cause"], "the server speaks no TLS");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn store_untrusted(cause: &Text) -> Self {
        Self::new(Reason::StoreUntrusted, &[cause])
    }

    /// Returns the refusal of a server started on a schema that holds no store, or one at an
    /// older version than it reads; it declares `holds`, the version the schema holds or `none`,
    /// and `reads`, the version the program reads.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::schema_unmigrated(&Text::new("none")?, &Text::new("6")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["holds"], "none");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn schema_unmigrated(holds: &Text, reads: &Text) -> Self {
        Self::new(Reason::SchemaUnmigrated, &[holds, reads])
    }

    /// Returns the refusal of a migration that waited for the lock another migration of the schema
    /// holds, and changed nothing; it declares `schema`, the schema, and `waited`, how many
    /// seconds it waited.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::schema_locked(&Text::new("munus")?, &Text::new("30")?);
    /// assert_eq!(refusal.code(), Code::Transient);
    /// assert_eq!(refusal.details()["waited"], "30");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn schema_locked(schema: &Text, waited: &Text) -> Self {
        Self::new(Reason::SchemaLocked, &[schema, waited])
    }

    /// Returns the refusal of a start or a migration whose store's database refuses what it needs
    /// of it, or holds what the store does not take; it declares `cause`, what the store found,
    /// in words.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::database_refused(&Text::new("the server was not reached")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["cause"], "the server was not reached");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn database_refused(cause: &Text) -> Self {
        Self::new(Reason::DatabaseRefused, &[cause])
    }

    /// Returns the refusal of a start whose anchor holds nothing of the space that its store on
    /// Postgres has served; it declares `space` and `data`, the directory that keeps the anchor.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::anchor_unmatched(&Text::new("dev")?, &Text::new("/var/lib/munus")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["data"], "/var/lib/munus");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn anchor_unmatched(space: &Text, data: &Text) -> Self {
        Self::new(Reason::AnchorUnmatched, &[space, data])
    }

    /// Returns the refusal of a start whose store holds entries past what its anchor holds; it
    /// declares `space`, the store's head by `head_generation` and `head_revision`, and the
    /// anchor's generation and highest revision issued by `anchor_generation` and
    /// `anchor_issued`, each a whole number.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let number = |number: &str| Text::new(number);
    /// let (head, anchor) = ((number("1")?, number("41")?), (number("1")?, number("0")?));
    /// let refusal = Refusal::anchor_behind(&Text::new("dev")?, (&head.0, &head.1), (&anchor.0, &anchor.1));
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["head_revision"], "41");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn anchor_behind(space: &Text, head: (&Text, &Text), anchor: (&Text, &Text)) -> Self {
        Self::new(
            Reason::AnchorBehind,
            &[space, head.0, head.1, anchor.0, anchor.1],
        )
    }

    /// Returns the refusal of a start whose store is at an era before its anchor's; it declares
    /// `store` and `anchor`, each era a whole number.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::era_behind(&Text::new("1")?, &Text::new("2")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["anchor"], "2");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn era_behind(store: &Text, anchor: &Text) -> Self {
        Self::new(Reason::EraBehind, &[store, anchor])
    }

    /// Returns the refusal of a start whose `charter.roles` declares a role that could not be
    /// made to stand as the charter says; it declares `role`, and `cause`, what kept it from
    /// standing, in words.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::charter_refused(&Text::new("agent")?, &Text::new("built_in")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["role"], "agent");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn charter_refused(role: &Text, cause: &Text) -> Self {
        Self::new(Reason::CharterRefused, &[role, cause])
    }

    /// Returns the refusal of a start whose `charter.limits` sets a line that could not be made
    /// to stand as the charter says; it declares `line`, and `cause`, what kept it from standing,
    /// in words.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::limit_refused(&Text::new("limit per pair")?, &Text::new("undeclared")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["line"], "limit per pair");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn limit_refused(line: &Text, cause: &Text) -> Self {
        Self::new(Reason::LimitRefused, &[line, cause])
    }

    /// Returns the refusal of a backup whose copy could not be written at the path its command
    /// names; it declares `why`: `exists`, `full` or `unwritable`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::copy_unwritten(&Text::new("exists")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["why"], "exists");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn copy_unwritten(why: &Text) -> Self {
        Self::new(Reason::CopyUnwritten, &[why])
    }

    /// Returns the refusal of a backup that could not read the store its settings name; it
    /// declares `why`: `none`, `behind`, `ahead` or `unreadable`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::store_uncopied(&Text::new("behind")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["why"], "behind");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn store_uncopied(why: &Text) -> Self {
        Self::new(Reason::StoreUncopied, &[why])
    }
}
