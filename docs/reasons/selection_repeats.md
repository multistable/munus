# selection_repeats

The selection names a seat more than once.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

## Causes

A send or an `ask` to a selection names one seat twice, or an addition to an ask names a seat its expected set already holds ([§4.7](../spec/kernel.md#47-to-more-than-one)).

## What to do

Make the act again naming each seat once, and none the set already holds.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe selection_repeats` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
