// SPDX-License-Identifier: Apache-2.0
//! The texts of the plane's reasons about the guards of §6.7 and the shape of a send of several
//! (§4.7): the rate, the burst, the line on hops, the caps on gated tasks and their shares, the
//! line on selections, a selection's repeated seat, one of no seats, one about a fact and one that
//! states copies, and a send's line and copies. A guard's fix names what clears it, its window or
//! what the address holds, and else tells the person who runs munus, since only the space's owner
//! sets another line; a fix about a send's shape says how to make it again.

/// The message of `rate`.
pub(super) const RATE_MESSAGE: &str =
    "A message would pass the rate, the limit on what one principal says within an hour.";

/// The usual causes of `rate`.
pub(super) const RATE: &str = "The principal has said, within the rate's window, as many messages as its line allows, thirty in an hour by default: each act that leaves a message but an `answer` counts once for each party it reaches, each address of a selection and each copy among them (§6.7). A principal that sends on behalf of many parties meets it first. A refused act counts for nothing.";

/// What to do about `rate`.
pub(super) const RATE_FIX: &str = "Wait until the rate's window holds fewer messages, then make the act again; one that alone passes the line needs fewer parties, or another line in `charter.limits`. Where `until` is given, this guard admits it then; another may still refuse.";

/// The message of `burst`.
pub(super) const BURST_MESSAGE: &str =
    "A message would pass the burst, the limit on what one principal says within a minute.";

/// The usual causes of `burst`.
pub(super) const BURST: &str = "The principal has said, within the burst's window, as many messages as its line allows, ten in a minute by default: each act that leaves a message but an `answer` counts once for each party it reaches, so a selection of more than ten addresses is refused whole (§6.7). A refused act counts for nothing.";

/// What to do about `burst`.
pub(super) const BURST_FIX: &str = "Wait until the burst's window holds fewer messages, then make the act again; one that alone passes the line needs fewer parties, or another line in `charter.limits`. Where `until` is given, this guard admits it then; another may still refuse.";

/// The message of `hops`.
pub(super) const HOPS_MESSAGE: &str =
    "The send would open a task deeper in a chain of sends than the guard on hops allows.";

/// The usual causes of `hops`.
pub(super) const HOPS: &str = "The send names as its parent a task already as deep as the line on hops allows, four by default: a chain of sends, each made in the turn that fetched the one before, holds at most that many tasks (§6.7, §10). Two runtimes that hand work on to each other in turns meet it.";

/// What to do about `hops`.
pub(super) const HOPS_FIX: &str = "Give the act up, and tell the person who runs munus that the work is handed on deeper than the line on hops allows; the space's owner may set another line, in `charter.limits`.";

/// The message of `cap`.
pub(super) const CAP_MESSAGE: &str =
    "The send would pass the cap of gated tasks at an address it names.";

/// The usual causes of `cap`.
pub(super) const CAP: &str = "The address already has as many gated tasks as the cap of gated tasks allows, a hundred by default: past the cap of unattended tasks a new task waits gated, and past the cap of gated tasks the send is refused whole, its tasks counted one by one in the order of its addresses (§6.7).";

/// What to do about `cap`.
pub(super) const CAP_FIX: &str = "Wait until tasks gated at the address start or end, then make the act again; or tell the person who runs munus, since the space's owner may set another cap, in `charter.limits`.";

/// The message of `share`.
pub(super) const SHARE_MESSAGE: &str =
    "The send would pass its principal's share of the cap of gated tasks at an address it names.";

/// The usual causes of `share`.
pub(super) const SHARE: &str = "The principal already has as many of the address's gated tasks as its share of the cap of gated tasks allows: each principal has a share of each cap, so one principal's tasks never hold back every other's (§6.7).";

/// What to do about `share`.
pub(super) const SHARE_FIX: &str = "Wait until this principal's gated tasks at the address start or end, then make the act again; or tell the person who runs munus, since the space's owner may set another share, in `charter.limits`.";

/// The message of `selection_cap`.
pub(super) const SELECTION_CAP_MESSAGE: &str =
    "The selection names more seats than the line on selections allows.";

/// The usual causes of `selection_cap`.
pub(super) const SELECTION_CAP: &str = "A send or an `ask` to a selection names more addresses than the guard on selections allows, ten thousand by default; past it the send is refused whole (§6.7).";

/// What to do about `selection_cap`.
pub(super) const SELECTION_CAP_FIX: &str = "Make the act again to at most `line` addresses, in several acts; or tell the person who runs munus: the space's owner may set another line, as `selections` in `charter.limits`.";

