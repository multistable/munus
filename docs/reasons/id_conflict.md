# id_conflict

Another act of the author is recorded under the act's id.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The client made a second act under the id of an earlier one, or sent an earlier act again with a field changed.

## What to do

Make each act under an id of its own, and send a retry exactly as the act was first sent.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `recorded` | The id of the fact that the act recorded under the id opened or holds, as its receipt named it: a text, always carried, or null where that act opened and holds nothing. |

## See also

- `munus describe id_conflict` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
