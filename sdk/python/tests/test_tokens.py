# SPDX-License-Identifier: Apache-2.0
"""The bearer token read from the caller's callable at every attempt: an act sent again after a
lost answer carries the token read for that attempt, and a call answered 401 reads the token again
and is sent once more, a second 401 raising `Unauthenticated`. A token past `LONGEST_TOKEN` is
refused before anything is sent, as the command line refuses it, or leaves an act unsure once an
attempt may have landed; so does an issuer that raises, whose own error is raised where nothing may
have landed. And what the client says of a token or a server it cannot use, which never holds any
of it."""

from __future__ import annotations

import traceback
from collections.abc import Callable

import pytest
from proxy import Proxy

from munus_client import LONGEST_TOKEN, Client, MunusError, Unauthenticated, Unsure

PLANTED = "planted"
"""The secret a test writes into a server's URL, kept out of the literal, where a scanner would
read it as one."""


def issuer(tokens: list[str]) -> Callable[[], str]:
    """A caller's issuer that mints `tokens` in turn, the last again once they run out, and keeps
    in `tokens` those not yet minted."""

    def mint() -> str:
        return tokens.pop(0) if len(tokens) > 1 else tokens[0]

    return mint


def unissued() -> str:
    """A token of the development form that the server never issued."""
    return "dev_" + "0" * 32


def said(raised: BaseException) -> str:
    """The last words of a traceback of `raised`, and what each exception behind it says: never the
    lines of source a traceback quotes, which are this test's own."""
    words: list[str] = []
    behind: BaseException | None = raised
    while behind is not None:
        words += [*traceback.format_exception_only(behind), repr(behind)]
        behind = behind.__cause__ or behind.__context__
    return "".join(words)


def shown(raised: BaseException) -> str:
    """`raised` as a log that shows each frame's locals prints it, as `pytest -l` or a structured
    log's traceback does, with the exceptions behind it that a traceback shows: every frame from
    where it was raised to where it was caught but this file's own, the test's and the issuers it
    makes, which hold what the test minted."""
    shown = traceback.TracebackException.from_exception(raised, capture_locals=True)
    behind: list[traceback.TracebackException] = [shown]
    while behind:
        each = behind.pop()
        each.stack[:] = [frame for frame in each.stack if frame.filename != __file__]
        behind += [it for it in (each.__cause__, each.__context__) if it is not None]
    return "".join(shown.format())


def test_an_act_sent_again_after_a_lost_answer_carries_the_token_read_for_that_attempt(server, seats):
    """Each attempt reads the token again, so an act sent again carries the token minted for it.

    Scenario: ana's issuer mints `minted-1`, then `minted-2`; she sends bo a task through a proxy
    that loses the first answer, and that passes each call on with the server's own token.

    Expected behavior:
    - the proxy took the first attempt with `minted-1` and the second with `minted-2`;
    - the act lands once: one task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1, token=server.token)
    try:
        Client(proxy.url, issuer(["minted-1", "minted-2"]), principal=ana).send(from_, to, "status?")
    finally:
        proxy.close()

    assert proxy.tokens == ["minted-1", "minted-2"]
    assert server.unattended(to) == "1"


def test_a_call_answered_401_reads_the_token_again_and_is_sent_once_more(server, seats):
    """A token that lapsed between its minting and its arrival is minted again, once.

    Scenario: ana's issuer mints a token the server never issued, then the server's own; she sends
    bo a task, then reads her seat, each with a fresh issuer.

    Expected behavior:
    - the act lands once: one task waits at bo's seat, and the issuer minted both tokens;
    - the read answers her seat, and the issuer minted both tokens.
    """
    ana, from_, to = seats
    sent = [unissued(), server.token]
    read = [unissued(), server.token]

    Client(server.api, issuer(sent), principal=ana).send(from_, to, "status?")
    seen = Client(server.api, issuer(read), principal=ana).read(from_, {"seat": from_})

    assert server.unattended(to) == "1" and sent == [server.token]
    assert "seat" in seen and read == [server.token]


def test_a_second_401_raises_unauthenticated_after_two_attempts(server, seats):
    """A call answered 401 twice raises `Unauthenticated`, having read the token twice and no more.

    Scenario: ana's issuer mints only tokens the server never issued; she sends bo a task, then
    reads her seat.

    Expected behavior:
    - each raises `Unauthenticated`;
    - the issuer was read twice for each, once for its first attempt and once for the one after
      the first 401;
    - no task waits at bo's seat.
    """
    ana, from_, to = seats
    minted: list[str] = []

    def mint() -> str:
        minted.append(unissued())
        return minted[-1]

    client = Client(server.api, mint, principal=ana)

    with pytest.raises(Unauthenticated):
        client.send(from_, to, "status?")
    after_send = len(minted)
    with pytest.raises(Unauthenticated):
        client.read(from_, {"seat": from_})

    assert (after_send, len(minted)) == (2, 4)
    assert server.unattended(to) == "0"


def test_a_token_past_the_longest_is_refused_before_anything_is_sent(server, seats):
    """A token past `LONGEST_TOKEN` bytes is refused before the call is sent, so an act is never
    left unsure by the 431 a server answers it; a token of that length is sent.

    Scenario: ana's issuer mints a token of `LONGEST_TOKEN` bytes that the server never issued, then
    one a byte longer; she sends bo a task with each, through a proxy that counts the calls.

    Expected behavior:
    - the first raises `Unauthenticated`: the server read the token, and did not take it;
    - the second raises `ValueError`, naming the bound and nothing of the token, and the proxy
      passed no call of it;
    - no task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=0)
    try:
        with pytest.raises(Unauthenticated):
            Client(proxy.url, lambda: "t" * LONGEST_TOKEN, principal=ana).send(from_, to, "status?")
        passed = len(proxy.bodies)
        with pytest.raises(ValueError, match=str(LONGEST_TOKEN)) as raised:
            Client(proxy.url, lambda: "t" * (LONGEST_TOKEN + 1), principal=ana).send(from_, to, "status?")
    finally:
        proxy.close()

    assert len(proxy.bodies) == passed
    assert "tt" not in str(raised.value)
    assert server.unattended(to) == "0"


