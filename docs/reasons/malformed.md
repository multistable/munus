# malformed

The call is not in the form that its route takes.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The body is not JSON, or not the route's shape: a field missing, of another type or not known, an `as` that is neither a seat nor `owner`, a `first` that is not a whole number from 1 to 100, an `after` that does not read as a `more` of the same read, or a `mark` that no item of the seat's `news` carries now; the header `munus-principal` is missing or not text; or a parameter lies outside its range.

## What to do

Correct the call where `said` points, then send it again.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `said` | What the server's reader said of the call. |

## See also

- `munus describe malformed` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
