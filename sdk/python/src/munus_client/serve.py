# SPDX-License-Identifier: Apache-2.0
"""A test's munus: `serve` starts the program, `munus serve`, in development, in memory, on a port
the system picks, and answers once it is ready; a test then gets a client for each of its agents,
moves the clock where it is held, and stops the server.

The program is the one `program` names, else the one `MUNUS_BIN` names, else `munus` on the path,
and only one of the client's own version is started: the version this package was installed at,
which PyPI spells `0.1.0a10` where the program says `0.1.0-alpha.10`. It runs in an empty folder
made for it, and is given one variable of the shell's, `PATH`, so that no `MUNUS_` variable there
changes how it serves.

Two things end it: `Served.stop`, which a `with` block calls at its end, and a normal exit of the
process that started it. Each also removes its folder. A process that a signal kills runs no code
as it ends, and leaves the server running.

The program runs in a process group of its own, which a stop signals whole, so that a launcher
that runs munus, as npm's does, ends with the munus it runs. It runs on Linux and macOS, which
munus is built for.
"""

from __future__ import annotations

import atexit
import http.client
import importlib.metadata
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
from types import TracebackType
from typing import IO, Any

from .client import Client, refusal
from .errors import NotTheShape
from .server import address

#: The variable that names the program.
VARIABLE = "MUNUS_BIN"

#: The project whose installed metadata holds the client's version.
PROJECT = "munus-client"

#: The longest the program takes to say its version, in seconds: a busy system may take many over the
#: first run of a new file.
SAYS = 60.0

#: The longest a stop waits for the program to end by itself, in seconds: past the ten that a
#: server gives the calls in flight.
ENDS = 15.0

#: The longest a move of the clock waits for its answer, in seconds: past the ten that the server
#: waits for its courier.
MOVES = 15.0

#: How PyPI spells a version of munus's: three numbers, then none or one of the pre-releases.
SPELLED = re.compile(r"([0-9]+\.[0-9]+\.[0-9]+)(?:(a|b|rc)([0-9]+))?")

#: Each pre-release, as the program spells what PyPI spells so.
PRE_RELEASES = {"a": "alpha", "b": "beta", "rc": "rc"}


def serve(program: str | os.PathLike[str] | None = None, *, held: bool = False) -> Served:
    """Starts `munus serve` in development, in memory, on a port the system picks, and answers once
    it is ready. `program` is the path of munus: the one `MUNUS_BIN` names where none is given, else
    `munus` on the path. Where `held`, its clock moves only when `Served.moved` moves it.

    Raises `RuntimeError`, having stopped what it started and removed its folder, where no program
    is found, where it is not a munus of the client's own version, or where it is not ready.
    """
    return Served(program, held=held)


