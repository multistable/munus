// SPDX-License-Identifier: Apache-2.0
//! The texts of the plane's reasons about what the charter holds: a role that does not admit the
//! principal (`not_eligible`), a role nobody has declared (`undeclared`), and a principal with no
//! power to make the act (`no_power`); and a `rule` of a role the server's settings declare
//! (`chartered`). Each fix tells the person who runs munus what the charter needs, and all but
//! `undeclared`'s first give the act up: where the owner has declared no role, an agent's own start
//! declares it. No fix has an agent make a `rule`, or an act again under a name the plane lists as
//! nearest.

/// The usual causes of `not_eligible`.
pub(super) const NOT_ELIGIBLE: &str = "The role's eligibility leaves the principal out. A role that a principal's own start declared admits that principal alone, so another's start at it is refused until that principal or the space's owner admits it; where the owner has declared no role, a principal that has declared none starts at a role of its own. A role declared for named principals admits those alone. Or the role's seats are not keyed, as a role declared without `--scope key`, while a start takes the keyed seat `<role>/<key>` (§3.1).";

/// What to do about `not_eligible`.
pub(super) const NOT_ELIGIBLE_FIX: &str = "Give the act up, and tell the person who runs munus; the owner names everyone, the role's declarer included, in `charter.roles` or `munus rule <role> --eligible <admitted> --eligible <principal> --scope key` (`--port`, `--data` or `--server`), or `any` with `--scope key`.";

/// The message of `undeclared`.
pub(super) const UNDECLARED_MESSAGE: &str =
    "The act names a role, or a seat of one, that the space does not declare.";

/// The usual causes of `undeclared`.
pub(super) const UNDECLARED: &str = "A `take` or an `assign` names a seat of a role that nobody has declared, as a start whose `--role` names a new role where the space's owner has declared the roles, or where the starter has declared one already; a `send`, an `ask` or an addition to an ask names a seat of such a role, as a role at which no agent has started yet, or a bare name; or a `rule`'s limit names a line that is not one of §6.7. The name may be mistyped: the refusal's `nearest`, a list beside the keys it declares, names the declared names nearest it, nearest first, and is empty where none is near.";

/// What to do about `undeclared`.
pub(super) const UNDECLARED_FIX: &str = "Where the owner declared none, a principal with none starts at it. Else tell the person who runs munus: the owner declares it, `charter.roles` or `munus rule <role> --eligible any --scope key` (`--port`, `--data` or `--server`). Never act under `nearest`.";

/// The usual causes of `no_power`.
pub(super) const NO_POWER: &str = "Only the scope's owner, or the role's declarer, makes a `rule`, a `revoke` or an `assign` of that role, a redrive of a task addressed to it among them, and only the owner sets a rule's limits; only a witness the gate names, or the owner where it names none, approves a gated act; and a cost needs power over its meter. The principal is none of these. A `rule` made as `owner` by another principal than the space's owner is refused `not_holder` first.";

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
pub(super) const LIMIT_CHARTERED_MESSAGE: &str = "The guard's line (§6.7) is set by the server's settings, `charter.limits`, which alone change it.";

/// The usual causes of `limit_chartered`.
pub(super) const LIMIT_CHARTERED: &str = "The server applies the lines of its settings' `charter.limits` at each start, as the space's owner, before it listens, and refuses every `rule` that sets one of them that the plane would admit, whoever makes it, so that the settings stay the line's one writer, while every server on the store runs them, and a start never undoes a change made since. The act is a `rule` that sets such a line; a line the settings leave out is set by hand.";

/// What to do about `limit_chartered`.
pub(super) const LIMIT_CHARTERED_FIX: &str = "Give the act up, and tell the person who runs munus the value the line needs: they change it in `charter.limits` of the server's settings and start the server again, which applies it before it listens.";

/// The message of `superseded`.
pub(super) const SUPERSEDED_MESSAGE: &str =
    "A newer start of the same registration has replaced the runtime that made the act.";

/// The usual causes of `superseded`.
pub(super) const SUPERSEDED: &str = "The same principal started again at the seat, which began a new incarnation of its registration (§3.3). That start fenced every runtime of the older incarnation, this one among them. A fenced runtime must stop, and must not come back under the new incarnation.";

