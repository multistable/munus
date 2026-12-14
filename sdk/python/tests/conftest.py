# SPDX-License-Identifier: Apache-2.0
"""The client's tests run against `munus serve` itself, started in development on a port the
system chooses on 127.0.0.1, in memory, with no variable: the program `MUNUS_BIN` names, or the one
`cargo build -p munus` makes from this repository. Each module of tests has its server, stopped
when the module ends, where the owner has declared `agent`, whose seats are keys, open to any
principal, and `review`, whose seats match by prefix and whose holds have no lease."""

from __future__ import annotations

import json
import os
import subprocess
import tempfile
import uuid
from collections.abc import Iterator
from pathlib import Path

import pytest

from munus_client import Client

#: The repository's root.
ROOT = Path(__file__).resolve().parents[3]

#: The owner's rules: `agent`, whose seats are keys, and `review`, matched by prefix, no lease.
RULES = [
    {"act": "rule", "as": "owner", "declared": ["agent", ["eligible", "any"], ["scope", "key"]]},
    {
        "act": "rule",
        "as": "owner",
        "declared": ["review", ["eligible", "any"], ["lease", "none"], ["match", "prefix"], ["scope", "key"]],
    },
]


def program() -> Path:
    """The program: `MUNUS_BIN`, or the one `cargo build -p munus` makes."""
    named = os.environ.get("MUNUS_BIN")
    if named:
        return Path(named)
    built = subprocess.run(
        ["cargo", "build", "-q", "-p", "munus", "--bin", "munus", "--message-format=json"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    for line in built.stdout.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message.get("executable"):
            if message["target"]["name"] == "munus":
                return Path(message["executable"])
    raise RuntimeError(f"`cargo build -p munus` named no program: {built.stderr}")


class Server:
    """`munus serve` in development, on a port the system chooses, in memory."""

    def __init__(self, path: Path) -> None:
        self.folder = tempfile.TemporaryDirectory()
        self.process = subprocess.Popen(
            [str(path), "serve", "--port", "0"],
            cwd=self.folder.name,
            env={},
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        assert self.process.stdout is not None
        ready = json.loads(self.process.stdout.readline())
        assert ready["event"] == "server.ready", ready
        self.api: str = ready["api"]
        self.token: str = ready["token"]

    def client(self, who: str | None, **settings: float) -> Client:
        """A client of the server, as the principal `who`."""
        return Client(self.api, lambda: self.token, principal=who, **settings)

    def unattended(self, seat: str) -> str:
        """How many tasks wait unattended at the agent's seat `seat`, as its holder reads it."""
        holder = self.client(seat.removeprefix("agent/"))
        return holder.read(seat, {"seat": seat})["seat"]["unattended"]

    def stop(self) -> None:
        """Stops the server, and removes its folder."""
        self.process.terminate()
        self.process.wait(timeout=10)
        for stream in (self.process.stdout, self.process.stderr):
            if stream is not None:
                stream.close()
        self.folder.cleanup()


@pytest.fixture(scope="session")
def munus() -> Path:
    """The program, built once for the session."""
    return program()


@pytest.fixture(scope="module")
def server(munus: Path) -> Iterator[Server]:
    """A server of the module's own, where the owner has declared `agent` and `review`."""
    started = Server(munus)
    owner = started.client("owner")
    for rule in RULES:
        owner.act(rule)
    yield started
    started.stop()


@pytest.fixture
def seats(server: Server) -> tuple[str, str, str]:
    """Ana and bo, each registered at their own seat: ana's name, her seat and bo's."""
    ana, bo = (f"{name}-{uuid.uuid4().hex[:8]}" for name in ("ana", "bo"))
    server.client(ana).register(f"agent/{ana}")
    server.client(bo).register(f"agent/{bo}")
    return ana, f"agent/{ana}", f"agent/{bo}"
