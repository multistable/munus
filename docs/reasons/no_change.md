# no_change

The act would change nothing.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

An `amend` states what the task already holds, or a grant gives what its grantee already holds: an act that would change nothing is refused, and never admitted ([§8.1](../spec/kernel.md#81-admit), [§10](../spec/kernel.md#10-security)).

## What to do

Give the act up: what it asks for already holds.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe no_change` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
