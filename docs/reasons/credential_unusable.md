# credential_unusable

The command got no credential that it can send.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The profile's `credential` command names no program as its first word, as where the credential itself was written there; or it could not be started, was stopped by a signal, exited with another status than 0, did not end within the profile's `credential_wait`, 30 seconds unless it says, and was killed with every program it started, or printed on its standard output nothing, more than one line, a space, a control or a character beyond ASCII inside the credential, or more than 8 KiB; or `MUNUS_TOKEN` holds more than one line, such a character or more than 8 KiB. The command's standard error is never read, and nothing it printed is shown.

## What to do

Where `source` is the profile's `credential`, make its first word a program, never the credential; where `MUNUS_TOKEN`, put the credential alone; where a command, run it and sign in, or raise `credential_wait` if it timed out. Then call again.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `source` | Where the credential came from: the program of the profile's `credential` command, as the profile names it; `MUNUS_TOKEN`; or `credential`, the profile's key, where that command's first word names no program; never the credential. |
| `why` | Why it gave no credential, in words; never what it printed. |

## See also

- `munus describe credential_unusable` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
