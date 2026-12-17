// SPDX-License-Identifier: Apache-2.0
//! What no wait mends at the agent, which ends the front: an address refused by the policy, a
//! credential file that cannot be read, or the agent refusing its credential twice.

use crate::{Credential, Failed};

/// Returns the refusal that ends the front for `failed`, where no wait mends it: an address of the
/// agent's that the policy refuses, which a new `--allow` and a new start would; a credential file
/// that cannot be read; or the agent's refusal of its credential a second time in a row, the file
/// read again between. `refused` says whether the last was such a refusal; `file`
/// is the credential's file, or `--agent-token` where the line named none, which the refusal
/// names.
pub(super) fn unmendable(
    failed: &Failed,
    refused: &mut bool,
    file: &str,
) -> Option<Box<wire::Refusal>> {
    let unfit = |why: &str, named: &str| super::start::unfit(why, named);
    match failed {
        Failed::Barred(address) => Some(unfit("address", &address.to_string())),
        Failed::Credential(Credential::Unread) => Some(unfit("credential", file)),
        Failed::Credential(Credential::Refused) if *refused => Some(unfit("credential", file)),
        Failed::Credential(Credential::Refused) => {
            *refused = true;
            None
        }
        Failed::Unknown | Failed::ForGood(_) | Failed::Away(_) => {
            *refused = false;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::unmendable;
    use crate::{Away, Credential, Failed, Named};

    /// The agent's refusal of its credential ends the front only the second time in a row, the
    /// file read again between; another answer between starts the count again.
    ///
    /// Scenario: the agent refuses its credential, then again; then refuses it, answers a 500, and
    /// refuses it.
    ///
    /// Expected behavior:
    /// - the first refusal ends nothing, the second ends the front, `agent_unfit`, `credential`;
    /// - after the 500, the next refusal ends nothing.
    #[test]
    fn a_refused_credential_ends_the_front_the_second_time_alone() {
        let refused = Failed::Credential(Credential::Refused);
        let other = Failed::Away(Away::Said(Named::Status(500)));
        let mut twice = false;
        let first = unmendable(&refused, &mut twice, "token");
        let second = unmendable(&refused, &mut twice, "token");
        let mut between = false;
        let _once = unmendable(&refused, &mut between, "token");
        let _other = unmendable(&other, &mut between, "token");
        let after = unmendable(&refused, &mut between, "token");

        assert!(first.is_none());
        let ended = second.expect("a second refusal ends the front");
        assert_eq!(ended.details()["why"], "credential");
        assert!(after.is_none());
    }
}
