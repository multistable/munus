# port_taken

The server could not listen at the port that its start names, on `127.0.0.1` or the address that `listen.address` names.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `operator`. The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.

## Causes

Another program listens at that port on that address, another `munus serve` among them, as at 7117 when no `--port` is given, or at the port after it, where development serves A2A.

## What to do

Start again naming another port in the setting that `setting` names, `listen.port`, which `--port` gives, or `a2a.port`, or `0` there for one that the system chooses, which `server.ready` then gives.

## Details

A refusal for this reason declares no key, and carries these in its `details`:

| Key | What it holds |
|---|---|
| `setting` | The path of the setting that names the port, `listen.port` or `a2a.port`: a text, carried where the start names the setting, as every start of `munus serve` does. |

## See also

- `munus describe port_taken` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
