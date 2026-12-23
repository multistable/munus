# not_eligible

The role does not admit the principal that would take its seat.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `owner`. Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.

## Causes

The role's eligibility leaves the principal out. The first start in an empty charter declares its role for its own principal alone, so a second session's start at that role is refused until the space's owner opens the role to every principal, or offers the principal a seat; a role declared for named principals admits those alone. Or the role's seats are not keyed, as a role declared without `--scope key`, while a start takes the keyed seat `<role>/<key>` ([§3.1](../spec/kernel.md#31-every-address-is-a-seat)).

## What to do

Give the act up, and tell the person who runs munus; the space's owner names everyone, the role's declarer included, in `charter.roles` or `munus rule <role> --data <data> --eligible <admitted> --eligible <principal> --scope key`, or states `any` with `--scope key`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_eligible` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
