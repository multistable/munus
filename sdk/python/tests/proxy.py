# SPDX-License-Identifier: Apache-2.0
"""A proxy on 127.0.0.1 between a client and the server, for the tests of what a client does when
an answer is lost."""

from __future__ import annotations

import socket
import time
from collections.abc import Callable

from taker import Taker


class Proxy:
    """A proxy on 127.0.0.1 before the server: it passes each call on and loses the answers of the
    first `lose` calls, closing the connection with no answer; where `passing` is set, it first
    answers that many calls, then loses the next `lose`; where `instead` is set, it answers that, a
    whole HTTP answer, to each call it would lose; and where `held` is set, it passes the next that
    many calls on to nothing, answering each as it would one it loses, `stall` seconds after it
    came, as a connection dropped part-way; and where `refuses` holds texts, it closes the
    connection of each call whose body holds them all, at once, passed on to nothing. It keeps every
    route and body it was sent, when each call came, by the monotonic clock, and the bearer token
    each call came with; where `token` is given, it passes each call on with that token in its
    place, so that the server takes a token it did not issue; and where `before` holds a call's
    number, counted from 1, it makes what that holds before it passes that call on, so that a test
    changes what the server holds between two attempts of one call."""

    def __init__(self, server: str, lose: int, token: str | None = None) -> None:
        host, port = server.removeprefix("http://").split(":")
        self.target = (host, int(port))
        self.lose = lose
        self.passing = 0
        self.held = 0
        self.refuses: tuple[str, ...] = ()
        self.stall = 0.0
        self.instead = b""
        self.token = token
        self.routes: list[str] = []
        self.bodies: list[bytes] = []
        self.times: list[float] = []
        self.tokens: list[str] = []
        self.before: dict[int, Callable[[], object]] = {}
        self.taker = Taker(self.passes)
        self.url = f"http://127.0.0.1:{self.taker.port}"

    def passes(self, caller: socket.socket) -> None:
        """Passes on the call that `caller` makes, and answers it."""
        with caller:
            request = self.read(caller)
            if request is None:
                return
            self.times.append(time.monotonic())
            self.routes.append(request.split(b" ", 2)[1].decode())
            self.bodies.append(request.split(b"\r\n\r\n", 1)[1])
            if len(self.bodies) in self.before:
                self.before.pop(len(self.bodies))()
            if self.refuses and all(text.encode() in self.bodies[-1] for text in self.refuses):
                return
            request = self.bearing(request)
            if self.held > 0:
                self.held -= 1
                time.sleep(self.stall)
                caller.sendall(self.instead)
                return
            with socket.create_connection(self.target) as upstream:
                upstream.sendall(request)
                answer = self.read(upstream)
            if self.passing > 0:
                self.passing -= 1
            elif self.lose > 0:
                self.lose -= 1
                caller.sendall(self.instead)
                return
            caller.sendall(answer or b"")

    def bearing(self, request: bytes) -> bytes:
        """`request`, its bearer token kept, and put in the proxy's place where it has one."""
        head, body = request.split(b"\r\n\r\n", 1)
        lines = head.split(b"\r\n")
        for index, line in enumerate(lines):
            name, _, value = line.partition(b":")
            if name.strip().lower() == b"authorization":
                self.tokens.append(value.strip().decode().removeprefix("Bearer "))
                if self.token is not None:
                    lines[index] = b"authorization: Bearer " + self.token.encode()
        return b"\r\n".join(lines) + b"\r\n\r\n" + body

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
        """Stops passing calls on, its thread ended."""
        self.taker.close()
