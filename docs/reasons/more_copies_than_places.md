# more_copies_than_places

The send asks for more copies at one seat than the seat has places.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send states copies at one seat past the number of places the seat's role gives it ([§4.7](../spec/kernel.md#47-to-more-than-one)).

## What to do

Make the send again with no more copies than the seat has places.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe more_copies_than_places` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
