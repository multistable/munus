# SPDX-License-Identifier: Apache-2.0
"""A door on 127.0.0.1 that a runtime's server would be: it answers each bell munus rings it with
by its handler, and keeps every bell and each status it answered."""

from __future__ import annotations

import threading
from collections.abc import Callable
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

#: What a doorway answers a bell with: given its headers and its body, a status and a body.
Handler = Callable[[dict[str, str], bytes], tuple[int, bytes]]


class Doorway:
    """A door on 127.0.0.1 at `url`, answering each bell by `handler`."""

    def __init__(self, handler: Handler) -> None:
        self.handler = handler
        #: Each bell, its headers and its body, in the order rung.
        self.rung: list[tuple[dict[str, str], bytes]] = []
        #: Each status answered, in the same order.
        self.answered: list[int] = []
        self.arrived = threading.Condition()
        doorway = self

        class Bell(BaseHTTPRequestHandler):
            def do_POST(self) -> None:  # noqa: N802, the name `http.server` calls
                body = self.rfile.read(int(self.headers.get("content-length", "0")))
                headers = dict(self.headers.items())
                status, answer = doorway.handler(headers, body)
                self.send_response(status)
                self.send_header("content-type", "application/json")
                self.send_header("content-length", str(len(answer)))
                self.end_headers()
                self.wfile.write(answer)
                with doorway.arrived:
                    doorway.rung.append((headers, body))
                    doorway.answered.append(status)
                    doorway.arrived.notify_all()

            def log_message(self, format: str, *args: object) -> None:  # noqa: A002
                """Writes nothing: the test reads what was rung."""

        self.listener = ThreadingHTTPServer(("127.0.0.1", 0), Bell)
        self.url = f"http://127.0.0.1:{self.listener.server_port}/bell"
        threading.Thread(target=self.listener.serve_forever, daemon=True).start()

    def bells(self, count: int) -> list[tuple[dict[str, str], bytes]]:
        """The first `count` bells, once they have come, within ten seconds."""
        with self.arrived:
            if not self.arrived.wait_for(lambda: len(self.rung) >= count, timeout=10):
                raise AssertionError(f"{len(self.rung)} bell(s) came, not {count}")
            return self.rung[:count]

    def close(self) -> None:
        """Stops answering."""
        self.listener.shutdown()
        self.listener.server_close()
