# SPDX-License-Identifier: Apache-2.0
"""An act's id kept across its attempts: an act whose answer is lost is sent again, the same bytes
under the same id, and lands once; an act whose every answer is lost hands back its retry, which
sent again lands once; and a retry kept as JSON is the retry it was."""

from __future__ import annotations

import json
import socket
import threading
import uuid

import pytest

from munus_client import Client, Retry, Unsure


class Proxy:
    """A proxy on 127.0.0.1 before the server: it passes each call on and loses the answers of
    the first `lose` calls, closing the connection with no answer; it keeps every body it passed."""

    def __init__(self, server: str, lose: int) -> None:
        host, port = server.removeprefix("http://").split(":")
        self.target = (host, int(port))
        self.lose = lose
        self.bodies: list[bytes] = []
        self.listener = socket.create_server(("127.0.0.1", 0))
        self.url = f"http://127.0.0.1:{self.listener.getsockname()[1]}"
        threading.Thread(target=self.serve, daemon=True).start()

    def serve(self) -> None:
        """Passes each call on, as it comes."""
        while True:
            try:
                caller, _ = self.listener.accept()
            except OSError:
                return
            with caller:
                request = self.read(caller)
                if request is None:
                    continue
                self.bodies.append(request.split(b"\r\n\r\n", 1)[1])
                with socket.create_connection(self.target) as upstream:
                    upstream.sendall(request)
                    answer = self.read(upstream)
                if self.lose > 0:
                    self.lose -= 1
                    continue
                caller.sendall(answer or b"")

    @staticmethod
    def read(stream: socket.socket) -> bytes | None:
        """One whole HTTP message from `stream`: its head and the body its length names."""
        data = b""
        while b"\r\n\r\n" not in data:
            chunk = stream.recv(65536)
            if not chunk:
                return None
            data += chunk
        head, body = data.split(b"\r\n\r\n", 1)
        length = 0
        for line in head.split(b"\r\n")[1:]:
            name, _, value = line.partition(b":")
            if name.strip().lower() == b"content-length":
                length = int(value.strip())
        while len(body) < length:
            chunk = stream.recv(65536)
            if not chunk:
                break
            body += chunk
        return head + b"\r\n\r\n" + body

    def close(self) -> None:
        """Stops passing calls on."""
        self.listener.close()


@pytest.fixture
def seats(server):
    """Ana and bo, each registered at their own seat: ana's client, her seat and bo's."""
    ana, bo = (f"{name}-{uuid.uuid4().hex[:8]}" for name in ("ana", "bo"))
    server.client(ana).register(f"agent/{ana}")
    server.client(bo).register(f"agent/{bo}")
    return ana, f"agent/{ana}", f"agent/{bo}"


def unattended(server, seat: str) -> str:
    """How many tasks wait unattended at `seat`, as its holder reads it."""
    holder = server.client(seat.removeprefix("agent/"))
    return holder.read(seat, {"seat": seat})["seat"]["unattended"]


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
    assert unattended(server, to) == "1"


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
    assert unattended(server, to) == "1"


def test_a_retry_kept_as_json_is_the_retry_it_was():
    """A retry written as JSON reads back as the retry it was, its bytes whole.

    Scenario: a retry of an act with content, written by `to_json`, read by `from_json`.

    Expected behavior:
    - the retry read back equals the retry written.
    """
    retry = Retry("http://127.0.0.1:1", "dev", "ana", "a1", "sha256:" + "0" * 64, b'{"id":"a1"}')

    assert Retry.from_json(retry.to_json()) == retry
