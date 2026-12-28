# SPDX-License-Identifier: Apache-2.0
"""A test's munus: `serve` starts the program, `munus serve`, in development, in memory, on a port
the system picks, with the roles and the limits it is given, and answers once it is ready; a test
then gets a client for each of its agents, moves the clock where it is held, reads the log, and
stops the server.

The program is the one `program` names, else the one `MUNUS_BIN` names, else `munus` on the path,
and only one of the client's own version is started: the version of the `munus-client` installed
where it runs, which PyPI spells `0.1.0a10` where the program says `0.1.0-alpha.10`. It runs in an
empty folder made for it, and is given one variable of the shell's, `PATH`, so that no `MUNUS_`
variable there changes how it serves.

Two things end it: `Served.stop`, which a `with` block calls at its end, and a normal exit of the
process that started it. Each also removes its folder. A process that a signal kills runs no code
as it ends, and leaves the server running and its folder there. A process forked from the one that
started it ends nothing.

The program leads a process group of its own, which a stop signals whole, so that a launcher that
runs munus in that group, as npm's does, ends with the munus it runs. A process that leaves the
group, as a munus given a session of its own does, is not signalled: where it still holds the
program's output, the stop raises `RuntimeError`. Where the process ignores `SIGCHLD`, the system
keeps no program's ending, and each reads as code 0. It runs on Linux and macOS, which munus is
built for.

Of the log this module itself reads four fields, `event`, `api`, `a2a` and `token`, of its first
line, `server.ready`. `Served.log` gives each line as the server wrote it, but for that `token`: the
names and the fields are those of the page of the log's events, `docs/events.md`.
"""

from __future__ import annotations

import atexit
import contextlib
import http.client
import importlib.metadata
import json
import os
import re
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from types import TracebackType
from typing import IO, Any

from .client import Client, refusal
from .errors import NotTheShape, Refused, Unreachable
from .reasons import SettingsRefused
from .server import address

#: The variable that names the program.
VARIABLE = "MUNUS_BIN"

#: The project whose installed metadata holds the client's version.
PROJECT = "munus-client"

#: The longest the program takes to say its version, in seconds: a busy system may take many over the
#: first run of a new file.
SAYS = 60.0

#: The longest the program takes to say that it is ready, in seconds.
READY = 60.0

#: The longest the program is waited for to end by itself, in seconds: once a stop asks it to, once
#: it begins with anything but `server.ready`, and once a call of its clock finds no server. It is
#: past the ten that a server gives the calls in flight.
ENDS = 15.0

#: The longest a stop waits, once it has killed what is left, for the program to be gone, in seconds,
#: and then again for its output to close.
DIES = 5.0

#: The longest a move of the clock waits for its answer, in seconds: past the ten that the server
#: waits for its courier.
MOVES = 15.0

#: The longest a first line with no end may grow, in bytes: past what munus says of a server in
#: memory. A program that has printed more is no munus.
LONGEST = 65_536

#: The settings that `serve` gives the server, each by the name of its argument, and the variable
#: that the server reads it from, as JSON.
SETTINGS = {"roles": "MUNUS_CHARTER_ROLES", "limits": "MUNUS_CHARTER_LIMITS"}

#: How PyPI spells a version of munus's: three numbers, then none or one of the pre-releases.
SPELLED = re.compile(r"([0-9]+\.[0-9]+\.[0-9]+)(?:(a|b|rc)([0-9]+))?")

#: Each pre-release, as the program spells what PyPI spells so.
PRE_RELEASES = {"a": "alpha", "b": "beta", "rc": "rc"}


