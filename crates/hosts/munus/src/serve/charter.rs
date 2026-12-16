// SPDX-License-Identifier: Apache-2.0
//! The start's charter, the roles its settings declare, made to stand by the machine before the
//! server listens ([`applied`]), and what came of it said in the log's words: each role a `rule`
//! of the start declared or amended, `charter.applied`, and each role the store holds that the
//! charter leaves out, `charter.extra`; or the start refused, `charter_refused`, whatever kept a
//! role from standing, the plane's refusal or the machine's failure, so that a charter's failure is
//! never told as the store's. The machine holds each role as the settings say it, not as its
//! `rule` says it. The lines of §6.7 the settings set, `charter.limits`, follow the roles, in the
//! same words with the key `limit` in place of `role`, and a line that cannot stand refuses the
//! start `limit_refused`.

use cli::serve::settings::{Charter, Eligible};
use cli::serve::{Applied, Change, Event, Limit, LimitApplied};
use cli::{Error, Uncharted, Unlimited};
use machine::Machine;
use machine::speak::{self, Admits, Charted, Extra, Limited, Line, Said};
use store::Anchor;
use tokio::runtime::Runtime;
use wire::Text;

use super::loops::Kept;

/// Makes each role of `charter` stand in the space `machine` serves, on `runtime`, and returns the
/// events the log tells of it; none where the charter declares no role, which reads nothing.
///
/// # Errors
///
/// [`Error::Charter`] where a role could not be made to stand, as the machine says, or the machine
/// failed, which is the first role's; [`Error::Wire`] where a role's field is no text of the
/// wire's, which the settings' check never leaves.
pub(super) fn applied<S: Kept, A: Anchor + Send + Sync + 'static>(
    runtime: &Runtime,
    machine: &Machine<S, A>,
    charter: &Charter,
) -> Result<Vec<Event>, Error> {
    let mut events = roles(runtime, machine, charter)?;
    events.extend(limits(runtime, machine, charter)?);
    Ok(events)
}

/// Makes each role of `charter` stand, as [`applied`] says; none where it declares none.
fn roles<S: Kept, A: Anchor + Send + Sync + 'static>(
    runtime: &Runtime,
    machine: &Machine<S, A>,
    charter: &Charter,
) -> Result<Vec<Event>, Error> {
    let Some(first) = charter.roles().first() else {
        return Ok(Vec::new());
    };
    let rules = charter.rules()?;
    let said = said(charter)?;
    let came = runtime.block_on(machine.chartered(&charter.digest(), &said, &rules));
    match came {
        Err(failed) => Err(Error::Charter(Uncharted {
            role: first.name.clone(),
            cause: speak::failure(&failed),
        })),
        Ok(Charted::Refused { role, cause }) => Err(Error::Charter(Uncharted {
            role: role.as_str().to_owned(),
            cause: cause.as_str().to_owned(),
        })),
        Ok(Charted::Stood { changed, extra }) => Ok((changed.into_iter())
            .map(|changed| {
                Event::CharterApplied(Applied {
                    role: changed.role.as_str().to_owned(),
                    change: change(changed.change),
                    id: changed.id.as_str().to_owned(),
                })
            })
            .chain(
                extra
                    .iter()
                    .map(|role| Event::CharterExtra(role.as_str().to_owned())),
            )
            .collect()),
    }
}

/// Makes each line of §6.7 that `charter` sets stand, after its roles, as [`applied`] says, and
/// names each line the store holds that it leaves out, every line held where it sets none; where
/// those cannot be read, it says so in a line of its own, and the start goes on: a line it sets
/// that cannot stand alone refuses the start, naming that line.
// jscpd:ignore-start: a charter's lines are made to stand as its roles are, in their words
fn limits<S: Kept, A: Anchor + Send + Sync + 'static>(
    runtime: &Runtime,
    machine: &Machine<S, A>,
    charter: &Charter,
) -> Result<Vec<Event>, Error> {
    // jscpd:ignore-end
    let first = charter.limits().first().map(|(line, _)| line.as_str());
    let rules = charter.limit_rules()?;
    let said = (charter.limits().iter())
        .map(|(line, value)| {
            Ok(Line {
                name: Text::new(line)?,
                value: Text::new(value)?,
            })
        })
        .collect::<Result<Vec<Line>, wire::Error>>()
        .map_err(Error::Wire)?;
    let came = runtime.block_on(machine.limited(&charter.digest(), &said, &rules));
    let unlimited = |line: &str, cause: String| {
        Error::Limit(Unlimited {
            line: line.to_owned(),
            cause,
        })
    };
    match came {
        Err(failed) => match first {
            Some(first) => Err(unlimited(first, speak::failure(&failed))),
            None => Ok(vec![Event::LimitsUnread(speak::failure(&failed))]),
        },
        Ok(Limited::Refused { line, cause }) => {
            Err(unlimited(line.as_str(), cause.as_str().to_owned()))
        }
        Ok(Limited::Stood { changed, extra }) => Ok((changed.into_iter())
            .map(|changed| {
                Event::LimitApplied(LimitApplied {
                    limit: limit(&changed.line),
                    change: change(changed.change),
                    id: changed.id.as_str().to_owned(),
                })
            })
            .chain(match extra {
                Extra::Named(lines) => lines
                    .iter()
                    .map(|line| Event::LimitExtra(limit(line)))
                    .collect(),
                Extra::Unread(cause) => vec![Event::LimitsUnread(cause.as_str().to_owned())],
            })
            .collect()),
    }
}

/// Returns what a start's `rule` did, as the log says it.
const fn change(change: speak::Change) -> Change {
    match change {
        speak::Change::Declared => Change::Declared,
        speak::Change::Amended => Change::Amended,
    }
}

/// Returns `line` as the log says it.
fn limit(line: &Line) -> Limit {
    Limit {
        line: line.name.as_str().to_owned(),
        value: line.value.as_str().to_owned(),
    }
}

/// Returns each role of `charter` as its settings say it is to stand, in its order.
///
/// # Errors
///
/// [`Error::Wire`] where a field is no text of the wire's.
fn said(charter: &Charter) -> Result<Vec<Said>, Error> {
    (charter.roles().iter())
        .map(|role| {
            Ok(Said {
                role: Text::new(&role.name)?,
                keys: role.scope == "key",
                matching: Text::new(&role.matching)?,
                eligible: match &role.eligible {
                    Eligible::Any => Admits::Any,
                    Eligible::Principals(principals) => Admits::Principals(
                        (principals.iter())
                            .map(|principal| Text::new(principal))
                            .collect::<Result<_, _>>()?,
                    ),
                },
            })
        })
        .collect::<Result<_, wire::Error>>()
        .map_err(Error::Wire)
}
