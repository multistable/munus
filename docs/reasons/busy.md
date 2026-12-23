# busy

The server holds as many waits as it takes, or is stopping and holds none, so it did not hold this one.

Its code is `transient`: the command could not finish, and the same call may succeed later. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing. A command that meets it ends with exit class 7, transient.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

Many agents wait at once on one server, each wait holding a connection until what it names ends or its seconds pass, and the server keeps the rest of its connections for acts, signals and reads; or the server is stopping: it answered the waits it held when its drain began, and holds no new one until it has stopped.

## What to do

Wait again after the seconds the answer's `Retry-After` gives: one where the server is full, and what is left of its drain where it is stopping, so that the server that serves next holds the wait.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe busy` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