/// The message of `selection_repeats`.
pub(super) const SELECTION_REPEATS_MESSAGE: &str = "The selection names a seat more than once.";

/// The usual causes of `selection_repeats`.
pub(super) const SELECTION_REPEATS: &str = "A send or an `ask` to a selection names one seat twice, or an addition to an ask names a seat its expected set already holds (§4.7).";

/// What to do about `selection_repeats`.
pub(super) const SELECTION_REPEATS_FIX: &str = "Make the act again naming each address once, `address` the first named twice; an addition to an ask names none the ask already names.";

/// The message of `empty_selection`.
pub(super) const EMPTY_SELECTION_MESSAGE: &str = "The send names a selection of no seats.";

/// The usual causes of `empty_selection`.
pub(super) const EMPTY_SELECTION: &str = "A send to a selection names an empty list of seats, as one made from a file, a query or a list that held nobody does. A selection opens a task at each seat it names, so one of none would tell no one (§4.7).";

/// What to do about `empty_selection`.
pub(super) const EMPTY_SELECTION_FIX: &str =
    "Make the send again naming at least one seat; where there is no one to tell, give it up.";

/// The message of `about_on_a_selection`.
pub(super) const ABOUT_ON_A_SELECTION_MESSAGE: &str =
    "The send to a selection states a fact it is about.";

/// The usual causes of `about_on_a_selection`.
pub(super) const ABOUT_ON_A_SELECTION: &str = "A send to a selection states `about`, whatever it names, an id that names no fact included. A joined message joins one task, and a selection opens a task at each of its seats, so a send cannot be both (§4.3, §4.7).";

/// What to do about `about_on_a_selection`.
pub(super) const ABOUT_ON_A_SELECTION_FIX: &str = "Make the send to the selection again with no `about`; to say something on the fact's task, send about it to one seat.";

/// The message of `copies_on_a_selection`.
pub(super) const COPIES_ON_A_SELECTION_MESSAGE: &str =
    "The send to a selection states copies other than one.";

/// The usual causes of `copies_on_a_selection`.
pub(super) const COPIES_ON_A_SELECTION: &str = "A send to a selection states `copies` other than one, none included. A selection opens one task at each of its seats, and copies above one are for a send to a single seat (§4.7).";

/// What to do about `copies_on_a_selection`.
pub(super) const COPIES_ON_A_SELECTION_FIX: &str = "Make the send to the selection again with no `copies`; to give one seat several tasks, send to that seat alone with its copies.";

/// The message of `line_below_one`.
pub(super) const LINE_BELOW_ONE_MESSAGE: &str =
    "The send's line asks for fewer than one copy to close its set.";

/// The usual causes of `line_below_one`.
pub(super) const LINE_BELOW_ONE: &str = "A send of several, a selection or copies at one seat, states the line `k_of_n` with k below one (§4.7).";

/// What to do about `line_below_one`.
pub(super) const LINE_BELOW_ONE_FIX: &str =
    "Make the send again with a line of at least one, such as `one`.";

/// The message of `line_over_one_copy`.
pub(super) const LINE_OVER_ONE_COPY_MESSAGE: &str = "The send states a line over a single task.";

/// The usual causes of `line_over_one_copy`.
pub(super) const LINE_OVER_ONE_COPY: &str = "A send that opens one task, a selection of one or a single copy, states a line: a line closes a set of several (§4.7).";

/// What to do about `line_over_one_copy`.
pub(super) const LINE_OVER_ONE_COPY_FIX: &str =
    "Make the send again with no line, or to several copies or addresses.";

/// The message of `line_past_copies`.
pub(super) const LINE_PAST_COPIES_MESSAGE: &str =
    "The send's line asks for more tasks than the send opens.";

/// The usual causes of `line_past_copies`.
pub(super) const LINE_PAST_COPIES: &str = "A send of several states the line `k_of_n` with k past the number of its copies or addresses (§4.7).";

/// What to do about `line_past_copies`.
pub(super) const LINE_PAST_COPIES_FIX: &str =
    "Make the send again with a line no greater than its number of copies or addresses.";

/// The message of `more_copies_than_places`.
pub(super) const MORE_COPIES_THAN_PLACES_MESSAGE: &str =
    "The send asks for more copies at one seat than the seat has places.";

/// The usual causes of `more_copies_than_places`.
pub(super) const MORE_COPIES_THAN_PLACES: &str =
    "A send states copies at one seat past the number of places the seat's role gives it (§4.7).";

/// What to do about `more_copies_than_places`.
pub(super) const MORE_COPIES_THAN_PLACES_FIX: &str =
    "Make the send again with no more copies than the seat has places.";
