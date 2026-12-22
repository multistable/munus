# SPDX-License-Identifier: Apache-2.0
"""A server over `https`, through a relay that ends TLS in front of `munus serve`, as a deployment
puts one: answered as over `http` where the caller's context trusts its certificate, a wait held as
long; and a server the client cannot trust with the token, never sent a call nor tried again: a
certificate this machine does not trust, or for another name, a server that speaks no TLS, and a
server written `http` whose host has no address of this machine or a private network, for which
no connection is made."""

from __future__ import annotations

import json
import socket
import ssl
import time
import uuid
from collections.abc import Iterator
from pathlib import Path

import pytest
import trustme

from munus_client import Client, Retry, Unreachable, Unsure, Untrusted, digest
from munus_client.client import private

from relay import Relay

#: An act any principal may make, its seat named by the test.
REGISTER = {"act": "register", "declared": []}

#: The addresses the egress of the server's own calls and the Rust client judge, each `private` or
#: `not`: this client keeps the same list, so a row is one table for all three.
ROWS = Path(__file__).resolve().parents[3] / "crates/utils/egress/tests/egress/private.txt"


def test_an_address_is_private_as_the_rust_client_and_the_server_s_egress_judge_it():
    """An address of this machine or a private network is private, and any other is not, row by
    row as the server's egress and the Rust client judge it.

    Scenario: each row of the egress's table, an address and its verdict: loopback, the private,
    shared and link-local ranges, unique-local, IPv4 inside IPv6; then the internet's addresses,
    the documentation's, the special ranges, multicast, and the IPv6 forms of NAT64, 6to4 and
    Teredo that carry an IPv4 address.

    Expected behavior:
    - the table has its 52 rows;
    - each address is judged as its row says.
    """
    rows = [line.split() for line in ROWS.read_text().splitlines() if line.strip()]

    judged = [(address, "private" if private(address) else "not") for address, _ in rows]

    assert len(rows) == 52
    assert judged == [(address, verdict) for address, verdict in rows]


@pytest.fixture(scope="module")
def authority() -> trustme.CA:
    """A certificate authority of the module's own, which no machine trusts."""
    return trustme.CA()


@pytest.fixture(scope="module")
def relay(server, authority: trustme.CA) -> Iterator[Relay]:
    """A relay over TLS in front of the module's server, its certificate for `127.0.0.1`."""
    running = Relay(server.api, authority.issue_cert("127.0.0.1"))
    yield running
    running.close()


def trusting(authority: trustme.CA) -> ssl.SSLContext:
    """The context that trusts `authority` alone, checking the server's name, as the default does."""
    context = ssl.create_default_context()
    authority.configure_trust(context)
    return context


def client(server, url: str, **settings) -> Client:
    """A client of `url` as ana, with the server's token, that pauses at most 10 ms."""
    return Client(url, lambda: server.token, principal="ana", pause=0.01, longest=0.01, **settings)


def test_a_server_over_https_answers_a_read_an_act_and_a_wait_as_over_http(server, relay, authority):
    """A server over `https`, its certificate one the caller's context trusts for its address,
    answers a read, an act and a wait as it does over `http`.

    Scenario: a client of the relay over `https`, given a context that trusts the module's
    authority, and a client of the server over `http`, as one principal; the first registers a
    seat, then each reads it and waits on it for no seconds.

    Expected behavior:
    - the register answers its receipt, naming its id;
    - each read and each wait answers as the other does;
    - the relay passed what was sent over TLS on to the server.
    """
    name = f"ana-{uuid.uuid4().hex[:8]}"
    seat = f"agent/{name}"
    secured = Client(relay.url, lambda: server.token, principal=name, context=trusting(authority))
    plain = server.client(name)

    receipt = secured.register(seat)
    reads = [made.read(seat, {"seat": seat}) for made in (secured, plain)]
    waits = [made.wait_seat(seat, seconds=0) for made in (secured, plain)]

    assert isinstance(receipt["id"], str)
    assert reads[0] == reads[1]
    assert waits[0] == waits[1]
    assert relay.passed > 0


