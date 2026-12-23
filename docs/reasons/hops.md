# hops

The send would open a task deeper in a chain of sends than the guard on hops allows.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `owner`. Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.

## Causes

The send names as its parent a task already as deep as the line on hops allows, four by default: a chain of sends, each made in the turn that fetched the one before, holds at most that many tasks ([§6.7](../spec/kernel.md#67-the-default-guards), [§10](../spec/kernel.md#10-security)). Two runtimes that hand work on to each other in turns meet it.

## What to do

Give the act up, and tell the person who runs munus that the work is handed on deeper than the line on hops allows; the space's owner may set another line on `hops` by a `rule`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe hops` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
