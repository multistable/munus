The Python client, `munus-client`: the wire's shapes as typed models, its refusals as exceptions, and the rules on retrying an act.
Pure Python with no dependency, a `uv` project; it speaks munus's HTTP API, and imports nothing of the workspace.

## Rules

- **Its models and its reasons are what `gen.py` writes from the wire's schemas and registry, never edited,** so that they are the wire's. Held by `tests/test_generated.py`, which the stage `sdk/python` runs whenever `crates/` changes.
- **An act carries the id made before its first attempt, every attempt sends the same bytes, and a call that ends unsure raises `Unsure` with its `Retry`, kept in the wire's one shape (`retry.v1`), which every client reads,** so that a lost answer never lands an act twice. Held by `tests/test_retries.py`, against the wire's `fixtures/retry/`.
- **An act's digest is the wire's: a number as the wire's reader reads it and ECMAScript writes it, and one the reader refuses raising its refusal, `Malformed`, before anything is sent,** so that a client knows its act's receipt. Held by `tests/test_digest.py`, against the wire's `fixtures/digests.json`.
- **A refusal raises the class of its reason, carrying the problem's code, details, fix and `answers`,** so that a caller branches on the reason and never on the message. Held by `tests/test_refusals.py` and `tests/test_answers.py`.
- **The token is the caller's callable's, read at every attempt, a first 401 sending the call once more with it read again, and a client keeps no token between calls, nor says one, or a server's URL, in an exception; an issuer that raises after an attempt of an act that may have landed leaves the act `Unsure`, naming the error's class alone,** so that an issuer's token is fresh, no global slot is read, no log holds a secret and an act is never made again under a new id. Held by `tests/test_tokens.py`.
- **A door does nothing a bell asks until its bearer token, its digest, its shape and its `counts_until` pass, answering a refused one with its status, which munus reads as no reply,** so that only the plane's bells, in time, move a task. A door that serves bells and calls at one URL reads what came with `Door.came`, which judges the token and the digest before it reads the body, and never parses the body itself. Held by `tests/test_door.py` and `tests/test_came.py`.
- **A turn attends only once its body returns, its duty is met and every task it holds was shown to its caller, reporting first a cursor for each it showed, but for one it ended or gave back itself, or may have, up to the first report that comes to no answer; a task counts as shown once a pull of the turn returned it to the caller, and what a duty's pull lists stays on the turn until it is handed back,** so that an `attend` ends what its runtime saw and nothing else, and a failed turn ends unfinished. Held by `tests/test_turn.py` and `tests/test_duty.py`.
- **A turn ends by one attend: one left unsure is sent again under its id, by its client's `again` or a further `end`, and once settled so, whatever an earlier `again` raised, the turn has ended, a further `end` sending nothing and the client keeping nothing of it; one another client settled ends the turn at its next `end`; only a turn no pull opened ends quietly where the plane does not know it. A turn that has ended carries each task it showed or owed that stays held, and the next turn at the seat owes its carry to the duty; a carried task no longer held is given up quietly,** so that a task whose report came to no answer is shown again and ended, never ended unseen, and stays `taken` to its deadline only where its turn's attend is never settled or the run keeps no carry. Held by `tests/test_carry.py`.
- **The news is reported a page at a time, by the mark of its last item, once the caller's `show` has returned None of that page; a page it raised on, or returned anything of, which raises `TypeError`, never,** so that no answer counts as shown that its caller did not have. Held by `tests/test_news.py`.
- **A token goes over `https`, its certificate checked by the default context or the caller's `context=`, or in plain HTTP to an address of this machine or a private network, the one the client looked up and checked,** so that a token never crosses the internet in clear. A server not trusted raises `Untrusted`, never tried again. The client does not police a context a caller builds: one that checks nothing is the caller's choice. Held by `tests/test_https.py`, against the Rust client's addresses (`crates/utils/egress/tests/egress/private.txt`).
- **Every failure of the client's own says what to do next, `fix`, in the words of the wire's table of failures, the TypeScript client's too but for `Untrusted`, whose remedy is Python's;** a refusal's is the server's, and the held clock's `NotTheShape` has words of its own, as its caller gave no URL. Held by `tests/test_failures.py`, against `crates/wire/fixtures/failures.json`, and `tests/test_serve.py`.
- **`munus_client.serve` starts only a munus of the client's own version, in a process group of its own, and leaves no process of that group and no folder at a stop, a failed start, an interrupt once the program is begun, or a normal exit,** so that a test never judges another munus and a launcher ends with the munus it runs in its group. Held by `tests/test_serve.py`.
- **`munus_client.serve` hands the roles and the limits it is given to the server's settings unread, and `Served.log` gives each line as the server wrote it, but for the `token` of `server.ready`,** so that the program alone says what it takes, and a log that a test prints holds no credential. Held by `tests/test_serve.py`.
- **Its tests call `munus serve` itself, started by `munus_client.serve` in development on `127.0.0.1` at a port the system chooses,** never a fake of the wire. The suite lays the client's version as a release stamps it (`tests/stamped.py`), so a `MUNUS_BIN` of another version than the checkout's is refused. Held by `tests/conftest.py`.