def answer(caller: ssl.SSLSocket) -> bytes:
    """The status line of the whole answer `caller` reads to one call, by its `content-length`, not
    waiting for the connection to end; an assertion where the connection ends first, or the answer
    states no length."""
    got = b""
    while b"\r\n\r\n" not in got:
        part = caller.recv(65536)
        assert part, f"the connection ended before the whole answer: {got!r}"
        got += part
    head, _, body = got.partition(b"\r\n\r\n")
    stated = (line for line in head.split(b"\r\n") if line.lower().startswith(b"content-length:"))
    length = next(stated, None)
    assert length is not None, f"the answer states no length: {head!r}"
    while len(body) < int(length.split(b":", 1)[1]):
        part = caller.recv(65536)
        assert part, f"the connection ended before the whole answer: {head!r}"
        body += part
    return head.split(b"\r\n", 1)[0]


def test_nothing_reaches_the_socket_given_a_closed_caller_s_number_once_the_relay_finished(server, authority):
    """The relay closes a caller's socket only once neither of its directions may be inside a call
    on it, so nothing it does after reaches whatever is given that number next. This test can fail
    only on Linux, where CI runs it: there a close does not wake the thread reading the socket, the
    number goes to the next socket opened at once, and the TLS library, which kept the number,
    writes its alert there once the caller leaves. On macOS a close wakes the reader, and the test
    passes either way. It holds the path where the server closes first; the one where the caller
    leaves first, the relay perhaps still writing to it, could show the fault only through a race,
    and is held by the rule in the relay's docstring alone. The relay's listener is closed once the
    caller's handshake is done, so that no `accept` the relay makes again is given the freed number
    first, as Linux gives an `accept` the lowest free number when it starts to wait; it assumes no
    other thread of the test's process opens a socket or starts an `accept` in that window, as none
    does while it runs, the server being a process of its own.

    Scenario: a relay over TLS before the module's server, which answers one call per connection
    and closes it; a caller shakes hands, the relay then takes no more connections, and the caller
    sends one call, reads its whole answer and stays; once the relay says it closed the caller's
    socket, socket pairs are opened until one is given that number; then the caller leaves, and the
    relay says the connection finished.

    Expected behavior:
    - the server answered the call;
    - a pair was given the number;
    - nothing reached the pair's other end.
    """
    relay = Relay(server.api, authority.issue_cert("127.0.0.1"))
    port = int(relay.url.rsplit(":", 1)[1])
    opened = socket.create_connection(("127.0.0.1", port), timeout=5)
    caller = trusting(authority).wrap_socket(opened, server_hostname="127.0.0.1")
    pairs: list[tuple[socket.socket, socket.socket]] = []
    try:
        relay.close()
        caller.sendall(b"GET /v1/spaces/dev/nothing HTTP/1.1\r\nhost: 127.0.0.1\r\n\r\n")
        status = answer(caller)
        assert relay.until(lambda: len(relay.closed) == 1), "the relay never closed the caller's socket"
        number = relay.closed[0]
        while len(pairs) < 64 and all(number not in (near.fileno(), far.fileno()) for near, far in pairs):
            pairs.append(socket.socketpair())
        given = [(near, far) if near.fileno() == number else (far, near) for near, far in pairs if number in (near.fileno(), far.fileno())]
        caller.close()
        assert relay.until(lambda: relay.finished == 1), "the relay never finished the connection"
        received = b""
        for _, far in given:
            far.setblocking(False)
            try:
                received = far.recv(65536)
            except BlockingIOError:
                pass
    finally:
        caller.close()
        for near, far in pairs:
            near.close()
            far.close()
        relay.close()

    assert status.startswith(b"HTTP/1.1 ")
    assert len(given) == 1
    assert received == b""


def test_a_wait_over_https_is_held_for_its_seconds_and_its_deadline_as_over_http(server, authority):
    """A wait over `https` is held as over `http`: its attempt's read is given the client's timeout
    and the seconds the wait holds, and the call its deadline and those seconds.

    Scenario: a relay that shakes hands and answers nothing; a client of it over `https`, trusting
    the module's authority, whose timeout and deadline are 300 ms, waits 1 s on a seat.

    Expected behavior:
    - `Unreachable`, saying no whole answer came, once the timeout and the seconds have passed:
      after 1.3 s at least and within three;
    - the relay took one connection: the read was not cut at the timeout and tried again.
    """
    silent = Relay(server.api, authority.issue_cert("127.0.0.1"), mode="silent")
    timing = {"timeout": 0.3, "deadline": 0.3}
    waiter = Client(silent.url, lambda: server.token, principal="ana", context=trusting(authority), **timing)
    began = time.monotonic()

    with pytest.raises(Unreachable) as failed:
        waiter.wait_seat("agent/ana", seconds=1)
    gave_up = time.monotonic() - began
    silent.close()

    assert "no whole answer" in str(failed.value)
    assert 1.3 <= gave_up < 3.0, gave_up
    assert (silent.connections, silent.handshakes) == (1, 1)


