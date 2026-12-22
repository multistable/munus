# SPDX-License-Identifier: Apache-2.0
"""A relay on 127.0.0.1 in front of the server, as a deployment puts what ends TLS before it: it
ends TLS with a certificate a test's authority signed, or speaks none, and passes each
connection's bytes to the server and back; or, for a test of a server that fails, fails as it asks.
It counts the connections made to it and the bytes that reached the server, so that a test says
how many attempts a call made and whether it sent anything. It never closes a socket while the
other direction's thread may be inside a call on it: on Linux a close does not wake that thread,
the number goes to the next socket opened at once, and a TLS library that kept the number writes
its alert there, into another connection."""

from __future__ import annotations

import socket
import ssl
import threading
from collections.abc import Callable
from typing import Literal

import trustme


#: What a relay does with each connection: `passing`, it passes the call on and the answer back;
#: `silent`, it shakes hands, reads what comes and answers nothing; `cut`, it reads the caller's
#: first flight, its TLS hello, and closes with no handshake, as a server going down does;
#: `garbled`, it shakes hands, reads the call, then sends bytes that are no TLS record, and closes.
#: Each but `passing` passes nothing on.
Mode = Literal["passing", "silent", "cut", "garbled"]


class Relay:
    """A relay before `server`, a URL `http://<host>:<port>`, doing what `mode` says: over TLS with
    `certificate` where one is given, issued by a `trustme` authority, else in plain. `url` is its
    own, `https` where it speaks TLS; `connections` counts the connections made to it,
    `handshakes` those whose handshake was done, and `passed` the bytes it passed to the server.
    Of the connections it passes on, `closed` holds the number each caller's socket had when the
    relay closed it, and `finished` counts those both of whose directions ended, their sockets
    closed; `until` waits for either."""

    def __init__(self, server: str, certificate: trustme.LeafCert | None, *, mode: Mode = "passing") -> None:
        host, port = server.removeprefix("http://").split(":")
        self.target = (host, int(port))
        self.mode = mode
        self.served: ssl.SSLContext | None = None
        if certificate is not None:
            self.served = ssl.create_default_context(ssl.Purpose.CLIENT_AUTH)
            certificate.configure_cert(self.served)
        self.connections = 0
        self.handshakes = 0
        self.passed = 0
        self.closed: list[int] = []
        self.finished = 0
        self.lock = threading.Lock()
        self.changed = threading.Condition(self.lock)
        self.listener = socket.create_server(("127.0.0.1", 0))
        scheme = "https" if certificate is not None else "http"
        self.url = f"{scheme}://127.0.0.1:{self.listener.getsockname()[1]}"
        threading.Thread(target=self.serve, daemon=True).start()

    def serve(self) -> None:
        """Takes each connection, each on a thread of its own."""
        while True:
            try:
                caller, _ = self.listener.accept()
            except OSError:
                return
            with self.lock:
                self.connections += 1
            threading.Thread(target=self.relay, args=(caller,), daemon=True).start()

    def relay(self, caller: socket.socket) -> None:
        """Ends TLS on `caller` where the relay speaks it, then passes its bytes to the server and
        the server's back, until either side closes; or fails as its mode says."""
        if self.mode == "cut":
            with caller:
                caller.recv(65536)
                caller.shutdown(socket.SHUT_RDWR)
            return
        try:
            if self.served is not None:
                caller = self.served.wrap_socket(caller, server_side=True)
                with self.lock:
                    self.handshakes += 1
        except OSError:
            caller.close()
            return
        if self.mode == "silent":
            with caller:
                while caller.recv(65536):
                    pass
            return
        if self.mode == "garbled":
            with caller, socket.socket(fileno=socket.dup(caller.fileno())) as raw:
                caller.recv(65536)
                raw.sendall(bytes(64))
            return
        try:
            upstream = socket.create_connection(self.target)
        except OSError:
            caller.close()
            return
        back = threading.Thread(target=self.pump, args=(upstream, caller, False), daemon=True)
        back.start()
        self.pump(caller, upstream, True)
        back.join()
        number = caller.fileno()
        for one in (caller, upstream):
            one.close()
        with self.changed:
            self.closed.append(number)
            self.finished += 1
            self.changed.notify_all()

    def pump(self, source: socket.socket, sink: socket.socket, counted: bool) -> None:
        """Passes what `source` sends to `sink` until `source` ends, then shuts both down, which
        wakes the other direction's read on every system; `counted` where what it passes reaches
        the server. It closes neither: the thread that started both does, once both ended."""
        try:
            while chunk := source.recv(65536):
                if counted:
                    with self.lock:
                        self.passed += len(chunk)
                sink.sendall(chunk)
        except OSError:
            pass
        finally:
            for one in (source, sink):
                try:
                    # The plain socket's: a TLS socket's own drops its state, which the other
                    # thread may be inside.
                    socket.socket.shutdown(one, socket.SHUT_RDWR)
                except OSError:
                    pass

    def until(self, fact: Callable[[], bool], within: float = 5.0) -> bool:
        """Waits, `within` seconds at most, until `fact` holds of what the relay counts; says
        whether it does."""
        with self.changed:
            return self.changed.wait_for(fact, within)

    def close(self) -> None:
        """Takes no more connections."""
        self.listener.close()
