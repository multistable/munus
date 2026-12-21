# SPDX-License-Identifier: Apache-2.0
"""A relay on 127.0.0.1 in front of the server, as a deployment puts what ends TLS before it: it
ends TLS with a certificate a test's authority signed, or speaks none, and passes each
connection's bytes to the server and back; or, for a test of a server that fails, fails as it asks.
It counts the connections made to it and the bytes that reached the server, so that a test says
how many attempts a call made and whether it sent anything."""

from __future__ import annotations

import socket
import ssl
import threading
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
    `handshakes` those whose handshake was done, and `passed` the bytes it passed to the server."""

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
        self.lock = threading.Lock()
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
        threading.Thread(target=self.pump, args=(upstream, caller, False), daemon=True).start()
        self.pump(caller, upstream, True)

    def pump(self, source: socket.socket, sink: socket.socket, counted: bool) -> None:
        """Passes what `source` sends to `sink` until `source` ends, then closes both; `counted`
        where what it passes reaches the server."""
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
                    one.close()
                except OSError:
                    pass

    def close(self) -> None:
        """Takes no more connections."""
        self.listener.close()