def test_a_server_whose_certificate_the_machine_does_not_trust_is_sent_nothing_once(server, relay):
    """A server whose certificate this machine does not trust is never sent a call, and never tried
    again: an act is not left unsure, since nothing was sent; a retry, which may have landed
    before, is.

    Scenario: a client of the relay over `https` with the default context, whose deadline is 5 s,
    reads a seat, sends an act, then sends a retry of that act again.

    Expected behavior:
    - the read and the act raise `Untrusted`, its cause `certificate`, within a second;
    - the retry raises `Unsure`, handing it back;
    - the relay took one connection for each, and passed nothing on to the server.
    """
    made = client(server, relay.url, deadline=5.0)
    act = {"id": f"c-{uuid.uuid4().hex}", "as": {"seat": "agent/ana"}, **REGISTER}
    body = json.dumps(act, separators=(",", ":")).encode()
    retry = Retry(made.server, made.space, made.principal, act["id"], digest.of(act), body)
    connections, passed = relay.connections, relay.passed
    began = time.monotonic()

    with pytest.raises(Untrusted) as read:
        made.read("agent/ana", {"seat": "agent/ana"})
    with pytest.raises(Untrusted) as acted:
        made.act(act)
    took = time.monotonic() - began
    with pytest.raises(Unsure) as unsure:
        made.again(retry)

    assert (read.value.cause, acted.value.cause) == ("certificate", "certificate")
    assert str(read.value) == "The server's certificate is not one this client trusts for its host."
    assert took < 1.0
    assert unsure.value.retry == retry
    assert (relay.connections - connections, relay.passed - passed) == (3, 0)


def test_a_server_whose_certificate_names_another_host_is_sent_nothing_once(server, authority):
    """A certificate the caller's authority signed for another name is not trusted for the
    server's address.

    Scenario: a relay over TLS whose certificate is for `munus.example`; a client of it at
    `https://127.0.0.1`, trusting that authority, reads a seat.

    Expected behavior:
    - `Untrusted`, its cause `certificate`;
    - the relay took one connection, and passed nothing on.
    """
    elsewhere = Relay(server.api, authority.issue_cert("munus.example"))

    with pytest.raises(Untrusted) as raised:
        client(server, elsewhere.url, context=trusting(authority)).read("agent/ana", {"seat": "agent/ana"})
    elsewhere.close()

    assert raised.value.cause == "certificate"
    assert (elsewhere.connections, elsewhere.passed) == (1, 0)


def test_a_server_that_speaks_no_tls_is_untrusted_for_its_handshake_once(server, authority):
    """A server that speaks no TLS at the port written `https` fails the handshake, and is never
    tried again.

    Scenario: a relay in plain HTTP before the server; a client of it written `https`, trusting the
    module's authority, reads a seat.

    Expected behavior:
    - `Untrusted`, its cause `handshake`, in the words that say the server answered no handshake;
    - the relay took one connection.
    """
    plain = Relay(server.api, None)
    secured = plain.url.replace("http://", "https://")

    with pytest.raises(Untrusted) as raised:
        client(server, secured, context=trusting(authority)).read("agent/ana", {"seat": "agent/ana"})
    plain.close()

    assert raised.value.cause == "handshake"
    assert str(raised.value) == "The server answered no TLS handshake this client takes."
    assert plain.connections == 1


