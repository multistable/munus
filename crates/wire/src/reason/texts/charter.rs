// SPDX-License-Identifier: Apache-2.0
//! The texts of the plane's reasons about what the charter holds: a role that does not admit the
//! principal (`not_eligible`), a role it does not declare (`undeclared`), and a principal with no
//! power to make the act (`no_power`); and a `rule` of a role the server's settings declare
//! (`chartered`). Each fix gives the act up and tells the person who runs munus what the charter
//! needs: an agent never declares a role, and never makes an act again under a name the plane
//! lists as nearest.

/// The usual causes of `not_eligible`.
pub(super) const NOT_ELIGIBLE: &str = "The role's eligibility leaves the principal out. The first start in an empty charter declares its role for its own principal alone, so a second session's start at that role is refused until the space's owner opens the role to every principal, or offers the principal a seat; a role declared for named principals admits those alone. Or the role's seats are not keyed, as a role declared without `--scope key`, while a start takes the keyed seat `<role>/<key>` (§3.1).";

/// What to do about `not_eligible`.
pub(super) const NOT_ELIGIBLE_FIX: &str = "Give the act up, and tell the person who runs munus; the space's owner names everyone, an implicit declarer included, in `charter.roles` or `munus rule <role> --data <data> --eligible <admitted> --eligible <principal> --scope key`, or states `any` with `--scope key`.";

/// The message of `undeclared`.
pub(super) const UNDECLARED_MESSAGE: &str =
    "The act names a role, or a seat of one, that the space does not declare.";

/// The usual causes of `undeclared`.
pub(super) const UNDECLARED: &str = "A `take` or an `assign` names a seat of a role the charter does not declare, as a start whose `--role` names another role than the one the space holds; a `send`, an `ask` or an addition to an ask names a seat of such a role, or a bare name; or a `rule`'s limit names a line that is not one of §6.7. The name may be mistyped: the refusal's `nearest`, a list beside the keys it declares, names the declared names nearest it, nearest first, and is empty where none is near.";

/// What to do about `undeclared`.
pub(super) const UNDECLARED_FIX: &str = "Give the act up, and tell the person who runs munus the role; the space's owner declares it in `charter.roles` or with `munus rule <role> --data <data> --eligible any --scope key`. Never act again under a name `nearest` lists.";

/// The usual causes of `no_power`.
pub(super) const NO_POWER: &str = "Only the scope's owner, or the role's declarer, makes a `rule`, a `revoke` or an `assign` of that role, and only the owner sets a rule's limits; only a witness the gate names, or the owner where it names none, approves a gated act; and a cost needs power over its meter. The principal is none of these. A `rule` made as `owner` by another principal than the space's owner is refused `not_holder` first.";

/// What to do about `no_power`.
pub(super) const NO_POWER_FIX: &str = "Give the act up, and tell the person who runs munus that this principal has no power to make it; the space's owner, or whoever the charter gives that power, makes it.";

/// What `chartered` says.
pub(super) const CHARTERED_MESSAGE: &str =
    "The role is declared by the server's settings, `charter.roles`, which alone change it.";

/// The usual causes of `chartered`.
pub(super) const CHARTERED: &str = "The server applies the roles of its settings' `charter.roles` at each start, as the space's owner, before it listens, and refuses every `rule` that names one of them that the plane would admit, whoever makes it, so that the settings stay the role's one writer, while every server on the store runs them, and a start never undoes a change made since. The act is a `rule` of such a role.";

/// What to do about `chartered`.
pub(super) const CHARTERED_FIX: &str = "Give the act up, and tell the person who runs munus the change the role needs: they change it in `charter.roles` of the server's settings and start the server again, which applies it before it listens.";

/// What `limit_chartered` says.
pub(super) const LIMIT_CHARTERED_MESSAGE: &str =
    "The line of §6.7 is set by the server's settings, `charter.limits`, which alone change it.";

/// The usual causes of `limit_chartered`.
pub(super) const LIMIT_CHARTERED: &str = "The server applies the lines of its settings' `charter.limits` at each start, as the space's owner, before it listens, and refuses every `rule` that sets one of them that the plane would admit, whoever makes it, so that the settings stay the line's one writer, while every server on the store runs them, and a start never undoes a change made since. The act is a `rule` that sets such a line; a line the settings leave out is set by hand.";

