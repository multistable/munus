# munus-client

The Python client of [munus](https://github.com/multistable/munus) over its HTTP API: the wire's shapes as typed models, its refusals as exceptions of their reasons, and its rules on retrying an act, so that a lost answer never lands an act twice. Pure Python, with no dependency, for Python 3.11 or later.

```sh
pip install munus-client
```

A server is `https://<host>[:<port>]`, its certificate checked against the system's roots, or against the `ssl.SSLContext` given as `Client(..., context=...)`; or `http://<host>[:<port>]` for a server on this machine or a private network, whose token would otherwise cross the internet in clear. A server the client does not trust with its token raises `Untrusted`, its `cause` saying why. By default Python trusts the bundle it reads or `SSL_CERT_FILE` names, and on Windows the certificate store as well, never the keychain on macOS: a certificate it does not trust is answered by naming the authority's bundle in `SSL_CERT_FILE`, or by giving the client a context that trusts it; Python from python.org on macOS reads no roots until its `Install Certificates.command` has run.

`Client` sends the acts, signals and reads of one principal in one space of a server; `munus_client.wire` holds the wire's shapes, generated from its published schemas; a refusal raises the class of its reason (`munus_client.reasons`), carrying the problem's code, details and fix, and who can clear it, `answers` (`caller`, `owner` or `operator`); and an act left unsure raises `Unsure` with the `Retry` that sends it again, byte for byte. Every failure of a call made to munus is a `MunusError`, so a caller that catches it catches a kind a later release adds; an argument the client refuses before it sends anything raises `ValueError`. A `Retry` is kept as JSON (`retry.to_json()`, `Retry.from_json(text)`) in the one shape every munus client keeps, and `client.again(retry)` sends it only to its own server, space and principal: a kept retry whose `server` this client writes otherwise than its own raises `ValueError` and is never sent. A server's host is taken only where it is plain, so that every munus client reads it as the host it connects to: a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number (a name outside ASCII in its `xn--` form), an IPv4 address of four decimal numbers from 0 to 255 with no leading zero, or an IPv6 address in brackets; any other raises `ValueError`. A wait on a task that an answer ended gives that message beside the ending, its `text` what the answer says:

```python
waited = client.wait_task("agent/alice", "task-1")
waited["answer"]["text"]
```

A runtime that opens no door waits on its own seat until a task waits there for a holder, `client.wait_seat("agent/bob", seconds=300)`, answered `waiting` with the seat and its `waiting` tasks, or `not_ended` where none came, and waits again. A runtime that starts again first reads its seat, `client.read("agent/bob", {"seat": "agent/bob"})["seat"]`, whose `held` names the open tasks its registration still holds, and pulls those to be shown them again; one taken while the seat was read may be in its `waiting` too, and is not taken again. A replica that joins a live registration leaves `held` alone: those tasks are the others'. Each act a client makes as a seat it registered says which start it is made under, so once a newer start at the seat has replaced it, munus refuses each, raising `Superseded`: a runtime that reads it stops, and leaves its tasks to the newer one. Having asked a question on a task it holds, it waits for the reply the same way, `client.wait_changed("agent/bob", task, joined=1, position="input_required")`, answered `changed` once a message joins the task past those it saw, or the task moves.

Its version is the program's, as PyPI spells it: the client of munus 1.2.0-beta.1 is `munus-client` 1.2.0b1.