def test_a_handshake_cut_short_is_no_connection_and_is_tried_again(server, authority):
    """A server that closes the connection in its handshake, as one going down does, made no
    connection: the call is tried again until its deadline, and the server is never said untrusted.

    Scenario: a relay that reads the caller's TLS hello and closes; a client of it over `https`,
    trusting the module's authority, whose deadline is 300 ms, reads a seat, then sends an act.

    Expected behavior:
    - the read raises `Unreachable`, saying no connection was made;
    - the act raises `Unsure`, handing back its retry: no answer came, though nothing landed;
    - the relay took more than one connection for each call, and passed nothing on.
    """
    cut = Relay(server.api, None, mode="cut")
    made = client(server, cut.url.replace("http://", "https://"), context=trusting(authority), deadline=0.3)

    with pytest.raises(Unreachable) as read:
        made.read("agent/ana", {"seat": "agent/ana"})
    reads = cut.connections
    with pytest.raises(Unsure) as acted:
        made.act({"as": {"seat": "agent/ana"}, **REGISTER})
    cut.close()

    assert "no connection" in str(read.value)
    assert acted.value.retry is not None
    assert (reads > 1, cut.connections - reads > 1, cut.passed) == (True, True, 0)


def test_a_tls_failure_once_the_call_was_written_is_no_whole_answer_never_untrusted(server, authority):
    """A TLS stream that fails once the call was written is no whole answer: the call may have
    reached the server, so a read is tried again until its deadline and an act is left unsure,
    never said untrusted as though nothing was sent.

    Scenario: a relay that shakes hands, reads the call, then sends bytes that are no TLS record and
    closes; a client of it over `https`, trusting the module's authority, whose deadline is 300 ms,
    reads a seat, then sends an act.

    Expected behavior:
    - the read raises `Unreachable`, saying no whole answer came;
    - the act raises `Unsure`, handing back its retry;
    - the relay shook hands on each connection, more than one for each call.
    """
    garbled = Relay(server.api, authority.issue_cert("127.0.0.1"), mode="garbled")
    made = client(server, garbled.url, context=trusting(authority), deadline=0.3)

    with pytest.raises(Unreachable) as read:
        made.read("agent/ana", {"seat": "agent/ana"})
    reads = garbled.connections
    with pytest.raises(Unsure) as acted:
        made.act({"as": {"seat": "agent/ana"}, **REGISTER})
    garbled.close()

    assert "no whole answer" in str(read.value)
    assert acted.value.retry is not None
    assert (reads > 1, garbled.connections - reads > 1) == (True, True)
    assert garbled.handshakes == garbled.connections


@pytest.fixture
def unopened(monkeypatch: pytest.MonkeyPatch) -> list[tuple[object, ...]]:
    """Records every socket the client would open, and opens none."""
    opened: list[tuple[object, ...]] = []

    class Unopened(socket.socket):
        def __init__(self, *args: object, **kwargs: object) -> None:
            opened.append(args)
            raise AssertionError("a socket was opened")

    monkeypatch.setattr(socket, "socket", Unopened)
    return opened


def resolving(monkeypatch: pytest.MonkeyPatch, *addresses: str) -> list[tuple[str, int]]:
    """Makes every lookup answer `addresses`, in order, at the port asked, and returns each name
    and port looked up."""
    looked: list[tuple[str, int]] = []

    def lookup(host: str, port: int, *_: object, **__: object) -> list[tuple[object, ...]]:
        looked.append((host, port))
        return [(socket.AF_INET, socket.SOCK_STREAM, 6, "", (address, port)) for address in addresses]

    monkeypatch.setattr(socket, "getaddrinfo", lookup)
    return looked


IN_CLEAR = (
    "the server is written `http://`, and its host has no address on this machine or a private network, "
    "so its token would cross the internet in clear: write it `https://`"
)


def test_a_server_written_http_at_a_public_address_is_never_connected_to(server, unopened):
    """A server written `http` at a public address is refused before any socket opens: its token
    would cross the internet in clear.

    Scenario: a client of `http://192.0.2.1:7117`, an address of the documentation, whose deadline
    is 5 s, reads a seat, then sends an act.

    Expected behavior:
    - each raises `Untrusted`, its cause `in_clear`, in the words that say to write `https://`,
      within a second: the act is not left unsure;
    - no socket was opened.
    """
    made = client(server, "http://192.0.2.1:7117", deadline=5.0)
    began = time.monotonic()

    with pytest.raises(Untrusted) as read:
        made.read("agent/ana", {"seat": "agent/ana"})
    with pytest.raises(Untrusted) as acted:
        made.act({"as": {"seat": "agent/ana"}, **REGISTER})

    assert (read.value.cause, acted.value.cause) == ("in_clear", "in_clear")
    assert str(read.value) == IN_CLEAR
    assert time.monotonic() - began < 1.0
    assert unopened == []