def serve(
    program: str | os.PathLike[str] | None = None,
    *,
    held: bool = False,
    roles: list[dict[str, Any]] | None = None,
    limits: dict[str, str] | None = None,
) -> Served:
    """Starts `munus serve` in development, in memory, on a port the system picks, and answers once
    it is ready. `program` is the path of munus: the one `MUNUS_BIN` names where none is given, else
    `munus` on the path. Where `held`, its clock moves only when `Served.moved` moves it.

    `roles` and `limits` are the server's settings `charter.roles` and `charter.limits`, in the forms
    that `munus describe setting <name>` gives: a list of roles, each naming its five fields, and a
    value for each limit's name. The server makes them stand before it is ready, and refuses an
    owner's `rule` of one of them. Where one of the two is not as the server takes it, it raises
    `SettingsRefused`, whose `details` hold the `change` to make; one that JSON has no form for is
    Python's own error, before anything is started; and one larger than the system hands to a
    program is the system's `OSError`, with no server started.

    Raises `RuntimeError` where no program is found, where it is not a munus of the client's own
    version, or where it is not ready, having stopped its process group and removed its folder; it
    says what of the two it could not do.
    """
    return Served(program, held=held, roles=roles, limits=limits)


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

    def __init__(
        self,
        program: str | os.PathLike[str] | None = None,
        *,
        held: bool = False,
        roles: list[dict[str, Any]] | None = None,
        limits: dict[str, str] | None = None,
    ) -> None:
        given = {"roles": roles, "limits": limits}
        settings = {SETTINGS[name]: json.dumps(value, allow_nan=False) for name, value in given.items() if value is not None}
        self._path, named = _checked(program)
        self._held = held
        self._starter = os.getpid()
        self._folder: str | None = None
        self._process: subprocess.Popen[bytes] | None = None
        self._output: _Output | None = None
        atexit.register(self.stop)
        try:
            self._folder = tempfile.mkdtemp(prefix="munus-serve-")
            with tempfile.TemporaryFile() as notes:
                clock = ["--clock", "held"] if held else []
                command = [self._path, "serve", "--port", "0", *clock]
                self._process = _begun(command, subprocess.PIPE, notes, self._folder, settings)
                assert self._process.stdout is not None
                self._output = _Output(self._process.stdout)
                ready = self._ready(self._process, self._output, f"`{self._path}` ({named})", notes)
            self.api, self.a2a, self.token = ready["api"], ready["a2a"], ready["token"]
        except BaseException:
            self.stop()
            raise

    def _ready(
        self, process: subprocess.Popen[bytes], output: _Output, program: str, notes: IO[bytes]
    ) -> dict[str, Any]:
        """What the server says on its first line, `server.ready`. For a program that says no such
        line, raises `RuntimeError` once it has ended, by itself or stopped, and has nothing more to
        say: how it ended where it did so by itself, what its first line was, and the last lines of
        its standard error, `notes`; or, where that line is the server's refusal of a setting,
        `SettingsRefused`."""
        spoke = output.spoke(READY)
        named = bool(output.lines)
        ready = _object(output.line)
        lacks = [f"`{name}`" for name in ("api", "a2a", "token") if not isinstance(ready.get(name), str)]
        if named and not lacks:
            return ready
        alone = _over(process, ENDS if spoke and not named else 0.0)
        left = ""
        try:
            self.stop()
        except (RuntimeError, OSError) as error:
            left = f"\n{error}"
        refused = ready.get("error")
        if isinstance(refused, dict) and refused.get("reason") == SettingsRefused.reason:
            raise _unset(refused, ready.get("fix", ""), left)
        ended = _ending(process.returncode) if alone else ""
        line = _quoted(output.line)
        if named:
            how = f"said `server.ready` and gave no text for {' and '.join(lacks)}"
        elif not spoke:
            how = f"had not said `server.ready` after {READY:.0f} seconds"
            how += f", having printed {line or 'nothing'} on standard output"
        elif output.line:
            how = f"did not say `server.ready` as munus does on its first line, which was {line or 'blank'}"
        elif alone:
            how, ended = f"{ended} before it was ready", ""
        else:
            how = "closed its standard output before it was ready"
        notes.seek(0)
        token = ready.get("token")
        read = token if isinstance(token, str) else ""
        last = [_told(line, read) for line in notes.read().decode(errors="replace").splitlines()[-5:]]
        said = "\n".join(["its last lines on standard error:", *last]) if last else "it wrote nothing on standard error"
        raise RuntimeError(f"{program} {how}{f', and {ended}' if ended else ''}; {said}{left}")

    def client(self, principal: str, **settings: Any) -> Client:
        """A client of the server that holds its token and calls as `principal`, which a server in
        development believes; `settings` are `Client`'s own arguments."""
        return Client(self.api, lambda: self.token, principal=principal, **settings)

    @property
    def log(self) -> list[dict[str, Any]]:
        """The lines of the server's log read so far, in their order, each parsed anew: the first is
        `server.ready`, without its `token`. An act may be answered before its line has come; once a stop
        has returned, each line that the server wrote is there. What is no whole line of a JSON object,
        as a launcher may print, is left out. In a process forked from the one that started the server,
        it stays as it was."""
        lines = [line for line in map(_object, list(self._output.lines if self._output else ())) if line]
        lines[0].pop("token")
        return lines

    def moved(self, to: int) -> int:
        """Moves the held clock forward to `to`, in whole seconds since 1970, and answers the time it
        holds, once its courier has passed there. Raises `ValueError` where `to` is before the time
        it holds, which it leaves as it is; any other refusal of the server's as `Client` raises it;
        `Unreachable` where a server that runs gives no whole answer; and `RuntimeError` where the
        server does not hold its clock, and, in the process that started it, once the server has
        ended, saying how."""
        try:
            now = self._clock(to)
        except Refused:
            now = self.now()
            if not to < now:
                raise
        if now > to:
            raise ValueError(f"the held clock is at {now} and only moves forward: `to` is {to}")
        return now

    def now(self) -> int:
        """The time the held clock holds, in whole seconds since 1970. Raises what `moved` does, but for
        its `ValueError`."""
        return self._clock(0)

    def _clock(self, to: int) -> int:
        """Sends the held clock's move to `to`, and answers the time it then holds: the one it held,
        where `to` is not after it. No proxy that the shell names is asked."""
        if not self._held:
            raise RuntimeError("the server does not hold its clock: it was started without `held=True`")
        if self._process is None:
            raise RuntimeError("the server was stopped, and holds no clock")
        _, host, port = address(self.api)
        calling = http.client.HTTPConnection(host, port, timeout=MOVES)
        try:
            headers = {"authorization": f"Bearer {self.token}", "content-type": "application/json"}
            calling.request("POST", "/v1/clock", json.dumps({"to": str(to)}), headers)
            answer = calling.getresponse()
            body = answer.read()
        except (OSError, http.client.HTTPException) as error:
            raise self._unanswered(self._process, error) from error
        finally:
            calling.close()
        said = _object(body)
        if answer.status != 200 and "reason" in said:
            raise refusal(said)
        if answer.status != 200 or not isinstance(said.get("now"), str):
            other = NotTheShape(answer.status, body)
            # Its own words would ask for the client's URL, which `serve` read and no caller gave.
            other.fix = (
                "See that what answers at `served.api` is the munus that `serve` started: this answer to a call "
                "of its clock is none of its shapes."
            )
            raise other
        return int(said["now"])

    def _unanswered(self, process: subprocess.Popen[bytes], error: Exception) -> Exception:
        """What a call that failed by `error` raises: how the program ended, where it has, and else
        that the server gave no whole answer. A connection refused or dropped may come a moment
        before the end that caused it, which is waited for."""
        longest = 0.0 if isinstance(error, TimeoutError) else ENDS
        if os.getpid() == self._starter and _over(process, longest) and self._output and self._output.over(longest):
            return RuntimeError(f"the server has ended: `{self._path}` {_ending(_reaped(process))}")
        return Unreachable(f"the server gave no whole answer to a call of its clock: {error}")

    def stop(self) -> None:
        """Stops the server, waits for it to end, and removes the empty folder it ran in; stopped
        already, or in a process forked from the one that started it, it does nothing.

        The program's process group is asked to end, and what is left of it is killed: once the
        program has ended and nothing holds its output, or once `ENDS` has passed. Raises
        `RuntimeError`, having done the rest, where a process that left the group still holds the
        output; and where the system does not end the program, which a later stop then tries again,
        as it does after a stop that was interrupted."""
        if os.getpid() != self._starter:
            return
        silent = self._process is None or _ended(self._process, self._output)
        atexit.unregister(self.stop)
        self._process = None
        folder, self._folder = self._folder, None
        if folder is not None:
            try:
                shutil.rmtree(folder)
            except FileNotFoundError:
                if os.path.lexists(folder):
                    raise
        if not silent:
            raise RuntimeError(
                f"`{self._path}` was stopped, and {DIES:.0f} seconds later a process still holds its output: `serve` ends "
                "the process group that the program leads, and no process that left it"
            )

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
        raise RuntimeError(f"`{path}` ({named}) is munus {_line(said)[:200]} and this client is {PROJECT} {version}: {only}")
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
    and what it printed. Whatever ends the wait for it, its process group is ended too."""
    with tempfile.TemporaryFile() as printed, tempfile.TemporaryFile() as notes:
        try:
            process = _begun([path, "--version"], printed, notes)
        except OSError as error:
            return None, f"could not be started: {error.strerror}"
        try:
            alone = _over(process, SAYS)
        finally:
            _reaped(process)
        if not alone:
            return None, f"had not ended after {SAYS:.0f} seconds"
        printed.seek(0)
        notes.seek(0)
        out = printed.read()
        line = _quoted(out.strip() or notes.read())
    result = _object(out).get("result")
    said = result.get("version") if isinstance(result, dict) else None
    how = f"{_ending(process.returncode)}, having printed {line or 'nothing'}"
    return said if isinstance(said, str) and process.returncode == 0 else None, how


class _Output:
    """What the program prints on standard output, read as it comes by a thread of its own, so that
    its log never waits on a full pipe: each whole line of a program whose first is `server.ready`,
    and of any other the first alone, or what had come of it as it passed `LONGEST` or was cut short."""

    def __init__(self, output: IO[bytes]) -> None:
        #: The first line, or what has come of it.
        self.line = b""
        #: Each line that has come whole, without its end: none where the first is no `server.ready`.
        self.lines: list[bytes] = []
        self._spoke = threading.Event()
        self._over = threading.Event()
        threading.Thread(target=self._read, args=(output,), daemon=True).start()

    def _read(self, output: IO[bytes]) -> None:
        kept, rest = True, b""
        with output:
            while came := output.read(65536):
                if not kept:
                    continue
                *whole, rest = (rest + came).split(b"\n")
                if not self._spoke.is_set():
                    self.line = whole[0] + b"\n" if whole else rest
                    if whole or len(rest) > LONGEST:
                        kept = bool(whole) and _object(self.line).get("event") == "server.ready"
                if kept:
                    self.lines += whole
                if whole or not kept:
                    self._spoke.set()
        self._spoke.set()
        self._over.set()

    def spoke(self, longest: float) -> bool:
        """Whether the first line is whole, or the output over, waited for `longest` seconds."""
        return self._spoke.wait(longest)

    def over(self, longest: float) -> bool:
        """Whether no process holds the output any more, waited for `longest` seconds."""
        return self._over.wait(longest)


def _begun(
    command: list[str],
    output: int | IO[bytes],
    notes: IO[bytes],
    folder: str | None = None,
    settings: dict[str, str] | None = None,
) -> subprocess.Popen[bytes]:
    """`command`, begun in `folder`, or here where none is given, in a process group of its own, with
    the variables `settings`, and `PATH` alone of the shell's, its standard output written to `output`, unbuffered where
    it is a pipe, and its standard error to `notes`."""
    return subprocess.Popen(
        command,
        bufsize=0,
        cwd=folder,
        env=({"PATH": os.environ["PATH"]} if "PATH" in os.environ else {}) | (settings or {}),
        stdin=subprocess.DEVNULL,
        stdout=output,
        stderr=notes,
        process_group=0,
    )


def _ended(process: subprocess.Popen[bytes], output: _Output | None) -> bool:
    """Ends the group that `process` leads: asked first, and what is left of it killed once `process`
    has ended and its output is over, or once `ENDS` has passed. Answers whether the output is over."""
    if process.returncode is None:
        last = time.monotonic() + ENDS
        _signalled(process, signal.SIGTERM)
        if _over(process, ENDS) and output is not None:
            output.over(max(0.0, last - time.monotonic()))
        _reaped(process)
    return output is None or output.over(DIES)


def _over(process: subprocess.Popen[bytes], longest: float) -> bool:
    """Whether `process` has ended, waited for `longest` seconds. It is not reaped, so that its
    number, which is its group's too, is given to no other process."""
    last = time.monotonic() + longest
    while not _waits(process):
        if time.monotonic() >= last:
            return False
        time.sleep(0.01)
    return True


