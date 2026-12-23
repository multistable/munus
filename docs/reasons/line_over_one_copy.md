# line_over_one_copy

The send states a line over a single task.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send that opens one task, a selection of one or a single copy, states a line: a line closes a set of several ([§4.7](../spec/kernel.md#47-to-more-than-one)).

## What to do

Make the send again with no line, or to several copies or addresses.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe line_over_one_copy` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
