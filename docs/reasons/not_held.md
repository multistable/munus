# not_held

The pull names a task that the puller does not have in custody at the seat it pulls at, so it fetched nothing.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that gives it ends with exit class 4, refused by state or rule.

## Causes

The task was never taken; it has ended, as by a `cancel` since an earlier pull whose answer was lost; it was released, or the hold it was taken under ended; the plane set it aside, telling the puller nothing, at an earlier pull that named it once three turns in a row, by default, had fetched it and ended unfinished; another has it, or the puller took it as another seat; it is at another seat than the one pulled at; or its id was mistyped.

## What to do

Make the pull again, in the same turn, a task at a time, giving up each that is refused.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_held` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
