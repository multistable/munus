# turn_unnamed

The send states no turn while its registration has a turn open at the seat.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send made as a seat at which its registration has pulled a turn that is still open says nothing of its turn: it must name the turn, or state `turn` as `none` ([§10](../spec/kernel.md#10-security)).

## What to do

Make the act again naming its turn, or stating `turn` as `none`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe turn_unnamed` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