def test_a_server_written_http_whose_name_resolves_public_is_never_connected_to(server, monkeypatch, unopened):
    """A server written `http` whose name resolves to public addresses alone is refused so too.

    Scenario: every lookup answers 203.0.113.5 and 198.51.100.7; a client of
    `http://munus.example:7117` reads a seat.

    Expected behavior:
    - `Untrusted`, its cause `in_clear`;
    - the name was looked up once, at its port, and no socket was opened.
    """
    looked = resolving(monkeypatch, "203.0.113.5", "198.51.100.7")

    with pytest.raises(Untrusted) as raised:
        client(server, "http://munus.example:7117").read("agent/ana", {"seat": "agent/ana"})

    assert raised.value.cause == "in_clear"
    assert looked == [("munus.example", 7117)]
    assert unopened == []


def test_a_server_written_http_is_connected_at_the_private_address_checked_alone(server, monkeypatch):
    """A server written `http` whose name resolves to a public address and a private one is
    connected at the private one alone, the address checked, never by its name again.

    Scenario: every lookup answers 203.0.113.5, then 127.0.0.1, the server's address; a client of
    `http://localhost:<the server's port>`, a name the server answers at, reads a seat; each
    socket's connection is recorded, and one to any address but the loopback refused, so that
    nothing leaves the machine.

    Expected behavior:
    - the read answers as the server's own client reads it;
    - the name was looked up once, and the one connection made was to 127.0.0.1, at the port.
    """
    port = int(server.api.rsplit(":", 1)[1])
    expected = server.client("ana").read("agent/ana", {"seat": "agent/ana"})
    looked = resolving(monkeypatch, "203.0.113.5", "127.0.0.1")
    connected: list[object] = []

    class Recording(socket.socket):
        def connect(self, address: object) -> None:
            connected.append(address)
            if address != ("127.0.0.1", port):
                raise ConnectionRefusedError("a test connects to the loopback alone")
            super().connect(address)  # type: ignore[arg-type]

    monkeypatch.setattr(socket, "socket", Recording)

    seen = client(server, f"http://localhost:{port}").read("agent/ana", {"seat": "agent/ana"})

    assert seen == expected
    assert looked == [("localhost", port)]
    assert connected == [("127.0.0.1", port)]


@pytest.mark.parametrize("written", ["http://127.0.0.1", "http://localhost"])
def test_a_server_written_http_on_this_machine_is_called_as_before(server, written):
    """A server written `http` on this machine is called as before, at an address or a name.

    Scenario: a client of the server at `written` and its port reads a seat.

    Expected behavior:
    - the read answers as the server's own client reads it.
    """
    port = server.api.rsplit(":", 1)[1]

    seen = client(server, f"{written}:{port}").read("agent/ana", {"seat": "agent/ana"})

    assert seen == server.client("ana").read("agent/ana", {"seat": "agent/ana"})


@pytest.mark.parametrize(("written", "port"), [("https://munus.example", 443), ("http://munus.example", 80)])
def test_a_server_written_with_no_port_is_called_at_its_scheme_s_own(server, monkeypatch, written, port):
    """A server written with no port is called at its scheme's own: 443 for `https`, 80 for `http`.

    Scenario: every lookup fails, the name having no address; a client of `written` reads a seat.

    Expected behavior:
    - `Unreachable`, at once;
    - the name was looked up at `port`.
    """
    looked: list[tuple[str, int]] = []

    def lookup(host: str, asked: int, *_: object, **__: object) -> list[object]:
        looked.append((host, asked))
        raise socket.gaierror(socket.EAI_NONAME, "nodename nor servname provided, or not known")

    monkeypatch.setattr(socket, "getaddrinfo", lookup)

    with pytest.raises(Unreachable):
        client(server, written).read("agent/ana", {"seat": "agent/ana"})

    assert looked == [("munus.example", port)]
