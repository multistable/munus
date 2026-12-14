The Python client, `munus-client`: the wire's shapes as typed models, its refusals as exceptions, and the rules on retrying an act.
Pure Python with no dependency, a `uv` project; it speaks munus's HTTP API, and imports nothing of the workspace.

## Rules

- **Its models and its reasons are what `gen.py` writes from the wire's schemas and registry, never edited,** so that they are the wire's. Held by `tests/test_generated.py`, which the stage `sdk/python` runs whenever `crates/` changes.
- **An act carries the id made before its first attempt, every attempt sends the same bytes, and a call that ends unsure raises `Unsure` with its `Retry`,** so that a lost answer never lands an act twice. Held by `tests/test_retries.py`.
- **A refusal raises the class of its reason, carrying the problem's code, details and fix,** so that a caller branches on the reason and never on the message. Held by `tests/test_refusals.py`.
- **The token is the caller's callable's, read at every attempt, a first 401 sending the call once more with it read again, and a client keeps nothing between calls,** so that an issuer's token is fresh and no global slot is read. Held by `tests/test_tokens.py`.
- **Its tests call `munus serve` itself, started in development on `127.0.0.1` at a port the system chooses,** never a fake of the wire. Held by `tests/conftest.py`.

## Map

- `gen.py`: writes `src/munus_client/wire/`, one module of typed models for each schema, and `src/munus_client/reasons.py`, from the wire.
- `src/munus_client/`: the package: `client.py`, the calls and their retries; `errors.py`; `retry.py`; `digest.py`, an act's digest as the wire computes it.
- `tests/`: the suite, against a live server.
- `README.md`: the project's page on PyPI. The release builds the wheel and the source distribution from this folder with `packaging/package.py client`, at the program's version ([the release](../../docs/release.md#the-python-client)).

## Language

Owns:

- **retry**: an act left unsure, its bytes as first sent, its id and digest, sent again by `Client.again`.

Reads from below: act, signal, read, receipt, problem, reason, code, as the wire names them.

## Commands

```sh
uv run python gen.py           # writes the models and the reasons again from the wire
uv run python gen.py --check   # names each stale file, and exits 1 where one is
MUNUS_BIN=<program> uv run pytest -q   # the suite, against that program, or the one `cargo build -p munus` makes; the stage names the workspace tests' own build
```

## Pointers

- [The Rust client](../../crates/cli/client/AGENTS.md), whose rules on an act's retry this client keeps
