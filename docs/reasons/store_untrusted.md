# store_untrusted

The start cannot trust the store's server as the store's address asks: the address names TLS the store does not speak, its CA bundle cannot be read, the server speaks no TLS, or its certificate does not verify against that bundle for the host the address names.

Its code is `generic`: a refusal that no other code describes. A command that gives it ends with exit class 1, generic.

## Causes

The address names an `sslmode` other than `verify-full` or `disable`, `verify-full` with no `sslrootcert`, `sslrootcert=system`, or `sslrootcert` with no `sslmode` or with `disable`; it names TLS in the form `key=value`, where the store reads TLS in the form `postgresql://…?sslmode=…` alone; the bundle that `sslrootcert` names is missing, unreadable or holds no certificate; the server was started without TLS; or its certificate was issued by a CA the bundle does not hold, for another host than the address names, or is outside the time it is valid in.

## What to do

Address the store as `postgresql://…?sslmode=verify-full&sslrootcert=<bundle>`, `<bundle>` the server's CA certificates; if still refused, give the start up and tell the person who runs the database: the server must speak TLS, with an in-date certificate naming the host.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `cause` | What the store found, in words: the address's TLS, the CA bundle, or the server's handshake. |

## See also

- `munus describe store_untrusted` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