def test_a_token_past_the_longest_after_a_lost_answer_leaves_the_act_unsure(server, seats):
    """Once an attempt may have landed, a token past `LONGEST_TOKEN` bytes leaves the act unsure,
    with its retry, and never refused as though nothing was sent.

    Scenario: ana's issuer mints `minted-1`, then a token a byte past `LONGEST_TOKEN`; she sends bo
    a task through a proxy that loses the first answer, and that passes each call on with the
    server's own token.

    Expected behavior:
    - the send raises `Unsure` with the act's retry, naming the bound and nothing of the token, and
      no frame it shows holds the token;
    - the proxy passed one call alone;
    - the act landed once: one task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1, token=server.token)
    minted = issuer(["minted-1", "q" * (LONGEST_TOKEN + 1)])
    try:
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, minted, principal=ana).send(from_, to, "status?")
    finally:
        proxy.close()

    assert raised.value.retry.id and str(LONGEST_TOKEN) in str(raised.value)
    assert "qq" not in said(raised.value) and "qq" not in shown(raised.value)
    assert len(proxy.bodies) == 1
    assert server.unattended(to) == "1"


def failing(tokens: list[str], error: Exception) -> Callable[[], str]:
    """A caller's issuer that mints `tokens` in turn, then raises `error` at every read after."""

    def mint() -> str:
        if tokens:
            return tokens.pop(0)
        raise error

    return mint


def test_an_issuer_that_raises_after_a_lost_answer_leaves_the_act_unsure_with_its_retry(server, seats):
    """Once an attempt may have landed, an issuer that raises leaves the act unsure, with its retry,
    so that the caller sends it again under its id, never as a new act that would land twice.

    Scenario: ana's issuer mints `minted-1`, then raises `ConnectionError` with a secret in its
    words; she sends bo a task through a proxy that loses the first answer, and that passes each
    call on with the server's own token. Then she sends the act's retry again with an issuer that
    mints.

    Expected behavior:
    - the send raises `Unsure` with the act's retry, its id and its digest, saying the token could
      not be read and naming the error's class, never its words;
    - what it raises from is the issuer's own error, and no frame it shows holds `minted-1`;
    - the proxy passed one call alone;
    - `again` answers the act's receipt, and one task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1, token=server.token)
    down = ConnectionError(f"the issuer is down, {PLANTED}")
    try:
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, failing(["minted-1"], down), principal=ana).send(from_, to, "status?")
        passed = len(proxy.bodies)
        retry = raised.value.retry
        receipt = Client(proxy.url, lambda: "minted-2", principal=ana).again(retry)
    finally:
        proxy.close()

    words = "".join(traceback.format_exception_only(raised.value))
    assert "the token could not be read (ConnectionError)" in words and PLANTED not in words
    assert raised.value.__cause__ is down and "minted-1" not in shown(raised.value)
    assert passed == 1
    assert (receipt["id"], receipt["digest"]) == (retry.id, retry.digest)
    assert server.unattended(to) == "1"


def test_an_issuer_that_raises_before_any_attempt_raises_its_own_error_and_sends_nothing(server, seats):
    """Where nothing may have landed, an issuer's error is raised as it is: the act was never sent.

    Scenario: ana's issuer raises `ConnectionError` at its first read; she sends bo a task through a
    proxy.

    Expected behavior:
    - the send raises that very error;
    - the proxy passed no call;
    - no task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=0)
    down = ConnectionError("the issuer is down")
    try:
        with pytest.raises(ConnectionError) as raised:
            Client(proxy.url, failing([], down), principal=ana).send(from_, to, "status?")
    finally:
        proxy.close()

    assert raised.value is down
    assert proxy.bodies == []
    assert server.unattended(to) == "0"


