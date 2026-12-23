# empty_selection

The send names a selection of no seats.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send to a selection names an empty list of seats, as one made from a file, a query or a list that held nobody does. A selection opens a task at each seat it names, so one of none would tell no one ([§4.7](../spec/kernel.md#47-to-more-than-one)).

## What to do

Make the send again naming at least one seat; where there is no one to tell, give it up.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe empty_selection` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
