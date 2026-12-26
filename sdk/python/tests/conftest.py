# SPDX-License-Identifier: Apache-2.0
"""The client's tests run against `munus serve` itself, started in development on a port the
system chooses on 127.0.0.1, in memory, by the package's own `munus_client.serve`: the program
`MUNUS_BIN` names, or the one `cargo build -p munus` makes from this repository, of this
repository's version. Each module of tests has its server, stopped
when the module ends, where the owner has declared `agent`, whose seats are keys, open to any
principal, and `review`, whose seats match by prefix and whose holds have no lease: `server`, on
the system's clock, or `held`, whose clock moves only when a test moves it."""

from __future__ import annotations

import json
import os
import subprocess
import uuid
from collections.abc import Iterator
from pathlib import Path

import pytest
import stamped

from munus_client.serve import Served

#: The repository's root.
ROOT = Path(__file__).resolve().parents[3]

# The version that `Served` holds the program to.
stamped.versions()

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


class Server(Served):
    """The package's own `Served`, and what the suite alone reads of it."""

    def unattended(self, seat: str) -> str:
        """How many tasks wait unattended at the agent's seat `seat`, as its holder reads it."""
        holder = self.client(seat.removeprefix("agent/"))
        return holder.read(seat, {"seat": seat})["seat"]["unattended"]


@pytest.fixture(scope="session")
def munus() -> Path:
    """The program, built once for the session."""
    return program()


def started(munus: Path, *, held: bool) -> Server:
    """A server, its clock held where `held` says, where the owner has declared `agent` and
    `review`; stopped where declaring them fails, so that no server outlives its setup."""
    running = Server(munus, held=held)
    try:
        owner = running.client("owner")
        for rule in RULES:
            owner.act(rule)
    except BaseException:
        running.stop()
        raise
    return running


@pytest.fixture(scope="module")
def server(munus: Path) -> Iterator[Server]:
    """A server of the module's own, on the system's clock."""
    running = started(munus, held=False)
    yield running
    running.stop()


@pytest.fixture(scope="module")
def held(munus: Path) -> Iterator[Server]:
    """A server of the module's own, its clock held."""
    running = started(munus, held=True)
    yield running
    running.stop()


@pytest.fixture
def seats(server: Server) -> tuple[str, str, str]:
    """Ana and bo, each registered at their own seat: ana's name, her seat and bo's."""
    ana, bo = (f"{name}-{uuid.uuid4().hex[:8]}" for name in ("ana", "bo"))
    server.client(ana).register(f"agent/{ana}")
    server.client(bo).register(f"agent/{bo}")
    return ana, f"agent/{ana}", f"agent/{bo}"
