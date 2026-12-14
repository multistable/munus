// SPDX-License-Identifier: Apache-2.0
//! The start's charter, the roles its settings declare, made to stand by the machine before the
//! server listens ([`applied`]), and what came of it said in the log's words: each role a `rule`
//! of the start declared or amended, `charter.applied`, and each role the store holds that the
//! charter leaves out, `charter.extra`; or the start refused, `charter_refused`, whatever kept a
//! role from standing, the plane's refusal or the machine's failure, so that a charter's failure is
//! never told as the store's. The machine holds each role as the settings say it, not as its
//! `rule` says it.

use cli::serve::settings::{Charter, Eligible};
use cli::serve::{Applied, Change, Event};
use cli::{Error, Uncharted};
use machine::speak::{self, Admits, Charted, Said};
use machine::{Failed, Machine};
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
    let Some(first) = charter.roles().first() else {
        return Ok(Vec::new());
    };
    let rules = charter.rules()?;
    let said = said(charter)?;
    let came = runtime.block_on(machine.chartered(&charter.digest(), &said, &rules));
    match came {
        Err(failed) => Err(Error::Charter(Uncharted {
            role: first.name.clone(),
            cause: cause(&failed),
        })),
        Ok(Charted::Refused { role, cause }) => Err(Error::Charter(Uncharted {
            role: role.as_str().to_owned(),
            cause: cause.as_str().to_owned(),
        })),
        Ok(Charted::Stood { changed, extra }) => Ok((changed.into_iter())
            .map(|changed| {
                Event::CharterApplied(Applied {
                    role: changed.role.as_str().to_owned(),
                    change: match changed.change {
                        speak::Change::Declared => Change::Declared,
                        speak::Change::Amended => Change::Amended,
                    },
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

/// Returns the words of what the machine failed with as it applied a charter.
fn cause(failed: &Failed) -> String {
    match failed {
        Failed::NotBuilt(words) => format!("not built: {words}"),
        Failed::Fault(words) => format!("a fault: {words}"),
        Failed::Store(error) => format!("the store failed: {error}"),
        Failed::Unsure(error) => format!("the store did not answer: {error}; start again"),
    }
}