def _waits(process: subprocess.Popen[bytes]) -> bool:
    """Whether `process` has ended, and waits to be reaped or was."""
    if process.returncode is not None:
        return True
    try:
        if hasattr(os, "waitid"):
            return os.waitid(os.P_PID, process.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT) is not None
        # Python has no `waitid` on macOS before 3.13.
        ending = select.kevent(process.pid, select.KQ_FILTER_PROC, select.KQ_EV_ADD, select.KQ_NOTE_EXIT)
        with contextlib.closing(select.kqueue()) as queue:
            return bool(queue.control([ending], 1, 0))
    except (ChildProcessError, ProcessLookupError):
        # The test's process reaped it elsewhere, or has the system do so.
        return True


def _reaped(process: subprocess.Popen[bytes]) -> int:
    """Kills what is left of the group that `process` leads, reaps `process`, and answers the code it
    ended with: its own, where it had ended. Raises `RuntimeError` where the system does not end it."""
    if process.returncode is None:
        _signalled(process, signal.SIGKILL)
    try:
        return process.wait(DIES)
    except subprocess.TimeoutExpired:
        raise RuntimeError(
            f"`{process.args[0]}` still runs {DIES:.0f} seconds after `serve` asked the system to kill its process group"
        ) from None


def _signalled(process: subprocess.Popen[bytes], sent: signal.Signals) -> None:
    """Sends `sent` to the group that `process` leads; a group that has ended is sent nothing,
    which macOS answers `EPERM` while its leader is not yet waited for."""
    try:
        os.killpg(process.pid, sent)
    except (ProcessLookupError, PermissionError):
        pass