class Served:
    """A running `munus serve`, in development, as `serve` starts it; a context manager, which stops
    it at the block's end."""

    api: str
    """The URL of its HTTP API, which a `Client` is made with."""

    a2a: str
    """The URL of its A2A edge."""

    token: str
    """The credential it issued at its start, which it takes for any principal in development: for a
    runtime that is handed a URL and a token."""

    def __init__(self, program: str | os.PathLike[str] | None = None, *, held: bool = False) -> None:
        path, named = _checked(program)
        self._held = held
        self._folder = tempfile.TemporaryDirectory(prefix="munus-serve-")
        self._process: subprocess.Popen[bytes] | None = None
        self._reading: threading.Thread | None = None
        atexit.register(self.stop)
        try:
            with tempfile.TemporaryFile() as notes:
                clock = ["--clock", "held"] if held else []
                self._process = _begun([path, "serve", "--port", "0", *clock], notes, self._folder.name)
                ready = self._ready(self._process, f"`{path}` ({named})", notes)
            self.api, self.a2a, self.token = ready["api"], ready["a2a"], ready["token"]
        except BaseException:
            self.stop()
            raise

    def _ready(self, process: subprocess.Popen[bytes], program: str, notes: IO[bytes]) -> dict[str, Any]:
        """What the server says on its first line, `server.ready`; every later line is then read as
        it comes, so that its log never waits on a full pipe. Raises `RuntimeError` for a program
        that ends first, or says something else, with the last lines of its standard error, `notes`."""
        assert process.stdout is not None
        first = process.stdout.readline()
        self._reading = threading.Thread(target=_drained, args=(process.stdout,), daemon=True)
        self._reading.start()
        ready = _object(first)
        if ready.get("event") == "server.ready":
            return ready
        how = "did not say `server.ready` on its first line"
        if not first:
            try:
                how = f"{_ending(process.wait(ENDS))} before it was ready"
            except subprocess.TimeoutExpired:
                how = "closed its standard output before it was ready"
        notes.seek(0)
        last = notes.read().decode(errors="replace").splitlines()[-5:]
        said = "\n".join(["its last lines on standard error:", *last]) if last else "it wrote nothing on standard error"
        raise RuntimeError(f"{program} {how}; {said}")

    def client(self, principal: str | None = None, **settings: Any) -> Client:
        """A client of the server as `principal`, holding its token; `settings` are `Client`'s own
        arguments. With no principal it states none, and the server refuses each of its calls, as
        development takes a caller to be who it says it is."""
        return Client(self.api, lambda: self.token, principal=principal, **settings)

    def moved(self, to: int) -> int:
        """Moves the held clock forward to `to`, in the store's seconds, and answers the time it
        holds, once its courier has passed there. Raises `ValueError` where `to` is
        before the time it holds, which it leaves as it is, and `RuntimeError` where the server does
        not hold its clock."""
        now = self._clock(to)
        if now > int(to):
            raise ValueError(f"the held clock is at {now} and only moves forward: `to` is {to}")
        return now

    def now(self) -> int:
        """The time the held clock holds, in the store's seconds. Raises `RuntimeError` where the
        server does not hold its clock."""
        return self._clock(0)

    def _clock(self, to: int) -> int:
        """Sends the held clock's move to `to`, and answers the time it then holds: the one it held,
        where `to` is not after it. No proxy that the shell names is asked."""
        if not self._held:
            raise RuntimeError("the server does not hold its clock: it was started without `held=True`")
        _, host, port = address(self.api)
        calling = http.client.HTTPConnection(host, port, timeout=MOVES)
        try:
            headers = {"authorization": f"Bearer {self.token}", "content-type": "application/json"}
            calling.request("POST", "/v1/clock", json.dumps({"to": str(to)}), headers)
            answer = calling.getresponse()
            body = answer.read()
        finally:
            calling.close()
        said = _object(body)
        if answer.status != 200 and "reason" in said:
            raise refusal(said)
        if answer.status != 200 or not isinstance(said.get("now"), str):
            raise NotTheShape(answer.status, body)
        return int(said["now"])

    def stop(self) -> None:
        """Stops the server, waits for it to end, and removes the empty folder it ran in; stopped
        already, it does nothing."""
        atexit.unregister(self.stop)
        process, self._process = self._process, None
        if process is not None:
            _ended(process, self._reading)
        self._folder.cleanup()

    def __enter__(self) -> Served:
        return self

    def __exit__(
        self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None
    ) -> None:
        self.stop()


def _checked(program: str | os.PathLike[str] | None) -> tuple[str, str]:
    """The program's path, whole, and what named it, once it has said that it is a munus of the
    client's own version. Raises `RuntimeError` for a client with no version, or one no munus has;
    for a program that is not found; and for one that says no version, or another."""
    if sys.platform == "win32":
        raise RuntimeError("munus has no build for Windows: `serve` runs on Linux and macOS")
    try:
        version = importlib.metadata.version(PROJECT)
    except importlib.metadata.PackageNotFoundError:
        raise RuntimeError(
            "this `munus_client` was imported from files that are not installed, so it has no version to match a "
            "munus to: `serve` needs `munus-client` installed from a release, which states one"
        ) from None
    own = _spelled(version)
    if own is None:
        raise RuntimeError(
            f"this client is {PROJECT} {version}, and no version of munus is spelled so: `serve` starts only the munus "
            "of the client's own version"
        )
    path, named = _found(program)
    said, how = _version(path)
    only = f"`serve` starts only the munus of the client's own version, {own}"
    if said is None:
        raise RuntimeError(f"`{path}` ({named}) did not say a version of munus: run with `--version`, it {how}; {only}")
    if said != own:
        raise RuntimeError(f"`{path}` ({named}) is munus {_line(said)} and this client is {PROJECT} {version}: {only}")
    return path, named