## Map

- `gen.py`: writes `src/munus_client/wire/`, one module of typed models for each schema, and `src/munus_client/reasons.py`, from the wire.
- `src/munus_client/`: the package: `client.py`, the calls and their retries, a wait among them, which gives what the answer that ended its task says, and a seat's news, handed over and then reported; `turn.py`, a runtime's turn and its duty; `door.py`, a door's checks of a bell or a call, what came to a door that serves both, and its reply; `errors.py`; `retry.py`, an act's retry in the wire's one shape; `server.py`, the server's URL and the one form a retry names it in; `digest.py`, an act's digest as the wire computes it; `serve.py`, a test's munus, which `__init__.py` does not import; `py.typed`, the marker that says it is typed (PEP 561), which the release's wheel holds.
- `tests/`: the suite, against a live server, over `https` through `relay.py`, which ends TLS in front of it with a `trustme` authority's certificate; in `test_a2a.py`, A2A's official client, of the group `dev` alone, reads an agent of munus from a process of its own, `outside.py`; asks, answers and cancels from another, `outside_talks.py`; lists from `outside_lists.py`; and names munus's two extensions from `outside_extends.py`; none of which imports anything of this project.
- `README.md`: the project's page on PyPI. The release builds the wheel and the source distribution from this folder with `packaging/package.py client`, at the program's version ([the release](../../docs/release.md#the-python-client)).

## Language

Owns:

- **retry**: an act left unsure, its bytes as first sent, its id and digest, sent again by `Client.again`; **settled** once that answers its receipt.
- **duty**: what a turn owes before `attend`: the pull again of each task named by a pull that failed after an attempt of it may have reached the plane, or came to no answer, or that it took again after the turn fetched it, or that the turn before it carried, that it still holds.
- **carry**: what an ended turn gives the next turn at its seat: each task it showed or owed that still stays held, its attend having left it.
- **shown**: of a task in a turn, returned to the caller by a pull of the turn; what the cursor reports, and the attend may end.

Reads from below: act, signal, read, wait, turn, cursor, bell, reply, receipt, problem, reason, code, as the wire names them.

## Commands

```sh
uv run python gen.py           # writes the models and the reasons again from the wire
uv run python gen.py --check   # names each stale file, and exits 1 where one is
MUNUS_BIN=<program> uv run pytest -q   # the suite, against that program, or the one `cargo build -p munus` makes; the stage names the workspace tests' own build
```

## Pointers

- [The Rust client](../../crates/cli/client/AGENTS.md), whose rules on an act's retry this client keeps but one: the plane's refusal, a 409 that is the wire's, decides an act whatever came before, as [the command line](../../crates/cli/cli/AGENTS.md) sorts it