def _object(text: bytes) -> dict[str, Any]:
    """The JSON object `text` is; an empty one where it is none."""
    try:
        read = json.loads(text)
    except (ValueError, RecursionError):
        return {}
    return read if isinstance(read, dict) else {}


def _unset(refused: dict[str, Any], fix: str, left: str) -> Refused:
    """The refusal of a setting, `refused`, as the client raises one, with a note of the change that
    the server asks for, and of what a stop left, `left`."""
    raised = refusal({**refused, "title": refused.get("message", ""), "fix": fix})
    given = " and ".join(f"`{name}` as `{variable}`" for name, variable in SETTINGS.items())
    raised.add_note(f"`serve` gives {given}: {raised.details.get('change')}")
    if left:
        raised.add_note(left.strip())
    return raised


def _ending(code: int) -> str:
    """How a process that ended with `code` ended, as `subprocess` gives one."""
    return f"ended with code {code}" if code >= 0 else f"was ended by signal {-code}"


def _line(text: str) -> str:
    """The first line of `text` that is not blank."""
    return next((line.strip() for line in text.splitlines() if line.strip()), "")


def _quoted(printed: bytes) -> str:
    """The first line of `printed` that is not blank, as an error tells it, cut to 200 characters."""
    line = _line(printed.decode(errors="replace"))
    told = _told(line)
    return f"`{line[:200]}`" if line and told == line else told


def _told(line: str, token: str = "") -> str:
    """`line` as an error tells it: itself, or, where it may hold the server's token, why it is not
    repeated: it names `server.ready`, or `token` in any case, or holds `token`, the server's where it
    was read. A line that holds a token not yet read, and names neither, is told as any other is."""
    if "server.ready" in line:
        return "(a line that names `server.ready`, not repeated as it may hold the token)"
    if "token" in line.lower() or (token and token in line):
        return "(a line that names `token`, not repeated as it may hold the token)"
    return line
