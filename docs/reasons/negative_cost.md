# negative_cost

The cost is below zero.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A `cost` records an amount below 0: a cost only adds to what a task has used ([§1.5](../spec/kernel.md#15-meters)).

## What to do

Make the act again with an amount of 0 or more.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe negative_cost` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
