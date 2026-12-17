# SPDX-License-Identifier: Apache-2.0
"""What the example's tests run it against: `munus serve` itself, in development, in a folder of
its own, on ports the system chooses on 127.0.0.1, with no variable of the caller's. The program is
the one `MUNUS_BIN` names, or the one `cargo build -p munus` makes from this repository; the tests
call it `munus`, as the page does, from a folder of their own put first on `PATH`."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

#: The example's folder.
EXAMPLE = Path(__file__).resolve().parents[1]

#: The repository's root.
ROOT = EXAMPLE.parents[1]

#: The example's program, as the page runs it with `uv run`.
CLIENT = EXAMPLE / "client.py"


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
        if message.get("reason") == "compiler-artifact" and message.get("target", {}).get("name") == "munus":
            if message.get("executable"):
                return Path(message["executable"])
    raise RuntimeError(f"`cargo build -p munus` named no program: {built.stderr}")


class Served:
    """`munus serve --data ./data --port 0` in a folder of its own, which the page's commands run
    in, with its own state for the sessions they start; stopped by `stop`."""

    def __init__(self, munus: Path) -> None:
        self.folder = tempfile.TemporaryDirectory()
        here = Path(self.folder.name)
        (here / "bin").mkdir()
        (here / "bin" / "munus").symlink_to(munus)
        (here / "state").mkdir()
        self.env = {
            "PATH": os.pathsep.join([str(here / "bin"), "/usr/bin", "/bin"]),
            "HOME": str(here),
            "XDG_STATE_HOME": str(here / "state"),
        }
        self.process = subprocess.Popen(
            ["munus", "serve", "--data", "./data", "--port", "0"],
            cwd=here,
            env=self.env,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
        )
        try:
            assert self.process.stdout is not None
            ready = json.loads(self.process.stdout.readline())
            assert ready["event"] == "server.ready", ready
        except BaseException:
            self.stop()
            raise
        self.here = here
        self.api: str = ready["api"]
        self.a2a: str = ready["a2a"]
        self.port = self.api.rsplit(":", 1)[1]

    def munus(self, *args: str, key: str | None = None) -> dict[str, object]:
        """Runs `munus <args>` in the server's folder, as the session at `key` where one is
        given, and returns what it printed; it must have done what it was asked."""
        env = {**self.env, "MUNUS_KEY": key} if key else self.env
        ran = subprocess.run(["munus", *args], cwd=self.here, env=env, capture_output=True, text=True, timeout=60)
        printed = json.loads(ran.stdout)
        assert printed.get("ok") is True, printed
        return printed

    def opened(self, *, key: str = "bob") -> str:
        """Declares `agent` and `a2a` as the page does, and registers `key` at `agent/<key>`; the
        URL of its agent over A2A."""
        for role in ("agent", "a2a"):
            self.munus("rule", role, "--data", "./data", "--port", self.port, "--eligible", "any", "--scope", "key")
        self.munus("register", "--data", "./data", "--port", self.port, key=key)
        return f"{self.a2a}/a2a/dev/agent/{key}"

    def client(self, *args: str) -> dict[str, object]:
        """Runs the example, `client.py <args>`, with the server's token, in this interpreter;
        what it printed, which must be one line of JSON."""
        ran = subprocess.run(
            [sys.executable, str(CLIENT), *args, "--token-file", "data/token"],
            cwd=self.here,
            env=self.env,
            capture_output=True,
            text=True,
            timeout=60,
        )
        (line,) = ran.stdout.splitlines()
        return json.loads(line)

    def stop(self) -> None:
        """Stops the server, and removes its folder."""
        self.process.terminate()
        self.process.wait(timeout=10)
        if self.process.stdout is not None:
            self.process.stdout.close()
        self.folder.cleanup()
