# SPDX-License-Identifier: Apache-2.0
"""A relay on 127.0.0.1 in front of the server, as a deployment puts what ends TLS before it: it
ends TLS with a certificate a test's authority signed, or speaks none, and passes each
connection's bytes to the server and back. It counts the connections made to it and the bytes that
reached the server, so that a test says how many attempts a call made and whether it sent
anything."""

from __future__ import annotations

import socket
import ssl
import threading

import trustme


class Relay:
    """A relay before `server`, a URL `http://<host>:<port>`: over TLS with `certificate` where
    one is given, issued by a `trustme` authority, else in plain; where `silent`, it shakes hands,
    reads what comes and answers nothing, passing nothing on. `url` is its own, `https` where it
    speaks TLS; `connections` counts the connections made to it, `handshakes` those whose
    handshake was done, and `passed` the bytes it passed to the server."""

    def __init__(self, server: str, certificate: trustme.LeafCert | None, *, silent: bool = False) -> None:
        host, port = server.removeprefix("http://").split(":")
        self.target = (host, int(port))
        self.silent = silent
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
        the server's back, until either side closes."""
        try:
            if self.served is not None:
                caller = self.served.wrap_socket(caller, server_side=True)
                with self.lock:
                    self.handshakes += 1
        except OSError:
            caller.close()
            return
        if self.silent:
            with caller:
                while caller.recv(65536):
                    pass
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
