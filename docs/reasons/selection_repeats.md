# selection_repeats

The selection names a seat more than once.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send or an `ask` to a selection names one seat twice, or an addition to an ask names a seat its expected set already holds ([§4.7](../spec/kernel.md#47-to-more-than-one)).

## What to do

Make the act again naming each address once, `address` the first named twice; an addition to an ask names none the ask already names.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `address` | The first address the act names twice: of those it names more than once, the one whose second mention comes first in the order it states them, as `<role>/<key>`: a text, always carried. |

## See also

- `munus describe selection_repeats` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
