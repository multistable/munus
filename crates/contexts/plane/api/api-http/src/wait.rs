// SPDX-License-Identifier: Apache-2.0
//! A wait's length and what it waits for, as its route's two parameters give them: `seconds`, a
//! whole number from 0 to 300, in the store's seconds, where it gives none the machine's own, 60;
//! 0 is a length like any other, answered at once, and never taken as none. And `until`, `ended`,
//! where it gives none, or `asked`: until what it names ends or has a question open, whoever asked
//! it. A wait on a seat takes `seconds` and no `until`, which means nothing there, and is refused, so
//! that its caller hears of the mistake. The page a wait asks for, its `first` and `after`, is in its
//! body, as a read's is, and no parameter of its route.

use wire::{Position, Until};

/// The longest a wait is held, in seconds: a longer one is refused as malformed.
pub(crate) const LONGEST: u64 = 300;

/// The route's parameter of a length.
const SECONDS: &str = "seconds";

/// The route's parameter of what it waits for.
const UNTIL: &str = "until";

/// What a wait on a seat that names `until` is refused for, in the words of a `malformed`: any
/// `until`, `changed` among them, since a seat has no ending, question, position or messages for
/// one to name; it is a form that does not exist, not one still to be built.
pub(crate) const NO_UNTIL: &str = "a wait on a seat takes `seconds` and no `until`: it is answered `waiting` once a task waits at the seat for a holder, or `not_ended` once its seconds pass";

/// Says whether `query`, a wait's route's query, names `until`, which a wait on a seat takes none
/// of.
pub(crate) fn names_until(query: Option<&str>) -> bool {
    query.is_some_and(|query| {
        (query.split('&')).any(|pair| pair.split_once('=').map_or(pair, |(name, _)| name) == UNTIL)
    })
}

/// Returns the length of a wait that `query`, its route's query, gives, none where it gives no
/// `seconds`; and what it waits for, the end where it gives no `until`.
///
/// # Errors
///
/// What the reader says of a query that names another parameter, names one twice, gives `seconds`
/// no whole number from 0 to 300, or `until` neither `ended` nor `asked`.
pub(crate) fn parameters(query: Option<&str>) -> Result<(Option<u64>, Until), String> {
    let Some(query) = query.filter(|query| !query.is_empty()) else {
        return Ok((None, Until::Ended));
    };
    let (mut seconds, mut until) = (None, None);
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let given = match name {
            SECONDS => &mut seconds,
            UNTIL => &mut until,
            _ => {
                return Err(format!(
                    "the route of waits takes two parameters, `{SECONDS}` and `{UNTIL}`, and no other"
                ));
            }
        };
        if given.replace(value).is_some() {
            return Err(format!("the parameter `{name}` is given twice"));
        }
    }
    let until = match until {
        None => Until::Ended,
        Some(value) => Until::named(value)
            .ok_or_else(|| format!("`{UNTIL}` is `ended` or `asked`, not `{value}`"))?,
    };
    let Some(value) = seconds else {
        return Ok((None, until));
    };
    let length = (value.bytes().all(|byte| byte.is_ascii_digit()) && !value.is_empty())
        .then(|| value.parse::<u64>().ok())
        .flatten()
        .filter(|length| *length <= LONGEST);
    length.map(|length| (Some(length), until)).ok_or_else(|| {
        format!("`{SECONDS}` is a whole number of seconds from 0 to {LONGEST}, not `{value}`")
    })
}

/// What a wait for a change names: `until=changed`, with `joined`, how many messages had joined
/// the task when its waiter last read it, and `position`, the position it read then; `seconds` as
/// any wait's.
const CHANGED: &str = "changed";

/// Returns what a wait for a change that `query` gives waits past: how many messages joined, the
/// position seen, and its length, none where it gives no `seconds`; none where `query` names no
/// `until=changed`, a wait [`parameters`] reads.
///
/// # Errors
///
/// What the reader says of such a query that names another parameter, names one twice, lacks
/// `joined` or `position`, or gives one that is no count or no position.
pub(crate) fn changed(
    query: Option<&str>,
) -> Result<Option<(usize, Position, Option<u64>)>, String> {
    let Some(query) = query else {
        return Ok(None);
    };
    let pairs: Vec<(&str, &str)> = (query.split('&'))
        .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
        .collect();
    if !pairs.contains(&(UNTIL, CHANGED)) {
        return Ok(None);
    }
    let (mut until, mut seconds, mut joined, mut position) = (None, None, None, None);
    for (name, value) in pairs {
        let given = match name {
            SECONDS => &mut seconds,
            JOINED => &mut joined,
            POSITION => &mut position,
            UNTIL => &mut until,
            _ => {
                return Err(format!(
                    "a wait `until=changed` takes `{SECONDS}`, `{JOINED}` and `{POSITION}`, and no other"
                ));
            }
        };
        if given.replace(value).is_some() {
            return Err(format!("the parameter `{name}` is given twice"));
        }
    }
    let joined = (joined.and_then(|value| value.parse::<usize>().ok())).ok_or_else(|| {
        format!("a wait `until=changed` names `{JOINED}`, how many messages had joined the task when it was last read, a whole number")
    })?;
    let position = (position.and_then(|value| {
        Position::ALL
            .iter()
            .copied()
            .find(|known| serde_json::to_value(known).is_ok_and(|word| word == value))
    }))
    .ok_or_else(|| {
        format!("a wait `until=changed` names `{POSITION}`, the position the task was last read in")
    })?;
    let (length, _) = parameters(seconds.map(|value| format!("{SECONDS}={value}")).as_deref())?;
    Ok(Some((joined, position, length)))
}

