# SPDX-License-Identifier: Apache-2.0
"""An act's id kept across its attempts: an act whose answer is lost is sent again, the same bytes
under the same id, and lands once; an act whose every answer is lost hands back its retry, which
sent again lands once; a retry kept as JSON is the retry it was, in the wire's one shape, read from
each shape a client kept, and sent again by a client of its server however either spells it. A call answered `busy` is
tried again no sooner than its `Retry-After` asks, and fails at once where that is past its
deadline."""

from __future__ import annotations

import json
import time
from pathlib import Path

import pytest
from proxy import Proxy

from munus_client import Client, Retry, Unreachable, Unsure, digest

#: The wire's retries, valid, newer and invalid, and its table of servers, which every client reads.
RETRIES = Path(__file__).resolve().parents[3] / "crates" / "wire" / "fixtures" / "retry"


def test_an_act_whose_answer_is_lost_is_sent_again_under_its_id_and_lands_once(server, seats):
    """An act whose first answer is lost is sent again, the same bytes under the same id, and lands
    once.

    Scenario: ana sends bo a task through a proxy that loses the first answer, after the server
    took the act; the client sends it again, and its answer comes.

    Expected behavior:
    - the call answers the act's receipt, opening one task;
    - the proxy passed two calls, of the same bytes, naming the receipt's id;
    - one task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1)
    try:
        receipt = Client(proxy.url, lambda: server.token, principal=ana).send(
            from_, to, "status?"
        )
    finally:
        proxy.close()

    first, second = proxy.bodies
    assert first == second
    assert json.loads(first)["id"] == receipt["id"]
    assert len(receipt["opened"]) == 1
    assert server.unattended(to) == "1"


def test_an_act_whose_every_answer_is_lost_hands_back_its_retry_which_lands_once(server, seats):
    """An act whose every answer is lost by the client's deadline hands back its retry, which sent
    again lands once.

    Scenario: ana sends bo a task through a proxy that loses every answer, the client's deadline a
    second; then the proxy passes answers again, and the retry is sent again through it.

    Expected behavior:
    - the call raises `Unsure`, whose retry holds the bytes the proxy passed, every attempt the
      same;
    - the retry sent again answers the receipt of its id;
    - one task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1_000)
    client = Client(proxy.url, lambda: server.token, principal=ana, deadline=1.0, pause=0.01, longest=0.1)
    try:
        with pytest.raises(Unsure) as unsure:
            client.send(from_, to, "status?")
        proxy.lose = 0
        retry = unsure.value.retry
        receipt = client.again(retry)
    finally:
        proxy.close()

    assert len(set(proxy.bodies)) == 1 and proxy.bodies[0] == retry.body
    assert receipt["id"] == retry.id
    assert server.unattended(to) == "1"


def test_a_retry_kept_as_json_is_the_retry_it_was():
    """A retry written as JSON reads back as the retry it was, its bytes whole.

    Scenario: a retry of an act with content, its digest the act's, written by `to_json`, read by
    `from_json`.

    Expected behavior:
    - the retry read back equals the retry written.
    """
    act = {"id": "a1", "act": "send", "as": {"seat": "agent/ana"}, "declared": ["agent/bo"], "content": {"text": "é"}}
    body = json.dumps(act, separators=(",", ":"), ensure_ascii=False).encode()
    retry = Retry("http://127.0.0.1:1", "dev", "ana", "a1", digest.of(act), body)

    assert Retry.from_json(retry.to_json()) == retry


