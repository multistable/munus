# agent_unfit

The agent at the card's URL cannot be fronted: its card, its interface, its credential or its address is one this runtime cannot use.

Its code is `generic`: a refusal that no other code describes. A command that meets it ends with exit class 1, generic.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

`munus front` stopped: at its start, reading the agent's card once, or while it ran, on what no wait mends. `why` says what it met. `unreached`, the card could not be fetched, or did not read as a card; `no_interface`, the card names no interface in JSON-RPC or HTTP+JSON at `1.0`, `named` listing those it names; `scheme`, the card asks for a credential in a scheme other than HTTP's bearer or an API key in a header, `named` naming it; `address`, an address the card or its interface resolves to is not public and no `--allow` range holds it, is a cloud's metadata service, which none may allow, or is reached over `http` and is neither the machine's own loopback nor in an `--allow` range, so that the agent's credential would go in clear, `named` naming it; `credential`, the file `--agent-token` names is missing or unreadable, the card asks for a credential and none is named, or the agent refused its credential twice in a row while the front ran, the file read again between. Nothing is said of the credential itself.

## What to do

By `why`: `unreached`, serve the card there; `no_interface`, offer JSON-RPC or HTTP+JSON at `1.0`; `scheme`, ask for a bearer or header key; `address`, serve over `https`, or else allow its range; `credential`, name a readable `--agent-token`.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `why` | What kept the agent from being fronted: `unreached`, `no_interface`, `scheme`, `address` or `credential`. |
| `named` | What it names: the card's interfaces, its scheme, or the address refused; never a credential. |

## See also

- `munus describe agent_unfit` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
