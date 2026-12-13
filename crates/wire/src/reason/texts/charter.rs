// SPDX-License-Identifier: Apache-2.0
//! The texts of the plane's reasons about what the charter holds: a role that does not admit the
//! principal (`not_eligible`), a role it does not declare (`undeclared`), and a principal with no
//! power to make the act (`no_power`). Each fix gives the act up and tells the person who runs
//! munus what the charter needs: an agent never declares a role, and never makes an act again
//! under a name the plane lists as nearest.

/// The usual causes of `not_eligible`.
pub(super) const NOT_ELIGIBLE: &str = "The role's eligibility leaves the principal out. The first start in an empty charter declares its role for its own principal alone, so a second session's start at that role is refused until the space's owner opens the role to every principal, or offers the principal a seat; a role declared for named principals admits those alone. Or the role's seats are not keyed, as a role declared without `--scope key`, while a start takes the keyed seat `<role>/<key>` (§3.1).";

/// What to do about `not_eligible`.
pub(super) const NOT_ELIGIBLE_FIX: &str = "Give the act up, and tell the person who runs munus that the role does not admit this principal; the space's owner opens it with `munus rule <role> --data <data> --eligible any --scope key`.";

/// The usual causes of `undeclared`.
pub(super) const UNDECLARED: &str = "A `take` or an `assign` names a seat of a role the charter does not declare, as a start whose `--role` names another role than the one the space holds; a `send`, an `ask` or an addition to an ask names a seat of such a role, or a bare name; or a `rule`'s limits name a role that is not declared. The name may be mistyped: the refusal's `nearest`, a list beside the keys it declares, names the declared names nearest it, nearest first, and is empty where none is near.";

/// What to do about `undeclared`.
pub(super) const UNDECLARED_FIX: &str = "Give the act up, and tell the person who runs munus the role it names; the space's owner declares it with `munus rule <role> --data <data> --eligible any --scope key`. Never act again under a name `nearest` lists.";

/// The usual causes of `no_power`.
pub(super) const NO_POWER: &str = "Only the scope's owner, or the role's declarer, makes a `rule`, a `revoke` or an `assign` of that role, and only the owner sets a rule's limits; only a witness the gate names, or the owner where it names none, approves a gated act; and a cost needs power over its meter. The principal is none of these. A `rule` made as `owner` by another principal than the space's owner is refused `not_holder` first.";

/// What to do about `no_power`.
pub(super) const NO_POWER_FIX: &str = "Give the act up, and tell the person who runs munus that this principal has no power to make it; the space's owner, or whoever the charter gives that power, makes it.";

/// The message of `superseded`.
pub(super) const SUPERSEDED_MESSAGE: &str =
    "The take presents an incarnation of its registration that a new start has replaced.";

/// The usual causes of `superseded`.
pub(super) const SUPERSEDED: &str = "A runtime's take of its seat presents the incarnation it held, as a replica joining the live registration does, and a take that presented none has since started the registration anew: that new start fenced every runtime of the incarnation it replaced, this one among them (§3.3, the same principal supersedes itself).";

/// What to do about `superseded`.
pub(super) const SUPERSEDED_FIX: &str = "Stop this runtime: it was replaced, and must not come back under the live incarnation. A replica that shares the registration reads its incarnation from it with `munus read`, and presents it: `munus register --incarnation <incarnation>`.";

#[cfg(test)]
mod tests {
    use crate::Reason;

    /// The fix of each reason about the charter gives the act up and tells the person who runs
    /// munus, and never has an agent declare a role or make the act again under a listed name: an
    /// agent never declares a role, and a name `nearest` lists is a guess.
    ///
    /// Scenario: the fixes of `not_eligible`, `undeclared` and `no_power`.
    ///
    /// Expected behavior:
    /// - each begins `Give the act up, and tell the person who runs munus`;
    /// - each quotes `munus rule` only as what the space's owner does, after the person is told;
    /// - `not_eligible`'s and `undeclared`'s quote the whole line that admits a fleet's starts,
    ///   `munus rule <role> --data <data> --eligible any --scope key`: a role whose seats are not
    ///   keyed still refuses a start, and a line with no `--data` is refused `missing_option`;
    /// - `undeclared`'s says never to act again under a name that `nearest` lists.
    #[test]
    fn each_charter_reason_s_fix_gives_the_act_up_and_tells_the_person() {
        for reason in [Reason::NotEligible, Reason::Undeclared, Reason::NoPower] {
            let fix = reason.fix();
            assert!(
                fix.starts_with("Give the act up, and tell the person who runs munus"),
                "{reason:?}: {fix}"
            );
            let told = fix.find("tell the person").unwrap_or(usize::MAX);
            let declared = fix.find("munus rule").unwrap_or(usize::MAX);
            assert!(
                declared == usize::MAX || (told < declared && fix.contains("the space's owner")),
                "{reason:?}: {fix}"
            );
        }
        for reason in [Reason::NotEligible, Reason::Undeclared] {
            assert!(
                reason
                    .fix()
                    .contains("`munus rule <role> --data <data> --eligible any --scope key`"),
                "{reason:?}: {}",
                reason.fix()
            );
        }
        assert!(
            Reason::Undeclared
                .fix()
                .contains("Never act again under a name `nearest` lists."),
            "{}",
            Reason::Undeclared.fix()
        );
    }
}