def test_a_retry_is_kept_in_the_wire_s_one_shape_and_read_from_each_shape_kept():
    """A retry is written in the wire's one shape, as every client writes it, and read from each
    shape a client kept, its digest the one its body gives.

    Scenario: the wire's retries (`crates/wire/fixtures/retry/`): each valid line, among them one
    whose act's content holds a letter outside ASCII, a quote, a backslash, a control character, a
    line separator, a character outside the basic plane and DEL; each newer one, among them one
    this client of an earlier release wrote, with a `digest`, and one the TypeScript client wrote,
    with `principal` `null`; and each invalid one.

    Expected behavior:
    - each valid line is read and written back byte for byte, its digest its body's;
    - each newer one is written back as its line written back, and the one this client wrote
      before keeps the digest it was kept with;
    - each invalid one raises `ValueError`.
    """
    valid = [line for line in (RETRIES / "valid.ndjson").read_text().split("\n") if line]
    newer = json.loads((RETRIES / "newer.json").read_text())
    invalid = json.loads((RETRIES / "invalid.json").read_text())

    for line in valid:
        retry = Retry.from_json(line)
        assert retry.to_json() == line
        assert retry.digest == digest.of(json.loads(retry.body))
    for example in newer:
        assert Retry.from_json(example["example"]).to_json() == example["written_back"]
    published = json.loads(newer[0]["example"])
    assert Retry.from_json(newer[0]["example"]).digest == published["digest"]
    for example in invalid:
        with pytest.raises(ValueError):
            Retry.from_json(example["example"])
    assert (len(valid), len(newer), len(invalid)) == (4, 3, 14)


def test_a_retry_names_its_server_in_one_written_form_by_the_table_every_client_shares():
    """A retry's server is read in its one written form, by the table every client shares, and a
    retry whose server is no server's URL is refused, naming the field, as a client of it is.

    Scenario: the wire's table of servers (`crates/wire/fixtures/retry/servers.json`), each URL
    read, and each refused, among them a name outside ASCII, a name with `%`, an IPv6 address with
    a zone, and a host a reader of URLs would take for an IPv4 address written otherwise than as
    four decimal numbers; each as a retry's `server`, and as the server a client is made with.

    Expected behavior:
    - each URL read is the retry's server in the form the table writes it;
    - each URL refused raises `ValueError` naming `server`, and quoting nothing of the text; a
      client made with it raises `ValueError` too.
    """
    table = json.loads((RETRIES / "servers.json").read_text())
    kept = json.loads((RETRIES / "valid.ndjson").read_text().split("\n")[0])

    read = [Retry.from_json(json.dumps({**kept, "server": row["url"]})).server for row in table["read"]]
    assert read == [row["written"] for row in table["read"]]
    for url in table["refused"]:
        with pytest.raises(ValueError, match="`server`") as refused:
            Retry.from_json(json.dumps({**kept, "server": url}))
        assert url == "" or url not in str(refused.value), url
        with pytest.raises(ValueError):
            Client(url, lambda: "t")
    assert (len(table["read"]), len(table["refused"])) == (16, 43)


