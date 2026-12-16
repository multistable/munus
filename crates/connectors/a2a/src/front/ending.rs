// SPDX-License-Identifier: Apache-2.0
//! What no wait mends at the agent, which ends the front: an address refused by the policy, a
//! credential file that cannot be read, or the agent refusing its credential twice.

use super::Fronted;

/// Returns the refusal that ends the front for `failed`, where no wait mends it: an address of the
/// agent's that the policy refuses, which a new `--allow` and a new start would; a credential file
/// that cannot be read; or the agent's refusal of its credential, 401 or 403, a second time in a
/// row, the file read again between. `refused` says whether the last was such a refusal.
pub(super) fn unmendable(
    failed: &crate::Failed,
    refused: &mut bool,
    front: &Fronted,
) -> Option<Box<wire::Refusal>> {
    let unfit = |why: &str, named: &str| super::start::unfit(why, named);
    let file = front.start.agent_token.to_string_lossy().into_owned();
    match failed {
        crate::Failed::Unreached(
            egress::Unanswered::Forbidden(address) | egress::Unanswered::Unencrypted(address),
        ) => Some(unfit("address", &address.to_string())),
        crate::Failed::Uncredentialed => Some(unfit("credential", &file)),
        crate::Failed::Refused {
            status: 401 | 403, ..
        } if *refused => Some(unfit("credential", &file)),
        crate::Failed::Refused {
            status: 401 | 403, ..
        } => {
            *refused = true;
            None
        }
        crate::Failed::Unreached(_)
        | crate::Failed::Refused { .. }
        | crate::Failed::Rejected { .. }
        | crate::Failed::NotTheShape(_) => {
            *refused = false;
            None
        }
    }
}
