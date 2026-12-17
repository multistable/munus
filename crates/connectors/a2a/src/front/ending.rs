// SPDX-License-Identifier: Apache-2.0
//! What no wait mends at the agent, which ends the front: an address refused by the policy, a
//! credential file that cannot be read, or the agent refusing its credential twice.

/// Returns the refusal that ends the front for `failed`, where no wait mends it: an address of the
/// agent's that the policy refuses, which a new `--allow` and a new start would; a credential file
/// that cannot be read; or the agent's refusal of its credential, 401 or 403, a second time in a
/// row, the file read again between. `refused` says whether the last was such a refusal; `file`
/// is the credential's file, or `--agent-token` where the line named none, which the refusal
/// names.
pub(super) fn unmendable(
    failed: &crate::Failed,
    refused: &mut bool,
    file: &str,
) -> Option<Box<wire::Refusal>> {
    let unfit = |why: &str, named: &str| super::start::unfit(why, named);
    match failed {
        crate::Failed::Unreached(
            egress::Unanswered::Forbidden(address) | egress::Unanswered::Unencrypted(address),
        ) => Some(unfit("address", &address.to_string())),
        crate::Failed::Uncredentialed => Some(unfit("credential", file)),
        crate::Failed::Refused {
            status: 401 | 403, ..
        } if *refused => Some(unfit("credential", file)),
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

#[cfg(test)]
mod tests {
    use super::unmendable;

    /// The agent's refusal of its credential ends the front only the second time in a row, the
    /// file read again between; another answer between starts the count again.
    ///
    /// Scenario: the agent answers 401, then 401 again; then 401, a 500, and 401.
    ///
    /// Expected behavior:
    /// - the first 401 ends nothing, the second ends the front, `agent_unfit`, `credential`;
    /// - after the 500, the next 401 ends nothing.
    #[test]
    fn a_refused_credential_ends_the_front_the_second_time_alone() {
        let refused = |status: u16| crate::Failed::Refused {
            status,
            said: String::new(),
        };
        let mut twice = false;
        let first = unmendable(&refused(401), &mut twice, "token");
        let second = unmendable(&refused(401), &mut twice, "token");
        let mut between = false;
        let _once = unmendable(&refused(401), &mut between, "token");
        let _other = unmendable(&refused(500), &mut between, "token");
        let after = unmendable(&refused(401), &mut between, "token");

        assert!(first.is_none());
        let ended = second.expect("a second refusal ends the front");
        assert_eq!(ended.details()["why"], "credential");
        assert!(after.is_none());
    }
}
