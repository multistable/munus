# gated

The act is on a task that waits at a cap.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The task was opened past the cap of unattended tasks at its address, or its principal's share of it, and waits gated until a place is free; no act lands on it until it starts ([§4.5](../spec/kernel.md#45-endings-positions-and-milestones), [§6.7](../spec/kernel.md#67-the-default-guards)).

## What to do

Wait until the task starts, which a read of it shows as `waiting`, then make the act again; or give it up.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe gated` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
