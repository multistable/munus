# repeat

A message would repeat one from the same seat to the same address that is still unattended.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The client sent a message again under another id, after an answer it did not get or in a loop, while the first, with content of the same digest about the same fact, or about none, still waits unattended at the address, within the window of the guard on repeats, a day by default.

## What to do

Do not send again where this seat's same message waits unattended or gated: `count` of this send's addresses hold one, `address` the first. Leave it out and send again, or wait on an earlier send's message: it lists its addresses.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `address` | The first of the send's addresses, in the order it states them, to which the seat the send is made as already said the same, still unattended or still waiting at its gate, as `<role>/<key>`: a text, always carried. |
| `count` | How many of the send's addresses that is true of, `address` among them, whether one earlier send or several said the same: a whole number as a text, always carried. |

## See also

- `munus describe repeat` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
