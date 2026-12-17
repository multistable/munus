# repeat

A message would repeat one from the same seat to the same address that is still unattended.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

## Causes

The client sent a message again under another id, after an answer it did not get or in a loop, while the first, with content of the same digest about the same fact, or about none, still waits unattended at the address, within the window of the guard on repeats, a day by default.

## What to do

Retry under the first message's id, exactly as it was first sent, which is answered as recorded; or wait until it is attended, or say something else.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe repeat` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
