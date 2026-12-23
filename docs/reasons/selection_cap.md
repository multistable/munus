# selection_cap

The selection names more seats than the line on selections allows.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A send or an `ask` to a selection names more addresses than the guard on selections allows, ten thousand by default; past it the send is refused whole ([§6.7](../spec/kernel.md#67-the-default-guards)).

## What to do

Make the act again to at most `line` addresses, in several acts; or tell the person who runs munus: the space's owner may set another line, as `selections` in `charter.limits`.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `line` | The line in force, the most addresses one act may name, as `charter.limits` writes it under `selections`, such as `10000`: a whole number as a text, always carried. |

## See also

- `munus describe selection_cap` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
