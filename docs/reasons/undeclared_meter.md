# undeclared_meter

The act names a meter that is neither built in nor declared.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `owner`. Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.

## Causes

A cost or a budget names a meter that the space's charter does not declare and the grammar does not build in ([§1.5](../spec/kernel.md#15-meters)).

## What to do

Give the act up, and tell the person who runs munus the meter it named; the space's owner declares it.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe undeclared_meter` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
