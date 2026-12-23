# copies_on_a_selection

The send to a selection states copies other than one.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send to a selection states `copies` other than one, none included. A selection opens one task at each of its seats, and copies above one are for a send to a single seat ([§4.7](../spec/kernel.md#47-to-more-than-one)).

## What to do

Make the send to the selection again with no `copies`; to give one seat several tasks, send to that seat alone with its copies.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe copies_on_a_selection` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