/// The parameter of how many messages had joined the task its waiter last read.
const JOINED: &str = "joined";

/// The parameter of the position its waiter last read it in.
const POSITION: &str = "position";

#[cfg(test)]
mod tests {
    use super::{changed, parameters};
    use wire::{Position, Until};

    /// The length a query gives, as the route reads it.
    fn seconds(query: Option<&str>) -> Result<Option<u64>, String> {
        parameters(query).map(|(seconds, _)| seconds)
    }

    /// A wait's length is its `seconds`, 0 among them, or none where the query gives none.
    ///
    /// Scenario: queries: none; empty; `seconds=0`; `seconds=60`; `seconds=300`; `seconds=301`;
    /// `seconds=` with no value; `seconds=-1`; `seconds=1.5`; `seconds` twice; another parameter;
    /// and `seconds` past the largest whole number.
    ///
    /// Expected behavior:
    /// - none and the empty query give none;
    /// - 0, 60 and 300 give themselves, 0 never taken as none;
    /// - every other is refused, naming `seconds`.
    #[test]
    fn a_wait_s_length_is_its_seconds_0_among_them_or_none_where_none_is_given() {
        let given = [
            None,
            Some(""),
            Some("seconds=0"),
            Some("seconds=60"),
            Some("seconds=300"),
        ]
        .map(seconds);
        let refused = [
            "seconds=301",
            "seconds=",
            "seconds=-1",
            "seconds=1.5",
            "seconds=5&seconds=6",
            "deadline=5",
            "seconds=99999999999999999999",
        ]
        .map(|query| seconds(Some(query)));

        assert_eq!(
            given,
            [Ok(None), Ok(None), Ok(Some(0)), Ok(Some(60)), Ok(Some(300))]
        );
        for said in refused {
            assert!(
                said.as_ref().is_err_and(|said| said.contains("`seconds`")),
                "{said:?}"
            );
        }
    }

    /// What a wait waits for is its `until`, `ended` where the query gives none, beside its length.
    ///
    /// Scenario: queries: none; `until=ended`; `until=asked`; `seconds=30&until=asked`;
    /// `until=asked&seconds=30`; `until=` with no value; `until=soon`; `until` twice.
    ///
    /// Expected behavior:
    /// - none, `ended` and `asked` give the end, the end and `asked`, each with no length;
    /// - both orders give 30 seconds until asked;
    /// - every other is refused, naming `until`.
    #[test]
    fn a_wait_waits_for_its_until_the_end_where_none_is_given() {
        let given = [
            None,
            Some("until=ended"),
            Some("until=asked"),
            Some("seconds=30&until=asked"),
            Some("until=asked&seconds=30"),
        ]
        .map(parameters);
        let refused = ["until=", "until=soon", "until=asked&until=ended"]
            .map(|query| parameters(Some(query)));

        assert_eq!(
            given,
            [
                Ok((None, Until::Ended)),
                Ok((None, Until::Ended)),
                Ok((None, Until::Asked)),
                Ok((Some(30), Until::Asked)),
                Ok((Some(30), Until::Asked)),
            ]
        );
        for said in refused {
            assert!(
                said.as_ref().is_err_and(|said| said.contains("`until`")),
                "{said:?}"
            );
        }
    }
    /// A wait for a change names each of its parameters once, `until` among them, as any wait does.
    ///
    /// Scenario: `until=changed&joined=2&position=working`; the same with a second `until`,
    /// `ended` then `changed`, before it or after; and with a second `joined`.
    ///
    /// Expected behavior:
    /// - the first is a wait past two messages, seen working, with no length;
    /// - each of the others is refused, naming the parameter given twice.
    #[test]
    fn a_wait_for_a_change_names_each_parameter_once() {
        let named = "until=changed&joined=2&position=working";

        let once = changed(Some(named));
        let twice = [
            (format!("{named}&until=ended"), "`until`"),
            (format!("until=ended&{named}"), "`until`"),
            (format!("{named}&until=changed"), "`until`"),
            (format!("{named}&joined=3"), "`joined`"),
        ]
        .map(|(query, parameter)| (changed(Some(&query)), parameter));

        assert_eq!(once, Ok(Some((2, Position::Working, None))));
        for (said, parameter) in twice {
            assert!(
                (said.as_ref().err())
                    .is_some_and(|said| said.contains(parameter) && said.contains("twice")),
                "{parameter}: {said:?}"
            );
        }
    }
}
