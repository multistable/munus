# not_held

The pull names a task that the puller does not have in custody at the seat it pulls at, so it fetched nothing.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The runtime pulled right after it answered the task's bell `taken`, before munus had recorded that reply: the task is its own a moment later. The task was never taken. It has ended, as by a `cancel` since an earlier pull whose answer was lost. It was released, or the hold it was taken under ended. Three turns in a row, by default, fetched it and ended with it unfinished, so at the pull that named it next the plane set it aside ([§4.5](../spec/kernel.md#45-endings-positions-and-milestones)). The plane tells the puller nothing of that. Another principal has it, or the puller took it as another seat. It is at another seat than the one pulled at. Or its id was mistyped.

## What to do

Make the pull again, in the same turn, a task at a time, giving up each that is refused, except one whose bell was just answered `taken`: pull that one again a moment later, a few times at most.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_held` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
