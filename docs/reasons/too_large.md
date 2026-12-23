# too_large

The call's body is longer than the server takes.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

An act carries a whole file, a long log or a large result as its content, or the client sent more than the body it declared.

## What to do

Send a body of at most `bound` bytes; put a long content where its reader can fetch it, and send its address instead.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `bound` | The most bytes that the server takes in a call's body. |

## See also

- `munus describe too_large` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
