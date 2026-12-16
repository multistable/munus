# agent_unfit

The agent at the card's URL cannot be fronted: its card, its interface, its credential or its address is one this runtime cannot use.

Its code is `generic`: a refusal that no other code describes. A command that gives it ends with exit class 1, generic.

## Causes

`munus front` read the agent's card once, at its start, and stopped there: `why` says what it met. `unreached`, the card could not be fetched, or did not read as a card; `no_interface`, the card names no interface in JSON-RPC or HTTP+JSON at `1.0`, `named` listing those it names; `scheme`, the card asks for a credential in a scheme other than HTTP's bearer or an API key in a header, `named` naming it; `address`, an address the card or its interface resolves to is not public and no `--allow` range holds it, or is a cloud's metadata service, which none may allow, `named` naming it; `credential`, the file `--agent-token` names is missing or unreadable, or the card asks for a credential and none is named. Nothing is said of the credential itself.

## What to do

By `why`: `unreached`, make the card's URL answer with the card; `no_interface`, offer JSON-RPC or HTTP+JSON at `1.0`; `scheme`, ask for a bearer or a header's API key; `address`, add its range to `--allow`; `credential`, name a readable `--agent-token`.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `why` | What kept the agent from being fronted: `unreached`, `no_interface`, `scheme`, `address` or `credential`. |
| `named` | What it names: the card's interfaces, its scheme, or the address refused; never a credential. |

## See also

- `munus describe agent_unfit` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
