// SPDX-License-Identifier: Apache-2.0
//! The constructors of the plane's refusals: of an act, by what it names, by the guard that refused
//! it or by who makes it, and of a pull.

use serde_json::Value;

use super::Refusal;
use crate::{Natural, Reason, Text};

/// The constructors of the plane's refusals, one for each reason, as those of a command's.
impl Refusal {
    /// Returns the plane's refusal of an act made under an id that another act of its author is recorded under; it declares no key, and names under `recorded` what the act recorded refers to.
    ///
    /// A retry of the act recorded, the same act under the same id, is
    /// answered as it was recorded, and never refused so (§8.1, step 2).
    /// Another act under the id is told the act recorded under it, as a retry
    /// would see it (§9, clause 3): `recorded` is the id of the fact that act
    /// opened or holds, such as the task a send opened or the hold a take
    /// began, which its receipt named; and none where it opened and holds
    /// nothing, as an `answer` does, which the details say as `null`, so that
    /// it is told apart from a refusal that does not say. The plane gives no
    /// such refusal yet: it answers an act under the id of one that opened
    /// nothing as not built. The key is one the reason does not declare, which
    /// every reader accepts.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::id_conflict(Some(&Text::new("task-1")?));
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["recorded"], "task-1");
    /// assert!(Refusal::id_conflict(None).details()["recorded"].is_null());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn id_conflict(recorded: Option<&Text>) -> Self {
        let mut refusal = Self::new(Reason::IdConflict, &[]);
        refusal.details.insert(
            "recorded".to_owned(),
            Value::from(recorded.map(Text::as_str)),
        );
        refusal
    }

    /// Returns the plane's refusal of a message past the limit for a pair; it declares no key.
    ///
    /// The guard that refused travels beside the refusal, by its name in
    /// §6.7, `limit for a pair`, as a problem's `rule`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::pair().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn pair() -> Self {
        Self::new(Reason::Pair, &[])
    }

    /// Returns the plane's refusal of an act or a pull that names a turn that has ended; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::turn_ended().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn turn_ended() -> Self {
        Self::new(Reason::TurnEnded, &[])
    }

    /// Returns the plane's refusal of a message that repeats one from the same seat to the same address that is still unattended; it declares no key, and carries `address`, the first of the act's addresses that holds such a copy, as `<role>/<key>`, and `count`, how many of them do, as a whole number.
    ///
    /// The guard that refused travels beside the refusal, by its name in
    /// §6.7, `repeats`, as a problem's `rule`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Natural, Refusal, Text};
    ///
    /// let refusal = Refusal::repeat(&Text::new("agent/bo")?, &Natural::from(2));
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["address"], "agent/bo");
    /// assert_eq!(refusal.details()["count"], "2");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn repeat(address: &Text, count: &Natural) -> Self {
        Self::new(Reason::Repeat, &[])
            .carrying("address", address.as_str())
            .carrying("count", count.as_str())
    }

    /// Returns the plane's refusal of an act whose principal does not attend the seat it is made as, or that names a hold, or would take a task, that is not that seat's; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_holder().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_holder() -> Self {
        Self::new(Reason::NotHolder, &[])
    }

    /// Returns the plane's refusal of an act of a task's holder, such as an `answer` or a `release`, by a principal that does not have the task in custody as the seat the act is made as; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_custodian().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_custodian() -> Self {
        Self::new(Reason::NotCustodian, &[])
    }

    /// Returns the plane's refusal of a `cancel` of a task that another principal sent; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_owed().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_owed() -> Self {
        Self::new(Reason::NotOwed, &[])
    }

    /// Returns the plane's refusal of an act that names a turn its principal did not pull as its seat since it last took that seat, or an `attend` of one it has attended; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::no_such_turn().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn no_such_turn() -> Self {
        Self::new(Reason::NoSuchTurn, &[])
    }

    /// Returns the plane's refusal of a pull that names a task its puller does not have in custody at the seat it pulls at; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_held().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_held() -> Self {
        Self::new(Reason::NotHeld, &[])
    }

    /// Returns the plane's refusal of a pull that names no task; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::fetch_unnamed().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn fetch_unnamed() -> Self {
        Self::new(Reason::FetchUnnamed, &[])
    }

    /// Returns the plane's refusal of an act that would declare or amend a role named `owner`, or take or offer one of its seats; it declares no key.
    ///
    /// The scope's built-in role, `owner`, has its seat filled by appointment
    /// and never taken (§3.2, §6.1), so that no principal reads what is served
    /// to the scope's owner. The plane gives the code `built_in` for a role so
    /// named; §1.5 gives it too for a declaration of a built-in meter, which no
    /// act the plane reads from the wire states.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::built_in().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn built_in() -> Self {
        Self::new(Reason::BuiltIn, &[])
    }

    /// Returns the plane's refusal of an act on what has ended: a task taken, cancelled or amended
    /// after its end, a hold revoked after its end, a gated act approved after it passed or ended,
    /// or an ask added to after its close; it declares no key.
    ///
    /// Nothing ended takes an act again (§1.1, §4.4, §5, §8.1), so an agent that meets it gives
    /// the act up, as when another session took the task first and answered it.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::closed().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn closed() -> Self {
        Self::new(Reason::Closed, &[])
    }

    /// Returns the plane's refusal of a take of a seat by a principal whose role does not admit
    /// it; it declares no key.
    ///
    /// A role that a principal's own start declared admits that principal alone (§3.2), until it or
    /// the space's owner admits another, so a fleet whose agents share one role has the space's owner
    /// declare it first, open to every principal.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_eligible().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_eligible() -> Self {
        Self::new(Reason::NotEligible, &[])
    }

    /// Returns the plane's refusal of a take that presents an incarnation of its registration that
    /// a new start has replaced: the runtime that made it is fenced, and must stop (§3.3).
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::superseded().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn superseded() -> Self {
        Self::new(Reason::Superseded, &[])
    }

    /// Returns the plane's refusal of an act that names a role, or a seat of one, that the space
    /// does not declare, with `nearest`: the declared names nearest the one it gave, nearest first,
    /// a list. The reason declares no key, so a reader of any version reads the refusal: `nearest`
    /// is a key beside its declared ones, as `id_conflict`'s `recorded` is.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::undeclared(&[Text::new("agent")?]);
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["nearest"], serde_json::json!(["agent"]));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn undeclared(nearest: &[Text]) -> Self {
        Self::new(Reason::Undeclared, &[]).listing("nearest", nearest)
    }

    /// Returns the plane's refusal of a send to an address whose role the space does not declare:
    /// as [`Refusal::undeclared`], with `nearest`, the declared roles nearest that role, and
    /// `address`, the first such address in the order the send states, as `<role>/<key>`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::undeclared_at(&Text::new("agnet/bo")?, &[Text::new("agent")?]);
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["nearest"], serde_json::json!(["agent"]));
    /// assert_eq!(refusal.details()["address"], "agnet/bo");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn undeclared_at(address: &Text, nearest: &[Text]) -> Self {
        Self::undeclared(nearest).carrying("address", address.as_str())
    }

    /// Returns the plane's refusal of an act its principal has no power to make, as an approval by
    /// one that is no witness the gate names; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::no_power().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn no_power() -> Self {
        Self::new(Reason::NoPower, &[])
    }
}
