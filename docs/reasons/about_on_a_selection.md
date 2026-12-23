# about_on_a_selection

The send to a selection states a fact it is about.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send to a selection states `about`, whatever it names, an id that names no fact included. A joined message joins one task, and a selection opens a task at each of its seats, so a send cannot be both ([§4.3](../spec/kernel.md#43-joining), [§4.7](../spec/kernel.md#47-to-more-than-one)).

## What to do

Make the send to the selection again with no `about`; to say something on the fact's task, send about it to one seat.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe about_on_a_selection` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
