# SPDX-License-Identifier: Apache-2.0
"""A listener on 127.0.0.1 and the one thread that takes its connections, which its close ends.

A close of the listener alone does not end that thread on Linux, as the source of Linux 6.11 and of
CPython 3.15 reads: a thread inside `accept` stays there, on the old listener, while the listener's
number goes to the next socket opened. A signal that is ignored by default still wakes it where a
child ends while the main thread, starting another, holds every signal back; the system then makes
the call again by its number, and the thread takes a connection of whichever listener has the number
now."""

from __future__ import annotations

import socket
import threading
from collections.abc import Callable
from types import TracebackType

#: The longest a close waits for the thread to end, in seconds.
ENDS = 10.0


class Taker:
    """A listener on 127.0.0.1, at the port `port`, whose thread hands each connection made to it to
    `take`, one after another; a context manager, which closes it at the block's end."""

    def __init__(self, take: Callable[[socket.socket], object]) -> None:
        self.take = take
        self.listener = socket.create_server(("127.0.0.1", 0))
        self.port: int = self.listener.getsockname()[1]
        #: Where the connection that ends the thread comes from, once a close makes it.
        self.last: tuple[str, int] | None = None
        self.thread = threading.Thread(target=self.takes, name=f"the taker at port {self.port}", daemon=True)
        self.thread.start()

    def takes(self) -> None:
        """Hands each connection to `take`, until the one that a close makes, or the listener is closed."""
        while self.listener.fileno() != -1:
            caller, came = self.listener.accept()
            if came == self.last:
                caller.close()
                return
            self.take(caller)

    def close(self) -> None:
        """Ends the thread, once it has handed on each connection made before, and then closes the
        listener; closed already, it does nothing. Raises `AssertionError`, the listener closed, where
        the thread has not ended within `ENDS`."""
        if self.listener.fileno() == -1:
            return
        with self.listener, socket.socket() as ending:
            ending.settimeout(ENDS)
            ending.bind(("127.0.0.1", 0))
            self.last = ending.getsockname()
            ending.connect(("127.0.0.1", self.port))
            self.thread.join(ENDS)
        if self.thread.is_alive():
            raise AssertionError(f"{self.thread.name} still runs {ENDS:.0f} seconds after its close")

    def __enter__(self) -> Taker:
        return self

    def __exit__(
        self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None
    ) -> None:
        self.close()