def _spelled(version: str) -> str | None:
    """`version`, as PyPI spells it, as the program spells it; none where munus has no such one."""
    read = SPELLED.fullmatch(version)
    if read is None:
        return None
    numbers, pre_release, count = read.groups()
    return numbers if pre_release is None else f"{numbers}-{PRE_RELEASES[pre_release]}.{count}"


def _found(program: str | os.PathLike[str] | None) -> tuple[str, str]:
    """The path of munus, whole, and what named it: `program`, else `MUNUS_BIN`, else the path.
    Raises `RuntimeError` where no file is there."""
    named, given = "`program`", program
    if given is None:
        named, given = f"`{VARIABLE}`", os.environ.get(VARIABLE) or None
    if given is not None:
        path = os.path.abspath(os.fspath(given))
        if not os.path.isfile(path):
            raise RuntimeError(f"{named} names `{path}`, and `serve` finds no file there: it is the path of the munus to start")
        return path, f"from {named}"
    found = shutil.which("munus")
    if found is None:
        raise RuntimeError(
            f"no `munus` on the path: install munus, or name the program with `{VARIABLE}` or `program`"
        )
    return os.path.abspath(found), "from the path"


def _version(path: str) -> tuple[str | None, str]:
    """The version that the program at `path` says it is, none where it says none, and how it ended
    and what it printed."""
    try:
        process = _begun([path, "--version"], subprocess.PIPE)
    except OSError as error:
        return None, f"could not be started: {error.strerror}"
    try:
        out, notes = process.communicate(timeout=SAYS)
    except subprocess.TimeoutExpired:
        _signalled(process, signal.SIGKILL)
        process.communicate()
        return None, f"had not ended after {SAYS:.0f} seconds"
    result = _object(out).get("result")
    said = result.get("version") if isinstance(result, dict) else None
    printed = _line((out.strip() or notes).decode(errors="replace"))
    how = f"{_ending(process.returncode)}, having printed {f'`{printed}`' if printed else 'nothing'}"
    return said if isinstance(said, str) and process.returncode == 0 else None, how


def _begun(command: list[str], notes: int | IO[bytes], folder: str | None = None) -> subprocess.Popen[bytes]:
    """`command`, begun in `folder`, or here where none is given, in a process group of its own, with
    `PATH` alone of the shell's variables, its standard error written to `notes`."""
    return subprocess.Popen(
        command,
        cwd=folder,
        env={"PATH": os.environ["PATH"]} if "PATH" in os.environ else {},
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=notes,
        process_group=0,
    )


def _ended(process: subprocess.Popen[bytes], reading: threading.Thread | None) -> None:
    """Ends the group that `process` leads: asked first, and killed where any of it still runs, or
    still holds the output that `reading` reads, once `ENDS` has passed."""
    if process.returncode is None:
        _signalled(process, signal.SIGTERM)
    if reading is not None:
        reading.join(ENDS)
    try:
        process.wait(ENDS)
        left = reading is not None and reading.is_alive()
    except subprocess.TimeoutExpired:
        left = True
    if left:
        _signalled(process, signal.SIGKILL)
        process.wait()
        if reading is not None:
            reading.join()
    if process.stdout is not None:
        process.stdout.close()


def _signalled(process: subprocess.Popen[bytes], sent: signal.Signals) -> None:
    """Sends `sent` to the group that `process` leads; a group that has ended is sent nothing,
    which macOS answers `EPERM` while its leader is not yet waited for."""
    try:
        os.killpg(process.pid, sent)
    except (ProcessLookupError, PermissionError):
        pass


def _drained(output: IO[bytes]) -> None:
    """Reads `output` to its end, and keeps nothing of it."""
    for _ in output:
        pass


def _object(text: bytes) -> dict[str, Any]:
    """The JSON object `text` is; an empty one where it is none."""
    try:
        read = json.loads(text)
    except ValueError:
        return {}
    return read if isinstance(read, dict) else {}


def _ending(code: int) -> str:
    """How a process that ended with `code` ended, as `subprocess` gives one."""
    return f"ended with code {code}" if code >= 0 else f"was ended by signal {-code}"


def _line(text: str) -> str:
    """The first line of `text` that is not blank, cut to 200 characters."""
    return next((line.strip()[:200] for line in text.splitlines() if line.strip()), "")