def test_a_retry_is_sent_again_by_a_client_of_its_server_however_either_spells_it(server, seats):
    """A retry is sent again by a client of its server, whichever spelling of its URL the client and
    the retry were made with, and withheld from a client of another.

    Scenario: ana sends bo a task through a proxy that loses every answer, by a client made with the
    proxy's URL in upper case; then the proxy passes answers again, and a client made with the
    proxy's URL and a last `/` sends again the retry, read back from its JSON; a client of the
    server itself is given it too.

    Expected behavior:
    - the retry, as raised and as read back, names the proxy in its one written form;
    - the second client is answered the receipt of its id;
    - the client of the server itself raises `ValueError` before sending anything.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1_000)
    spelled = proxy.url.replace("http://", "HTTP://")
    try:
        with pytest.raises(Unsure) as unsure:
            Client(spelled, lambda: server.token, principal=ana, deadline=1.0, pause=0.01, longest=0.1).send(
                from_, to, "status?"
            )
        proxy.lose = 0
        kept = Retry.from_json(unsure.value.retry.to_json())
        receipt = Client(proxy.url + "/", lambda: server.token, principal=ana).again(kept)
        with pytest.raises(ValueError, match="its own server"):
            Client(server.api, lambda: server.token, principal=ana).again(kept)
    finally:
        proxy.close()

    assert unsure.value.retry.server == kept.server == proxy.url
    assert receipt["id"] == kept.id
    assert server.unattended(to) == "1"


def busy(seconds: int | str) -> bytes:
    """A whole answer `busy`, 503, of the code `transient`, that asks for a pause of `seconds`,
    its head written as Latin-1, as `http.client` reads it."""
    body = json.dumps({"status": 503, "code": "transient", "reason": "busy"}).encode()
    head = (
        "HTTP/1.1 503 Service Unavailable\r\ncontent-type: application/problem+json\r\n"
        f"retry-after: {seconds}\r\ncontent-length: {len(body)}\r\nconnection: close\r\n\r\n"
    )
    return head.encode("latin-1") + body


def test_a_busy_answer_is_tried_again_no_sooner_than_its_retry_after_asks(server, seats):
    """A call answered `busy` with `Retry-After: 1` is tried again no sooner than a second later,
    though the client's own pause is a hundredth of a second, at most a tenth.

    Scenario: ana reads her seat through a proxy that answers the first call `busy`, asking for a
    pause of a second, and passes the next to the server; the client's pause starts at 0.01 s and
    grows to 0.1 s at most, its deadline five seconds.

    Expected behavior:
    - the read is answered her seat;
    - the proxy heard two calls, the second at least a second after the first.
    """
    ana, from_, _ = seats
    proxy = Proxy(server.api, lose=1)
    proxy.instead = busy(1)
    client = Client(proxy.url, lambda: server.token, principal=ana, deadline=5.0, pause=0.01, longest=0.1)
    try:
        seen = client.read(from_, {"seat": from_})
    finally:
        proxy.close()

    assert "seat" in seen, seen
    assert len(proxy.times) == 2
    assert proxy.times[1] - proxy.times[0] >= 1.0, proxy.times


def test_a_retry_after_of_a_digit_that_is_not_ascii_asks_no_pause_and_the_act_comes_to_its_receipt(server, seats):
    """A `Retry-After` that is not whole seconds written in ASCII digits asks for no pause, as one
    written as a date does, and never raises: an act answered so is tried again and comes to its
    receipt.

    Scenario: ana registers again at her seat through a proxy that passes the act on and answers
    it `busy`, its `Retry-After` a superscript two, a digit to Python that is no number to it.

    Expected behavior:
    - the act comes to its receipt, the one the first attempt landed;
    - the proxy heard the act twice.
    """
    ana, from_, _ = seats
    proxy = Proxy(server.api, lose=1)
    proxy.instead = busy("\xb2")
    client = Client(proxy.url, lambda: server.token, principal=ana, pause=0.01, longest=0.01)
    try:
        receipt = client.register(from_)
    finally:
        proxy.close()

    assert isinstance(receipt["id"], str), receipt
    assert len(proxy.bodies) == 2 and proxy.bodies[0] == proxy.bodies[1]


def test_a_pause_asked_past_the_deadline_is_not_waited(server, seats):
    """A call answered `busy` with a pause past its deadline fails at once, and is not tried again.

    Scenario: ana reads her seat through a proxy that answers every call `busy`, asking for a
    pause of a minute; the client's deadline is a second.

    Expected behavior:
    - the read raises `Unreachable`, well within the second;
    - the proxy heard one call.
    """
    ana, from_, _ = seats
    proxy = Proxy(server.api, lose=1_000)
    proxy.instead = busy(60)
    client = Client(proxy.url, lambda: server.token, principal=ana, deadline=1.0, pause=0.01, longest=0.1)
    began = time.monotonic()
    try:
        with pytest.raises(Unreachable):
            client.read(from_, {"seat": from_})
    finally:
        proxy.close()

    assert time.monotonic() - began < 0.5
    assert len(proxy.times) == 1
