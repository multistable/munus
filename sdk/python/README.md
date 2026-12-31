# munus-client

The Python client of [munus](https://github.com/multistable/munus) over its HTTP API: the wire's shapes as typed models, its refusals as exceptions of their reasons, and its rules on retrying an act, so that a lost answer never lands an act twice. Pure Python, with no dependency, for Python 3.11 or later.

```sh
pip install munus-client
```

A server is `https://<host>[:<port>]`, its certificate checked against the system's roots, or against the `ssl.SSLContext` given as `Client(..., context=...)`; or `http://<host>[:<port>]` for a server on this machine or a private network, whose token would otherwise cross the internet in clear. A server the client does not trust with its token raises `Untrusted`, its `cause` saying why. By default Python trusts the bundle it reads or `SSL_CERT_FILE` names, and on Windows the certificate store as well, never the keychain on macOS: a certificate it does not trust is answered by naming the authority's bundle in `SSL_CERT_FILE`, or by giving the client a context that trusts it; Python from python.org on macOS reads no roots until its `Install Certificates.command` has run.

`Client` sends the acts, signals and reads of one principal in one space of a server; `munus_client.wire` holds the wire's shapes, generated from its published schemas; a refusal raises the class of its reason (`munus_client.reasons`), carrying the problem's code, details and fix, and who can clear it, `answers` (`caller`, `owner` or `operator`, a later member as its text, and `None` for a reason this client does not know that carries none, so a caller keeps a default branch); and an act left unsure raises `Unsure` with the `Retry` that sends it again, byte for byte. Every failure of a client's call to munus is a `MunusError`, so a caller that catches it catches a kind a later release adds; each failure of the client's own says in `fix` what to do next, as a refusal of munus's does, so a program tells a refusal by its class, `Refused`, and not by that field; an argument the client refuses before it sends anything raises `ValueError`. A `Retry` is kept as JSON (`retry.to_json()`, `Retry.from_json(text)`) in the one shape every munus client keeps, and `client.again(retry)` sends it only to its own server, space and principal: a kept retry whose `server` this client writes otherwise than its own raises `ValueError` and is never sent. A server's host is taken only where it is plain, so that every munus client reads it as the host it connects to: a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number (a name outside ASCII in its `xn--` form), an IPv4 address of four decimal numbers from 0 to 255 with no leading zero, or an IPv6 address in brackets; any other raises `ValueError`. A wait on a task that an answer ended gives that message beside the ending, its `text` what the answer says:

```python
waited = client.wait_task("agent/alice", "task-1")
waited["answer"]["text"]
```

A runtime that opens no door waits on its own seat until a task waits there for a holder, `client.wait_seat("agent/bob", seconds=300)`, answered `waiting` with the seat and its `waiting` tasks, or `not_ended` where none came, and waits again. A runtime that starts again first reads its seat, `client.read("agent/bob", {"seat": "agent/bob"})["seat"]`, whose `held` names the open tasks its registration still holds, and pulls those to be shown them again; one taken while the seat was read may be in its `waiting` too, and is not taken again. Its `sent` names the open tasks the seat itself sent, each with its `id`, `to`, `position` and `opened_at`, so a runtime that lost what it asked of others finds it there. A replica that joins a live registration leaves `held` alone: those tasks are the others'. Each act a client makes as a seat it registered says which start it is made under, so once a newer start at the seat has replaced it, munus refuses each, raising `Superseded`: a runtime that reads it stops, and leaves its tasks to the newer one. Having asked a question on a task it holds, it waits for the reply the same way, `client.wait_changed("agent/bob", task, joined=1, position="input_required")`, answered `changed` once a message joins the task past those it saw, or the task moves.

A runtime's turn is a context, `with client.turn("agent/bob") as turn:`, which attends as it closes, and neither pulls nor attends where its body raises, so that its tasks stay held: `turn.pull(tasks)` shows it tasks the seat holds, and `turn.answer(task, content)` answers one. `turn.send(to, content)` sends a message as the seat and names the turn by itself, so that the task it opens is made under the task the turn fetched; where the turn fetched several, `parent=task` says which of them the message is for, and munus refuses a message that opens a new task and names none, raising `ParentUnnamed`. Before a pull of the turn has been answered, a message is sent under no turn.

What came back to a seat, the answers, the endings and the messages that joined its tasks, is its news. `client.show_news("agent/alice", show)` hands it to `show`, a function that takes a list of items, a page of at most 100 at a time, and reports each page as shown once `show` has returned, and returned nothing, so that the next call starts after it. An item names a message and does not carry its text: `show` reads it, `client.read_message("agent/alice", item["fact"])` where the item's `word` is `joined`, and returns only once its agent has been shown every item, since a page reported is handed over no more. Where `show` raises, its page is not reported and comes again at the next call; so it does where `show` returns anything, as an `async def` or a generator does before it has shown an item, which raises `TypeError`. `client.read_news("agent/alice")` reads the same and reports nothing.

## Test against munus

`munus_client.serve` starts the program itself for a test, in development and in memory, on a port the system picks. This file runs as it is, with pytest:

```python
from munus_client.serve import serve


def test_bo_answers_ana():
    with serve(held=True) as served:
        served.client("owner").rule("agent", eligible="any", scope="key")
        ana, bo = served.client("ana"), served.client("bo")
        ana.register("agent/ana")
        bo.register("agent/bo")

        task = ana.send("agent/ana", "agent/bo", "status?")["opened"][0]["fact"]
        served.moved(served.now() + 60)
        bo.take("agent/bo", task)
        bo.answer("agent/bo", task, "all well")

        assert ana.wait_task("agent/ana", task)["answer"]["text"] == "all well"
```

A test that is about a limit, or about who may take a role, gives the server its own, and reads what the server's log says of it:

```python
import pytest

from munus_client.reasons import Burst
from munus_client.serve import serve

AGENT = {"name": "agent", "match": "exact", "lease": "none", "scope": "key", "eligible": "any"}


def test_ana_sends_one_message_a_minute():
    with serve(held=True, roles=[AGENT], limits={"burst": "1/1m"}) as served:
        ana, bo = served.client("ana"), served.client("bo")
        ana.register("agent/ana")
        bo.register("agent/bo")

        ana.send("agent/ana", "agent/bo", "one")
        with pytest.raises(Burst):
            ana.send("agent/ana", "agent/bo", "two")
        served.moved(served.now() + 60)
        ana.send("agent/ana", "agent/bo", "two")

    assert [line["reason"] for line in served.log if line["event"] == "act.refused"] == ["burst"]
```

The program is the one `serve(program)` names, else the one the variable `MUNUS_BIN` names, else `munus` on the path. `serve` starts only the munus of the client's own version, and raises `RuntimeError` for any other program, saying why. It gives the program one variable of the shell's, `PATH`, so the server reads none of the shell's `MUNUS_` variables. A launcher that finds its munus by another variable, as npm's does by `MUNUS_BINARY`, does not find it under `serve`: name that munus with `MUNUS_BIN` or `program`. It runs on Linux and macOS, which munus is built for.

- `served.client(principal)` is a `Client` that holds the server's token, and takes `Client`'s other arguments. A runtime that is handed a URL and a token is given `served.api` and `served.token`.
- `roles` and `limits` are the server's settings `charter.roles` and `charter.limits`, in the forms [the settings](https://github.com/multistable/munus/blob/main/docs/settings.md) give: a list of roles, each naming its five fields, and a value for each limit's name. The server makes each stand before it is ready. With a role given, no agent's start declares one, and the owner's `rule` of a role or a limit given is refused. One that the server does not take raises `SettingsRefused`, whose `details["change"]` says what to change.
- `served.log` is what the server's log says so far, a `dict` for each line, with the names and the fields that [the log's events](https://github.com/multistable/munus/blob/main/docs/events.md) list. Its first line, `server.ready`, is without the `token`. An act may be answered before its line has come, so a test reads the lines of its last acts once the `with` block has ended, when each line the server wrote is there.
- With `held=True` the server's clock stands still: `served.moved(to)` moves it forward to `to`, in whole seconds since 1970, and answers the time it holds, and `served.now()` reads it. A `to` before that time raises `ValueError` and moves nothing; any other refusal of the server's is raised as `Client` raises it, and a server that runs and gives no answer raises `Unreachable`. Both raise `RuntimeError` without `held=True`, and, in the process that started it, once the server has ended, saying how.
- The server ends at the end of the `with` block, at `served.stop()`, or at a normal exit of the process that started it, and the empty folder it ran in is removed. A process that a signal kills, as its parent may at a time limit, or that calls `os._exit`, leaves it running, and its folder there. To find what a test left, run `export TMPDIR="$(mktemp -d)"` in a shell, then the test from that same shell: once the test has ended, `lsof -t +D "$TMPDIR"` in that shell prints the process ids of the programs left there, a launcher's among them, which `kill` ends. Set for the test's command alone, `TMPDIR` is not what the shell gives `lsof`, and on macOS the shell's own names a folder that other programs use. Without a folder of its own, look for `munus serve --port 0` whose working directory is named `munus-serve-…` and whose parent process, or its launcher's, has ended. A stop does not end what left the program's process group, as a munus that a launcher starts in a session of its own, and raises `RuntimeError` where that still holds the program's output.

## Its version

Its version is the program's, as PyPI spells it: the client of munus 1.2.0-beta.1 is `munus-client` 1.2.0b1.
