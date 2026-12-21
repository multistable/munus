# repeat

A message would repeat one from the same seat to the same address that is still unattended.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

## Causes

The client sent a message again under another id, after an answer it did not get or in a loop, while the first, with content of the same digest about the same fact, or about none, still waits unattended at the address, within the window of the guard on repeats, a day by default.

## What to do

If `count` is every address, the earlier send already reached each: do not send again; wait on its message. If fewer, leave those addresses out, `address` the first; a wait on the earlier message lists them.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `address` | The first of the send's addresses, in the order it states them, that holds an unattended copy of the same message from the seat the send is made as, as `<role>/<key>`: a text, always carried. |
| `count` | How many of the send's addresses hold such a copy, `address` among them: a whole number as a text, always carried. Where it is every address the send names, the send is the earlier one again. |

## See also

- `munus describe repeat` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
