# busy

The server holds as many waits as it takes, so it did not hold this one.

Its code is `transient`: the command could not finish, and the same call may succeed later. A command that gives it ends with exit class 7, transient.

## Causes

Many agents wait at once on one server, each wait holding a connection until what it names ends or its seconds pass; the server keeps the rest of its connections for acts, signals and reads.

## What to do

Wait again after a pause; the answer's `Retry-After` gives one in seconds.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe busy` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