/// What to do about `limit_chartered`.
pub(super) const LIMIT_CHARTERED_FIX: &str = "Give the act up, and tell the person who runs munus the value the line needs: they change it in `charter.limits` of the server's settings and start the server again, which applies it before it listens.";

/// The message of `superseded`.
pub(super) const SUPERSEDED_MESSAGE: &str =
    "The take presents an incarnation of its registration that a new start has replaced.";

/// The usual causes of `superseded`.
pub(super) const SUPERSEDED: &str = "A take of its seat by a principal's runtime presents an incarnation of its registration that a new start has since replaced: the new start fenced every runtime of that incarnation, this one among them, and a fenced runtime must not come back under the live incarnation (§3.3, the same principal supersedes itself).";

/// What to do about `superseded`: the replaced runtime stops for good, and nothing in it leads it
/// back under the live incarnation.
pub(super) const SUPERSEDED_FIX: &str = "Give the act up, and tell the person who runs munus that a new start replaced this runtime: it is fenced and must stop. Make no other act under this registration, whatever incarnation it reads.";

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
    /// - `undeclared`'s quotes the whole line that admits a fleet's starts, `munus rule <role>
    ///   --data <data> --eligible any --scope key`: a role whose seats are not keyed still refuses
    ///   a start, and a line with no `--data` is refused `missing_option`;
    /// - `not_eligible`'s quotes the whole line that names everyone the role admits and the
    ///   principal, `munus rule <role> --data <data> --eligible <admitted> --eligible <principal>
    ///   --scope key`, an implicit declarer named among them, and states `any` only after it, with
    ///   `--scope key`, without which a start is still refused, never quoting `--eligible any`;
    /// - each names `charter.roles` before its line, where a server's settings declare roles and a
    ///   `rule` of one is refused `chartered`;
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
        assert!(
            Reason::Undeclared
                .fix()
                .contains("`munus rule <role> --data <data> --eligible any --scope key`"),
            "{}",
            Reason::Undeclared.fix()
        );
        let fix = Reason::NotEligible.fix();
        let named = fix.find(
            "`munus rule <role> --data <data> --eligible <admitted> --eligible <principal> --scope key`",
        );
        let opened = fix.find("states `any` with `--scope key`");
        assert!(
            matches!((named, opened), (Some(named), Some(opened)) if named < opened),
            "{fix}"
        );
        assert!(fix.contains("an implicit declarer included"), "{fix}");
        assert!(!fix.contains("--eligible any"), "{fix}");
        for reason in [Reason::NotEligible, Reason::Undeclared] {
            let fix = reason.fix();
            let charter = fix.find("`charter.roles`").unwrap_or(usize::MAX);
            let line = fix.find("`munus rule <role>").unwrap_or(usize::MAX);
            assert!(charter < line && line < usize::MAX, "{reason:?}: {fix}");
        }
        assert!(
            Reason::Undeclared
                .fix()
                .contains("Never act again under a name `nearest` lists."),
            "{}",
            Reason::Undeclared.fix()
        );
    }

    /// `superseded`'s fix never leads the replaced runtime back: it gives the act up, tells the
    /// person who runs munus, and names no command and no incarnation to present, since a
    /// fenced runtime must not come back under the live incarnation (§3.3).
    ///
    /// Scenario: the fix of `superseded`.
    ///
    /// Expected behavior:
    /// - it begins `Give the act up, and tell the person who runs munus`, and says the runtime
    ///   must stop;
    /// - it quotes no command, and never says to read or present an incarnation, nor to register.
    #[test]
    fn superseded_s_fix_never_leads_the_replaced_runtime_back() {
        let fix = Reason::Superseded.fix();

        assert!(
            fix.starts_with("Give the act up, and tell the person who runs munus"),
            "{fix}"
        );
        assert!(fix.contains("must stop"), "{fix}");
        for way_back in [
            "`",
            "munus register",
            "munus read",
            "present",
            "--incarnation",
        ] {
            assert!(!fix.contains(way_back), "{way_back}: {fix}");
        }
    }
}
