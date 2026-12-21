// SPDX-License-Identifier: Apache-2.0
//! The constructors of the plane's refusals by a guard of §6.7, which names itself as the
//! problem's `rule`, and of a send of several whose line or copies it cannot take (§4.7).

use super::Refusal;
use crate::{Natural, Reason, Text};

/// The constructors of the plane's refusals by the guards and of a send's shape, one for each reason.
impl Refusal {
    /// Returns this refusal of a message past a guard's line, `rate`, `burst` or `pair`, with what its details carry beyond the keys its reason declares: `line`, the line in force, as `charter.limits` writes it; and `until`, the instant of the ledger's time, in seconds, from which the guard that refused admits the message, where a wait does, which a refusal by `pair` never carries.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, Refusal, Text};
    ///
    /// let refusal = Refusal::burst().at_line(&Text::new("10/1m")?, Some(Natural::from(1_766_000_060)));
    /// assert_eq!(refusal.details()["line"], "10/1m");
    /// assert_eq!(refusal.details()["until"], "1766000060");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn at_line(&self, line: &Text, until: Option<Natural>) -> Self {
        let mut refusal = self.clone();
        (refusal.details).insert("line".to_owned(), line.as_str().into());
        if let Some(until) = until {
            (refusal.details).insert("until".to_owned(), until.as_str().into());
        }
        refusal
    }

    /// Returns the plane's refusal for `rate`: a message would pass the rate, the limit on what one principal says within an hour; it declares no key.
    ///
    /// The guard that refused travels beside the refusal, by its name in
    /// §6.7, `rate`, as a problem's `rule`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::rate().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn rate() -> Self {
        Self::new(Reason::Rate, &[])
    }

    /// Returns the plane's refusal for `burst`: a message would pass the burst, the limit on what one principal says within a minute; it declares no key.
    ///
    /// The guard that refused travels beside the refusal, by its name in
    /// §6.7, `burst`, as a problem's `rule`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::burst().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn burst() -> Self {
        Self::new(Reason::Burst, &[])
    }

    /// Returns the plane's refusal for `hops`: the send would open a task deeper in a chain of sends than the line on hops allows; it declares no key.
    ///
    /// The guard that refused travels beside the refusal, by its name in
    /// §6.7, `hops`, as a problem's `rule`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::hops().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn hops() -> Self {
        Self::new(Reason::Hops, &[])
    }

    /// Returns the plane's refusal for `cap`: the send would pass the cap of gated tasks at an address it names; it declares no key.
    ///
    /// The guard that refused travels beside the refusal, by its name in
    /// §6.7, `open tasks`, as a problem's `rule`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::cap().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn cap() -> Self {
        Self::new(Reason::Cap, &[])
    }

    /// Returns the plane's refusal for `share`: the send would pass its principal's share of the cap of gated tasks at an address it names; it declares no key.
    ///
    /// The guard that refused travels beside the refusal, by its name in
    /// §6.7, `open tasks`, as a problem's `rule`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::share().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn share() -> Self {
        Self::new(Reason::Share, &[])
    }

    /// Returns the plane's refusal for `selection_cap`: the selection names more seats than the line on selections allows; it declares no key, and carries `line`, the most addresses one act may name, as `charter.limits` writes it.
    ///
    /// The guard that refused travels beside the refusal, by its name in
    /// §6.7, `selections`, as a problem's `rule`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::selection_cap(&Text::new("2")?);
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["line"], "2");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn selection_cap(line: &Text) -> Self {
        Self::new(Reason::SelectionCap, &[]).carrying("line", line.as_str())
    }

    /// Returns the refusal for `selection_repeats`: the selection names a seat more than once; it declares no key, and carries `address`, the first address named twice, as `<role>/<key>`: of those named more than once, the one whose second mention comes first.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::selection_repeats(&Text::new("agent/bo")?);
    /// assert_eq!(refusal.code(), Code::InvalidInput);
    /// assert_eq!(refusal.details()["address"], "agent/bo");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn selection_repeats(address: &Text) -> Self {
        Self::new(Reason::SelectionRepeats, &[]).carrying("address", address.as_str())
    }

    /// Returns the plane's refusal for `empty_selection`: the send names a selection of no seats; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::empty_selection().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn empty_selection() -> Self {
        Self::new(Reason::EmptySelection, &[])
    }

    /// Returns the plane's refusal for `about_on_a_selection`: the send to a selection states a fact it is about; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::about_on_a_selection().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn about_on_a_selection() -> Self {
        Self::new(Reason::AboutOnASelection, &[])
    }

    /// Returns the plane's refusal for `copies_on_a_selection`: the send to a selection states copies other than one; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::copies_on_a_selection().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn copies_on_a_selection() -> Self {
        Self::new(Reason::CopiesOnASelection, &[])
    }

    /// Returns the plane's refusal for `line_below_one`: the send's line asks for fewer than one copy to close its set; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::line_below_one().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn line_below_one() -> Self {
        Self::new(Reason::LineBelowOne, &[])
    }

    /// Returns the plane's refusal for `line_over_one_copy`: the send states a line over a single task; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::line_over_one_copy().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn line_over_one_copy() -> Self {
        Self::new(Reason::LineOverOneCopy, &[])
    }

    /// Returns the plane's refusal for `line_past_copies`: the send's line asks for more tasks than the send opens; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::line_past_copies().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn line_past_copies() -> Self {
        Self::new(Reason::LinePastCopies, &[])
    }

    /// Returns the plane's refusal for `more_copies_than_places`: the send asks for more copies at one seat than the seat has places; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::more_copies_than_places().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn more_copies_than_places() -> Self {
        Self::new(Reason::MoreCopiesThanPlaces, &[])
    }
}
