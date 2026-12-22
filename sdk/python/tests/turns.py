# SPDX-License-Identifier: Apache-2.0
"""What the tests of a turn share: tasks sent to bo, the calls a proxy passed, and bo's client
through a proxy."""

from __future__ import annotations

import json
import uuid
from collections.abc import Callable

from proxy import Proxy

from munus_client import Client


def sent(
    held, taken: int = 2, texts: tuple[str, ...] = ("first", "second")
) -> tuple[Client, str, str, list[str]]:
    """Ana sends bo a task at his seat for each of `texts`, in order, `first` and `second` unless
    told, and bo takes the first `taken` of them: ana's client, her seat, bo's seat and the
    tasks."""
    ana, bo = (f"{name}-{uuid.uuid4().hex[:8]}" for name in ("ana", "bo"))
    held.client(ana).register(f"agent/{ana}")
    held.client(bo).register(f"agent/{bo}")
    tasks = [
        held.client(ana).send(f"agent/{ana}", f"agent/{bo}", text)["opened"][0]["fact"]
        for text in texts
    ]
    for task in tasks[:taken]:
        held.client(bo).take(f"agent/{bo}", task)
    return held.client(ana), f"agent/{ana}", f"agent/{bo}", tasks


def calls(bodies: list[bytes]) -> list[tuple[str, list[str]]]:
    """Each body a proxy passed, as the call it is and what it names: a pull and its tasks, a
    cursor and its task, a read and what it reads, or an act and its declared task or turn."""
    named = []
    for body in bodies:
        shape = json.loads(body)
        if "pull" in shape:
            named.append(("pull", shape["pull"]["tasks"]))
        elif "cursor" in shape:
            named.append(("cursor", [shape["cursor"]["task"]]))
        elif "of" in shape:
            named.append(("read", list(shape["of"].values())))
        else:
            declared = shape["declared"]
            named.append((shape["act"], [item[1] if isinstance(item, list) else item for item in declared]))
    return named


def through(held, seat: str, lose: int = 0) -> tuple[Proxy, Client]:
    """A proxy before the server that loses the first `lose` answers, and the client of the holder
    of `seat` through it, its deadline short."""
    proxy = Proxy(held.api, lose=lose)
    return proxy, beside(held, proxy, seat)


def beside(held, proxy: Proxy, seat: str, issuer: Callable[[], str] | None = None) -> Client:
    """A client of the holder of `seat` through `proxy`, its deadline short, its token the server's
    own or what `issuer` mints: one more beside the one `through` makes."""
    return Client(
        proxy.url,
        issuer if issuer is not None else lambda: held.token,
        principal=seat.removeprefix("agent/"),
        deadline=0.3,
        pause=0.01,
        longest=0.05,
    )
