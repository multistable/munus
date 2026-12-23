# parent_without_turn

The send names a parent and no turn.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send names a parent task and no turn, or states `turn` as `none` and names a parent: a parent is named only in the turn that fetched it ([§10](../spec/kernel.md#10-security)).

## What to do

Make the act again naming the turn that fetched its parent, or with no parent.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe parent_without_turn` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
