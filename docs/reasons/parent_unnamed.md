# parent_unnamed

The send names a turn that fetched several tasks, and none of them as its parent.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send made in a turn whose pull fetched several tasks names none of them as its parent, so the plane cannot tell which it is for ([§10](../spec/kernel.md#10-security)).

## What to do

Make the act again naming as its parent the task it is for, one its turn fetched.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe parent_unnamed` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
