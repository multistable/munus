# unsure

The act's answer was lost, so the act may or may not have landed.

Its code is `transient`: the command could not finish, and the same call may succeed later. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing. A command that meets it ends with exit class 7, transient.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

Once the act was sent, the connection dropped, or no whole answer came before its deadline, so the server may have recorded it, or never heard it.

## What to do

Run `munus again <id>`, which sends the same act again under its id: the server answers it as it was recorded, or, where it never landed, decides it now, and may refuse it.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `id` | The act's id, which `munus again` takes. |

## See also

- `munus describe unsure` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