def test_a_read_whose_issuer_raises_raises_the_issuer_s_error(server, seats):
    """A read is no act, and has no retry: an issuer's error is raised as it is, never as an unsure
    act.

    Scenario: ana's issuer raises `ConnectionError` at its first read; she reads her seat.

    Expected behavior:
    - the read raises that very error.
    """
    ana, from_, _ = seats
    down = ConnectionError("the issuer is down")

    with pytest.raises(ConnectionError) as raised:
        Client(server.api, failing([], down), principal=ana).read(from_, {"seat": from_})

    assert raised.value is down


def test_again_with_an_issuer_that_raises_at_once_leaves_the_act_unsure_with_the_retry_given(server, seats):
    """A retry may have landed before, so an issuer that raises as `again` reads its first token
    leaves the act unsure, with the very retry it was given.

    Scenario: ana's issuer mints `minted-1`, then raises; she sends bo a task through a proxy that
    loses the first answer, and is left the act's retry. She sends it again with an issuer that
    raises at its first read.

    Expected behavior:
    - `again` raises `Unsure` whose retry is the one given, raised from the second issuer's error;
    - the proxy passed no call of `again`.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1, token=server.token)
    down = ConnectionError("the issuer is down again")
    try:
        with pytest.raises(Unsure) as lost:
            Client(proxy.url, failing(["minted-1"], ConnectionError("down")), principal=ana).send(from_, to, "status?")
        passed = len(proxy.bodies)
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, failing([], down), principal=ana).again(lost.value.retry)
    finally:
        proxy.close()

    assert raised.value.retry is lost.value.retry and raised.value.__cause__ is down
    assert len(proxy.bodies) == passed


def test_an_issuer_that_raises_after_a_first_401_raises_its_own_error(server, seats):
    """A 401 is given before the act's id is read, so nothing may have landed: an issuer that then
    raises, as the token is read again, has its own error raised.

    Scenario: ana's issuer mints a token the server never issued, then raises; she sends bo a task.

    Expected behavior:
    - the send raises the issuer's very error, never `Unsure`;
    - no task waits at bo's seat.
    """
    ana, from_, to = seats
    down = ConnectionError("the issuer is down")

    with pytest.raises(ConnectionError) as raised:
        Client(server.api, failing([unissued()], down), principal=ana).send(from_, to, "status?")

    assert raised.value is down
    assert server.unattended(to) == "0"


def test_an_issuer_that_gives_no_text_after_a_lost_answer_leaves_the_act_unsure_with_its_retry(server, seats):
    """An issuer that gives something other than a text has failed as one that raises: once an
    attempt may have landed, the act is unsure, with its retry, and what it gave is named by its
    type alone, since bytes may be the token itself.

    Scenario: ana's issuer mints `minted-1`, then gives `minted-2` as bytes; she sends bo a task
    through a proxy that loses the first answer, and that passes each call on with the server's
    own token. Then she sends the act's retry again with an issuer that mints.

    Expected behavior:
    - the send raises `Unsure` with the act's retry, naming `bytes` and nothing of what it gave;
    - the proxy passed one call alone;
    - `again` answers the act's receipt, and one task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1, token=server.token)
    given: list[object] = ["minted-1", b"minted-2"]
    try:
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, lambda: given.pop(0), principal=ana).send(from_, to, "status?")  # type: ignore[arg-type, return-value]
        passed = len(proxy.bodies)
        retry = raised.value.retry
        receipt = Client(proxy.url, lambda: "minted-3", principal=ana).again(retry)
    finally:
        proxy.close()

    assert "bytes" in str(raised.value) and "minted-2" not in said(raised.value)
    assert passed == 1
    assert (receipt["id"], receipt["digest"]) == (retry.id, retry.digest)
    assert server.unattended(to) == "1"


