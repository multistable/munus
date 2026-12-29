// SPDX-License-Identifier: Apache-2.0
//! The kit's steps at a door through the machine (§8.4): a door and a card, heard as signals
//! through the machine's own signal path; a door's reply to a hand, taken through the machine's
//! reply; and a door's answer to a wake's call, its `ok` taken through the machine's `woke`, any
//! other answer deciding nothing (rule 7). Each is spelled by the replayer's own `door` and
//! observed by its own `observe`, and what the machine decided is folded into the driver's state by
//! the kernel's own `heard` and `replied`. A call that could not be made (`unsent`) is no step this
//! driver takes.

use kernel::doors::open::{Describe, Open};
use kernel::ledger;
use kernel::shape::ledger::Name;
use kernel::shape::parties::Principal;
use replay::driver::{Built, Fault, Observation};
use replay::kernel::{door, observe};
use serde_json::{Map, Value};

use super::{Space, answered, stopped};

/// Takes the step `at`, one of `door`, `card` and `reply`.
pub fn step(
    mut space: Space,
    at: &str,
    input: &Map<String, Value>,
) -> Result<Built<(Space, Observation)>, Fault> {
    let acting = Principal(Name(
        input
            .get("by")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    ));
    let heard = match at {
        "door" => match door::opening(input) {
            Ok(opening) => answered(space.machine.signal::<Open>(&acting, &opening)),
            Err(what) => return Ok(Built::NotBuilt(format!("door: {what}"))),
        },
        "card" => match door::carding(input) {
            Ok(carding) => answered(space.machine.signal::<Describe>(&acting, &carding)),
            Err(what) => return Ok(Built::NotBuilt(format!("card: {what}"))),
        },
        _ if input.contains_key("wake") => {
            let woke = match door::waking(input, &space.folded.state) {
                Ok(Some(woke)) => woke,
                Ok(None) => return Ok(Built::Answered((space, observe::nothing()))),
                Err(what) => return Ok(Built::NotBuilt(format!("reply: {what}"))),
            };
            let replied = match answered(space.machine.woke(&woke)) {
                Ok(replied) => replied,
                Err(failed) => return stopped("reply", failed),
            };
            let observed = observe::replied(&replied, &space.folded.state)?;
            space.folded.state = ledger::replied(space.folded.state, &replied);
            return Ok(Built::Answered((space, observed)));
        }
        _ => {
            let replying = match door::replying(input, &space.folded.state) {
                Ok(replying) => replying,
                Err(what) => return Ok(Built::NotBuilt(format!("reply: {what}"))),
            };
            let replied = match answered(space.machine.reply(&replying)) {
                Ok(replied) => replied,
                Err(failed) => return stopped("reply", failed),
            };
            let observed = observe::replied(&replied, &space.folded.state)?;
            space.folded.state = ledger::replied(space.folded.state, &replied);
            return Ok(Built::Answered((space, observed)));
        }
    };
    let heard = match heard {
        Ok(heard) => heard,
        Err(failed) => return stopped(at, failed),
    };
    let observed = observe::heard(&heard)?;
    space.folded.state = ledger::heard(space.folded.state, &heard);
    Ok(Built::Answered((space, observed)))
}