/// What to do about `superseded`: the replaced runtime stops for good, and nothing in it leads it
/// back under the live incarnation.
pub(super) const SUPERSEDED_FIX: &str = "Give the act up and stop: a newer start has replaced you at this seat, and goes on with its tasks. Tell the person you work for, and make no other act as this seat.";

#[cfg(test)]
mod tests {
    use crate::Reason;

    /// The fix of each reason about the charter tells the person who runs munus what the space's
    /// owner does, and never has an agent make a `rule` or make the act again under a listed name: a
    /// name `nearest` lists is a guess.
    ///
    /// Scenario: the fixes of `not_eligible`, `undeclared` and `no_power`.
    ///
    /// Expected behavior:
    /// - `not_eligible`'s and `no_power`'s begin `Give the act up, and tell the person who runs
    ///   munus`; `undeclared`'s begins with the one case a principal clears by its own start, where the
    ///   owner declared no role, and else tells the person;
    /// - one that quotes `munus rule` names the owner, and quotes it after the person is told;
    /// - `undeclared`'s quotes the whole line that admits a fleet's starts, `munus rule <role>
    ///   --eligible any --scope key`, since a role whose seats are not keyed still refuses a start,
    ///   then the options that name the server;
    /// - `not_eligible`'s quotes the whole line that names everyone the role admits and the
    ///   principal, `munus rule <role> --eligible <admitted> --eligible <principal> --scope key`, the
    ///   role's declarer named among them, then the options that name the server,
    ///   since a server with no data directory takes no `--data`; and names `any` only after it,
    ///   with `--scope key`, without which a start is still refused, never quoting `--eligible any`;
    /// - `not_eligible`'s and `undeclared`'s, which quote a line, name `charter.roles` before it, where
    ///   a server's settings declare roles and a `rule` of one is refused `chartered`;
    /// - `undeclared`'s says never to act under a name that `nearest` lists.
    #[test]
    fn each_charter_reason_s_fix_tells_the_person_and_gives_no_agent_a_rule_to_make() {
        let gives_up = "Give the act up, and tell the person who runs munus";
        let starts = "Where the owner declared none, a principal with none starts at it. Else tell the person who runs munus: ";
        for (reason, begins) in [
            (Reason::NotEligible, gives_up),
            (Reason::Undeclared, starts),
            (Reason::NoPower, gives_up),
        ] {
            let fix = reason.fix();
            assert!(fix.starts_with(begins), "{reason:?}: {fix}");
            let told = fix.find("tell the person").unwrap_or(usize::MAX);
            let declared = fix.find("munus rule").unwrap_or(usize::MAX);
            assert!(
                declared == usize::MAX || (told < declared && fix.contains("owner")),
                "{reason:?}: {fix}"
            );
        }
        assert!(
            Reason::Undeclared.fix().contains(
                "`munus rule <role> --eligible any --scope key` (`--port`, `--data` or `--server`)"
            ),
            "{}",
            Reason::Undeclared.fix()
        );
        let fix = Reason::NotEligible.fix();
        let named = fix.find(
            "`munus rule <role> --eligible <admitted> --eligible <principal> --scope key` (`--port`, `--data` or `--server`)",
        );
        let opened = fix.find(", or `any` with `--scope key`");
        assert!(
            matches!((named, opened), (Some(named), Some(opened)) if named < opened),
            "{fix}"
        );
        assert!(fix.contains("the role's declarer included"), "{fix}");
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
                .ends_with("Never act under `nearest`."),
            "{}",
            Reason::Undeclared.fix()
        );
    }

    /// `superseded`'s fix never leads the replaced runtime back: it gives the act up, stops, tells
    /// the person the runtime works for, and names no command and no incarnation to present, since a
    /// fenced runtime must not come back under the live incarnation (§3.3).
    ///
    /// Scenario: the fix of `superseded`.
    ///
    /// Expected behavior:
    /// - it begins `Give the act up and stop`, and tells the person the runtime works for;
    /// - it quotes no command, and never says to read or present an incarnation, nor to register.
    #[test]
    fn superseded_s_fix_never_leads_the_replaced_runtime_back() {
        let fix = Reason::Superseded.fix();

        assert!(fix.starts_with("Give the act up and stop"), "{fix}");
        assert!(fix.contains("Tell the person you work for"), "{fix}");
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
