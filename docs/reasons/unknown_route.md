# unknown_route

No route of the API has this path.

Its code is `not_found`: what the command was asked about does not exist. A command that meets it ends with exit class 3, not found.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

A word of the path is misspelt, its version `/v1/` is missing, or the route belongs to another version of `munus`.

## What to do

Call a route of the API's version 1: `/v1/spaces/<space>/` then `acts`, `signals`, `reads`, `waits` or `health`; or `/metrics`, `/livez` or `/readyz`.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `path` | The path of the call, as it came. |

## See also

- `munus describe unknown_route` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
