# not_holder

The principal does not hold the seat, the hold or the task that the act needs, or may not act as `owner`.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

## Causes

The registration at the seat was never taken, was released, or ran out, by its term or its lease. The act was made as `owner` by another principal, or by the owner where only a seat may make it, as a `send`. The hold was released or ran out before the act. The task the act would take is at neither the seat nor one it holds. Or the seat, the hold or the task was mistyped, and names another's.

## What to do

Read the seat the act was made as, as that seat. If the read shows nothing and the seat is yours, take it once, then make the act again. Otherwise, or if the act was made as `owner`, give it up.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_holder` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
