# not_eligible

The role does not admit the principal that would take its seat.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `owner`. Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.

## Causes

The role's eligibility leaves the principal out. A role that a principal's own start declared admits that principal alone, so another's start at it is refused until that principal or the space's owner admits it; where the owner has declared no role, a principal that has declared none starts at a role of its own. A role declared for named principals admits those alone. Or the role's seats are not keyed, as a role declared without `--scope key`, while a start takes the keyed seat `<role>/<key>` ([§3.1](../spec/kernel.md#31-every-address-is-a-seat)).

## What to do

Give the act up, and tell the person who runs munus; the owner names everyone, the role's declarer included, in `charter.roles` or `munus rule <role> --eligible <admitted> --eligible <principal> --scope key` (`--port`, `--data` or `--server`), or `any` with `--scope key`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_eligible` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
