# not_fetched

The send names a parent that its turn did not fetch.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send made in a turn names as its parent a task that the turn's pull did not fetch ([§10](../spec/kernel.md#10-security)).

## What to do

Make the act again naming as its parent a task its turn fetched; leave the parent out only where the turn fetched one task at most.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe not_fetched` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