def test_an_issuer_that_gives_no_text_at_once_is_refused_and_nothing_is_sent(server, seats):
    """Where nothing may have landed, an issuer that gives no text is refused before anything is
    sent, its type named.

    Scenario: ana's issuer gives `None`, as an environment's lookup of a value that is gone does;
    she sends bo a task through a proxy.

    Expected behavior:
    - the send raises `ValueError`, naming `NoneType`;
    - the proxy passed no call, and no task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=0)
    try:
        with pytest.raises(ValueError, match="NoneType"):
            Client(proxy.url, lambda: None, principal=ana).send(from_, to, "status?")  # type: ignore[arg-type, return-value]
    finally:
        proxy.close()

    assert proxy.bodies == []
    assert server.unattended(to) == "0"


def test_no_frame_a_refused_act_or_a_failed_read_shows_holds_the_token(server, seats):
    """No frame that outlives an attempt holds the token, so a log that shows each frame's locals
    shows none of it.

    Scenario: ana, with the server's own token, sends as a seat she does not attend, and reads
    something no read names; then she reads her own seat with a token the server never issued.

    Expected behavior:
    - each raises, and nothing of the token it carried is in what a traceback with its locals shows.
    """
    ana, from_, to = seats
    client = Client(server.api, lambda: server.token, principal=ana)
    unknown = Client(server.api, unissued, principal=ana)

    with pytest.raises(MunusError) as acted:
        client.send("agent/nobody-here", to, "status?")
    with pytest.raises(MunusError) as read:
        client.read(from_, {"nothing": from_})  # type: ignore[arg-type]
    with pytest.raises(Unauthenticated) as refused:
        unknown.read(from_, {"seat": from_})

    assert server.token not in shown(acted.value) + shown(read.value)
    assert unissued() not in shown(refused.value)


def test_a_token_read_from_a_file_is_sent_without_its_newline(server, seats):
    """A token with white space round it, as a file that holds one ends in a newline, is sent
    without it.

    Scenario: ana's issuer gives the server's own token between a space and a newline; she reads her
    seat through a proxy.

    Expected behavior:
    - the read answers her seat;
    - the proxy took the token alone.
    """
    ana, from_, _ = seats
    proxy = Proxy(server.api, lose=0)
    try:
        seen = Client(proxy.url, lambda: f" {server.token}\n", principal=ana).read(from_, {"seat": from_})
    finally:
        proxy.close()

    assert "seat" in seen
    assert proxy.tokens == [server.token]


@pytest.mark.parametrize("inside", ["\n", "\r\n", " ", "\x00", "\u20ac"])
def test_a_token_a_header_cannot_carry_is_refused_and_never_printed(server, seats, inside):
    """A token that no header can carry raises `ValueError` before anything is sent, and nothing of
    it is in what that says.

    Scenario: ana's issuer gives a text of two halves with, between them, a newline, a carriage
    return and a newline, a space, a NUL or a character beyond ASCII; she sends bo a task.

    Expected behavior:
    - the send raises `ValueError`, saying what a token may not hold;
    - neither half is in what it says, nor in the exceptions behind it;
    - no task waits at bo's seat.
    """
    ana, from_, to = seats
    halves = ["planted-first", "planted-second"]

    with pytest.raises(ValueError) as raised:
        Client(server.api, lambda: inside.join(halves), principal=ana).send(from_, to, "status?")

    words = said(raised.value)
    assert "which a header cannot carry" in words
    assert not [half for half in halves if half in words]
    assert server.unattended(to) == "0"


@pytest.mark.parametrize(
    "written",
    [
        f"http://me:{PLANTED}@127.0.0.1",
        f"http://me:{PLANTED}@127.0.0.1:7117",
        "http://me:planted",
        "http://me:p@planted@127.0.0.1:7117",
        "http://127.0.0.1:7117/?token=planted",
        "http://127.0.0.1:7117/#planted",
        "http://[planted",
        "http://127.0.0.1:7117/planted",
        "ftp://planted:7117",
        "http://a planted:7117",
        "http://planted:71\t17",
        "https://planted\x01",
        "http://planted\x7f:7117",
        " http://planted:7117",
        "http://planted:7117\n",
        "planted",
    ],
)
def test_a_server_the_client_does_not_take_is_never_printed(written):
    """A server's URL that the client does not take, a secret in it, is refused in words that repeat
    none of it.

    Scenario: a client made with a text that holds `planted`: as the password in a URL with no port,
    with one, with no host, and after an `@` of its own; in a query; in a fragment; in an address
    that is none; in a path; as the host of a URL of another scheme; beside a space, a tab, a
    control character or DEL in the host or the port, or white space at either end; and as the
    whole text.

    Expected behavior:
    - each raises `ValueError`, saying what a server is;
    - `planted` is not in what it says, nor in the exceptions behind it.
    """
    with pytest.raises(ValueError) as raised:
        Client(written, lambda: "t")

    words = said(raised.value)
    assert "a server is `https://<host>[:<port>]`, or `http://<host>[:<port>]`" in words
    assert "planted" not in words


def test_a_server_written_https_is_taken():
    """A server written `https` is taken, its port given or not.

    Scenario: a client made for `https://planted:7117`, and one for `https://planted`.

    Expected behavior:
    - each is made, its server as it was written.
    """
    made = [Client(written, lambda: "t").server for written in ("https://planted:7117", "https://planted")]

    assert made == ["https://planted:7117", "https://planted"]
