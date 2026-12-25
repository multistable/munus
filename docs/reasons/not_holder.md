# not_holder

The principal does not hold the seat, the hold or the task that the act needs, or may not act as `owner`.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The registration at the seat was never taken, was released, or ran out, by its term or its lease. The act was made as `owner` by another principal, or by the owner where only a seat may make it, as a `send`. The hold was released or ran out before the act. The task the act would take is at neither the seat nor one it holds. Or the seat, the hold or the task was mistyped, and names another's.

## What to do

Read the seat the act was made as, as that seat: if it shows nothing and is yours, take it once and act again; else, or as `owner`, give up. Read a space's health or `/metrics` as its owner.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_holder` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
