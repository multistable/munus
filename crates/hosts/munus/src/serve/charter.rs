// SPDX-License-Identifier: Apache-2.0
//! The start's charter, the roles its settings declare, made to stand by the machine before the
//! server listens ([`applied`]), and what came of it said in the log's words: each role a `rule`
//! of the start declared or amended, `charter.applied`, and each role the store holds that the
//! charter leaves out, `charter.extra`; or the start refused, `charter_refused`.

use cli::serve::settings::Charter;
use cli::serve::{Applied, Change, Event};
use cli::{Error, Uncharted};
use machine::speak::{self, Charted};
use machine::{Failed, Machine};
use store::Anchor;
use tokio::runtime::Runtime;

use super::loops::Kept;

/// Makes each role of `charter` stand in the space `machine` serves, on `runtime`, and returns the
/// events the log tells of it; none where the charter declares no role, which reads nothing.
///
/// # Errors
///
/// [`Error::Charter`] where a role could not be made to stand, as the machine says; and what
/// `failed` makes of the machine's failure.
pub(super) fn applied<S: Kept, A: Anchor + Send + Sync + 'static>(
    runtime: &Runtime,
    machine: &Machine<S, A>,
    charter: &Charter,
    failed: impl Fn(Failed) -> Error,
) -> Result<Vec<Event>, Error> {
    if charter.is_empty() {
        return Ok(Vec::new());
    }
    let rules = charter.rules()?;
    let came = runtime.block_on(machine.chartered(&charter.digest(), &rules));
    match came.map_err(failed)? {
        Charted::Refused { role, cause } => Err(Error::Charter(Uncharted {
            role: role.as_str().to_owned(),
            cause: cause.as_str().to_owned(),
        })),
        Charted::Stood { changed, extra } => Ok((changed.into_iter())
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
