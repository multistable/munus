# SPDX-License-Identifier: Apache-2.0
"""What the example's tests run it against: `munus serve` itself, in development, in a folder of
its own, on ports the system chooses on 127.0.0.1, with no variable of the caller's. The program is
the one `MUNUS_BIN` names, or the one `cargo build -p munus` makes from this repository; the tests
call it `munus`, as the page does, from a folder of their own put first on `PATH`."""

from __future__ import annotations

import json
import os
import re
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

#: The page whose sessions the examples' suites run.
PAGE = ROOT / "docs" / "a2a.md"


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


#: The fences a session's section may hold: what a person types, and what the page shows it print.
FENCES = ("sh", "json")


def fenced(page: str, heading: str, language: str) -> list[str]:
    """Every block in `language` of the page's section under `heading`, as `## Try it`, in order:
    up to the next heading of its level or above. A block of the section fenced otherwise than
    `FENCES` says is refused, naming its fence, since no suite would read it."""
    level = len(heading.split(" ", 1)[0])
    under = page.split(f"\n{heading}\n", 1)[1]
    under = re.split(rf"\n#{{1,{level}}} ", under, maxsplit=1)[0]
    blocks = re.findall(r"```([^\n]*)\n(.*?)```", under, flags=re.DOTALL)
    unread = [fence for fence, _ in blocks if fence not in FENCES]
    if unread:
        raise ValueError(
            f"`{heading}` holds a block fenced `{unread[0]}`, which no suite reads: fence it `sh` or `json`."
        )
    return [block for fence, block in blocks if fence == language]


def section(page: str, heading: str) -> list[str]:
    """Every `sh` block of the page's section under `heading`: what a person types."""
    return fenced(page, heading, "sh")


def shown(page: str, heading: str) -> list[list[str]]:
    """Every `json` block of the page's section under `heading`, each as its lines: what the page
    shows its commands print."""
    return [block.splitlines() for block in fenced(page, heading, "json")]


def documents(printed: str) -> list[str]:
    """Each JSON document that `printed` holds, as it was printed, in order. A line that is not
    JSON is no document; a document with no newline after it, as `curl` prints a card, is cut from
    the one printed after it."""
    reader = json.JSONDecoder()
    found = []
    for line in printed.splitlines():
        at = 0
        while line.startswith("{", at):
            try:
                end = reader.raw_decode(line, at)[1]
            except json.JSONDecodeError:
                break
            found.append(line[at:end])
            at = end
    return found


def rewritten(blocks: list[str], served: Served, binding: str) -> str:
    """The page's session as one script, with what the test changes, and nothing else: the block
    that starts the server left out, since the test started it; the API's port that a session's
    start and a rule reach, and the A2A address, the ones the server took; `uv run client.py` this
    interpreter running the example; and, over HTTP+JSON, each call of the example given
    `--binding HTTP+JSON`."""
    (serve,) = [block for block in blocks if block.startswith("munus serve")]
    script = "".join(block for block in blocks if block != serve)
    script = script.replace("--data ./data", f"--data ./data --port {served.port}")
    script = script.replace("http://127.0.0.1:7118", served.a2a)
    called = f"{sys.executable} {CLIENT} \\1"
    if binding == "HTTP+JSON":
        called += " --binding HTTP+JSON"
    return re.sub(r"uv run client\.py (\S+)", lambda found: found.expand(called), script)


def pattern(line: str, served: Served) -> re.Pattern[str]:
    """A line the page shows, as a printed document must match it whole: `…` stands for any text,
    and the server's addresses for those the page names, as `rewritten` puts them."""
    named = line.replace("http://127.0.0.1:7117", served.api).replace("http://127.0.0.1:7118", served.a2a)
    return re.compile(".*".join(re.escape(part) for part in named.split("…")))


def unprinted(page: list[list[str]], printed: list[str], served: Served) -> list[str]:
    """Each block of `page`, as `shown` gives them, that `printed`, as `documents` gives it, does
    not hold, in order: a block's lines, each its `pattern`, must match documents one after
    another, after those the block before it matched."""
    unmatched, after = [], 0
    for block in page:
        patterns = [pattern(line, served) for line in block]
        starts = [
            start
            for start in range(after, len(printed) - len(patterns) + 1)
            if all(
                each.fullmatch(document)
                for each, document in zip(patterns, printed[start : start + len(patterns)], strict=True)
            )
        ]
        if starts:
            after = starts[0] + len(patterns)
        else:
            unmatched.append("\n".join(block))
    return unmatched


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
            line = self.process.stdout.readline().decode().rstrip("\n")
            ready = json.loads(line)
            assert ready["event"] == "server.ready", ready
        except BaseException:
            self.stop()
            raise
        self.here = here
        #: Its first line, `server.ready`, as it printed it.
        self.ready = line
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
        self.munus("register", "--role", "agent", "--data", "./data", "--port", self.port, key=key)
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
