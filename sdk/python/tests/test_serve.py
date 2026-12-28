# SPDX-License-Identifier: Apache-2.0
"""A test's munus, `munus_client.serve`: the program found and held to the client's own version, a
client for each agent, its roles and its limits, the held clock, its log, and a stop that leaves
nothing. A program that is no such
munus is a script here, which says a version and then does what the test tells it to."""

from __future__ import annotations

import io
import json
import os
import select
import shutil
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from collections.abc import Callable, Iterator
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest
import stamped
from taker import Taker

from munus_client import MunusError
from munus_client.errors import NotTheShape, Unreachable
from munus_client.reasons import Burst, Chartered, LimitChartered, SettingsRefused
from munus_client.serve import Served, _Output, serve

#: The program's version and the client's, as PyPI spells it.
OWN, CLIENT = stamped.versions()

#: The client's package, which the suite reads from here.
PACKAGE = Path(__file__).resolve().parents[1] / "src" / "munus_client"

#: How each refusal of a program ends: what `serve` starts.
ONLY = f"`serve` starts only the munus of the client's own version, {OWN}"

#: What a munus of the client's version prints for `--version`.
SAYS = json.dumps({"ok": True, "command": "describe", "args": {"version": True}, "result": {"version": OWN}})

#: A shell's text that says, as munus does, that it is ready, at an address where nothing listens.
READY = """echo '{"event":"server.ready","api":"http://127.0.0.1:9","a2a":"http://127.0.0.1:9","token":"t"}'"""

#: A shell's text that keeps the number of the process that runs it, and one that then runs on.
KEEPS, RUNS_ON = 'echo $$ > "$0.pid"', "exec sleep 60"

#: A shell's text that says, by a file, that it wrote all it does: `begun` waits for it.
WROTE = 'touch "$0.wrote"'

#: Starts a server in a process that installed the package in the folder it is given, says whether
#: the server answers, and does what the test appends.
ELSEWHERE = """
import sys, urllib.request
sys.path.insert(0, sys.argv[1])
from munus_client.serve import serve
served = serve()
print(served.api, urllib.request.urlopen(served.api + "/livez").status, flush=True)
"""


@pytest.fixture
def made(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """The folder that temporary folders are made in while the test runs, empty."""
    folder = tmp_path / "made"
    folder.mkdir()
    monkeypatch.setattr(tempfile, "tempdir", str(folder))
    monkeypatch.setenv("TMPDIR", str(folder))
    return folder


@pytest.fixture
def interruptible() -> Iterator[None]:
    """Has an interrupt raise `KeyboardInterrupt` while the test runs, as a shell that runs the suite
    in the background has it ignored."""
    before = signal.signal(signal.SIGINT, signal.default_int_handler)
    yield
    signal.signal(signal.SIGINT, before)


@pytest.fixture
def begun(monkeypatch: pytest.MonkeyPatch) -> list[int]:
    """The number of each process that the test begins, in order, however far the process came. Once
    one is begun, a file beside its program says so, named by the program and that number. One whose
    text holds `WROTE` is begun once it came there, ten seconds at the longest, so that a short wait
    of `serve`'s, which starts then, is never too short for a busy system."""
    numbers: list[int] = []

    class Kept(subprocess.Popen):  # type: ignore[type-arg]
        def __init__(self, *arguments: Any, **settings: Any) -> None:
            super().__init__(*arguments, **settings)
            numbers.append(self.pid)
            Path(f"{self.args[0]}.{self.pid}").touch()
            does = Path(f"{self.args[0]}.does")
            if self.args[1:2] == ["serve"] and does.exists() and WROTE in does.read_text():
                last = time.monotonic() + 10
                while not os.path.exists(f"{self.args[0]}.wrote") and time.monotonic() < last:
                    time.sleep(0.01)

    monkeypatch.setattr(subprocess, "Popen", Kept)
    return numbers


@pytest.fixture(scope="session")
def shell(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """The one program that each of `script`'s is: it runs the shell's text kept beside the name it
    is run by, in `.says` for `--version` and in `.does` for anything else. One file for the run, run
    once here, since a busy macOS may hold the first run of a new program for many seconds, which are
    then no test's own."""
    path = tmp_path_factory.mktemp("shell") / "program"
    path.write_text('#!/bin/sh\nif [ "$1" = --version ]; then\n. "$0.says"\nelse\n. "$0.does"\nfi\n')
    path.chmod(0o755)
    subprocess.run([path], capture_output=True, check=False)
    return path


@pytest.fixture
def script(shell: Path, tmp_path: Path) -> Callable[..., str]:
    """Makes a program that runs the first text for `--version`, and the second for anything else,
    and gives its path."""

    def write(says: str, does: str = 'touch "$0.served"') -> str:
        path = tmp_path / "program"
        path.symlink_to(shell)
        for text, kept in ((says, ".says"), (does, ".does")):
            Path(f"{path}{kept}").write_text(text + "\n")
        return str(path)

    return write


def kept(program: str) -> int:
    """The number of the process that `KEEPS` kept for `program`."""
    return int(Path(program + ".pid").read_text())


def runs(process: int) -> bool:
    """Whether the process `process` still runs, given five seconds to be gone."""
    last = time.monotonic() + 5
    while time.monotonic() < last:
        try:
            os.kill(process, 0)
        except ProcessLookupError:
            return False
        time.sleep(0.01)
    return True


def installed(folder: Path, version: str | None = CLIENT) -> Path:
    """`folder` with the client's package copied in, and the metadata of an install at `version`
    where one is given."""
    shutil.copytree(PACKAGE, folder / "munus_client", ignore=shutil.ignore_patterns("__pycache__"))
    if version is not None:
        stamped.lay(folder, version)
    return folder


def elsewhere(site: Path, code: str, **variables: str) -> subprocess.CompletedProcess[str]:
    """`code`, run by a Python that reads none of the suite's path and nothing installed, in an empty
    folder, with `variables` alone, the package in `site`."""
    empty = site.parent / "empty"
    empty.mkdir()
    return subprocess.run(
        [sys.executable, "-I", "-S", "-B", "-c", code, str(site)],
        cwd=empty,
        env=variables,
        capture_output=True,
        text=True,
        timeout=60,
    )


def answers(api: str) -> bool:
    """Whether a server answers at `api`."""
    try:
        with urllib.request.urlopen(api + "/livez", timeout=5) as answer:
            return answer.status == 200
    except OSError:
        return False


@pytest.mark.parametrize("way", ["MUNUS_BIN", "the path", "a relative path"])
def test_an_installed_client_serves_munus_with_no_repository(munus: Path, tmp_path: Path, way: str) -> None:
    """The helper is the package's own: installed, it starts munus from a folder that holds nothing.

    Scenario: the package and an install's metadata, copied to a folder of their own; a Python that
    reads only that folder, in an empty one, starts a server and ends, never stopping it. The
    program is named by `MUNUS_BIN`, whole or from that folder, or is `munus` on the path.

    Expected behavior:
    - the process ends with 0, having printed the server's address and its answer to `/livez`, 200;
    - once it has ended, nothing answers there.
    """
    site = tmp_path / "site"
    site.mkdir()
    (tmp_path / "bin").mkdir()
    (tmp_path / "bin" / "munus").symlink_to(munus)
    variables = {
        "MUNUS_BIN": {"MUNUS_BIN": str(munus)},
        "the path": {"PATH": str(tmp_path / "bin")},
        "a relative path": {"MUNUS_BIN": "../bin/munus"},
    }[way]

    ran = elsewhere(installed(site), ELSEWHERE, **variables)

    assert ran.returncode == 0, ran.stderr
    api, status = ran.stdout.split()
    assert status == "200"
    assert not answers(api)


@pytest.mark.parametrize(
    ("ending", "code"), [("", 0), ("sys.exit(3)", 3), ("raise KeyboardInterrupt", -2)], ids=["end", "exit", "interrupt"]
)
def test_a_process_that_ends_normally_stops_its_server(
    munus: Path, tmp_path: Path, made: Path, ending: str, code: int
) -> None:
    """A process that starts a server and never stops it ends it, and removes its folder, as it ends
    normally.

    Scenario: a Python starts a server, prints its address, and then ends, exits with 3, or is
    interrupted.

    Expected behavior:
    - the process ends as it would with no server;
    - nothing answers at the address, and no folder is left.
    """
    site = tmp_path / "site"
    site.mkdir()

    ran = elsewhere(installed(site), ELSEWHERE + ending, MUNUS_BIN=str(munus), TMPDIR=str(made))

    assert ran.returncode in (code, 130 if code == -2 else code), ran.stderr
    assert not answers(ran.stdout.split()[0])
    assert list(made.iterdir()) == []


def test_a_program_that_is_not_found_is_said_by_what_named_it(
    tmp_path: Path, made: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A program that is not found is said by what named it and what was looked for.

    Scenario: `program` names a file that is not there, then a folder; `MUNUS_BIN` names a file that
    is not there; and nothing names one, `MUNUS_BIN` empty, the path holding no `munus`.

    Expected behavior:
    - each raises `RuntimeError`, its words asserted whole;
    - no folder is made.
    """
    absent = tmp_path / "munus"
    monkeypatch.setenv("PATH", str(made))

    def said(**given: str) -> str:
        with pytest.raises(RuntimeError) as refused:
            serve(**given)
        return str(refused.value)

    by_argument = [said(program=str(absent)), said(program=str(tmp_path))]
    monkeypatch.setenv("MUNUS_BIN", str(absent))
    by_variable = said()
    monkeypatch.setenv("MUNUS_BIN", "")
    by_path = said()

    ends = "and `serve` finds no file there: it is the path of the munus to start"
    assert by_argument == [f"`program` names `{absent}`, {ends}", f"`program` names `{tmp_path}`, {ends}"]
    assert by_variable == f"`MUNUS_BIN` names `{absent}`, {ends}"
    assert by_path == "no `munus` on the path: install munus, or name the program with `MUNUS_BIN` or `program`"
    assert list(made.iterdir()) == []


@pytest.mark.parametrize(
    "other",
    [
        "0.0.1",
        pytest.param(f"{OWN}.1", id="one-more-part"),
        pytest.param(f"{OWN}+build", id="a-build-suffix"),
        pytest.param(CLIENT + ".0", id="pypi-spelling-one-more-part"),
        "0.1.0-dev.3",
        "soon",
    ],
)
def test_a_munus_of_another_version_is_refused(
    script: Callable[..., str], made: Path, monkeypatch: pytest.MonkeyPatch, other: str
) -> None:
    """A munus of any version but the client's own is refused before it serves, whatever its version
    looks like.

    Scenario: `MUNUS_BIN` names a program that says `other` for `--version`: an earlier release, or
    a version of no form that a release has.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole: both versions, what named the
      program, and the version it starts;
    - the program was never run to serve, and no folder is made.
    """
    program = script(f"echo '{json.dumps({'result': {'version': other}})}'")
    monkeypatch.setenv("MUNUS_BIN", program)

    with pytest.raises(RuntimeError) as refused:
        serve()

    assert str(refused.value) == (
        f"`{program}` (from `MUNUS_BIN`) is munus {other} and this client is munus-client {CLIENT}: {ONLY}"
    )
    assert not os.path.exists(program + ".served")
    assert list(made.iterdir()) == []


@pytest.mark.parametrize(
    ("client", "munus_says"),
    [("1.2.0", "1.2.0"), ("1.2.0a10", "1.2.0-alpha.10"), ("1.2.0b1", "1.2.0-beta.1"), ("1.2.0rc2", "1.2.0-rc.2")],
)
def test_each_form_of_a_release_is_known_in_both_spellings(
    script: Callable[..., str], tmp_path: Path, monkeypatch: pytest.MonkeyPatch, client: str, munus_says: str
) -> None:
    """A client starts the munus of its own release, whichever of the forms of a version it has.

    Scenario: the client is installed at `client`, as PyPI spells it, and the program says
    `munus_says`; run to serve, it only marks that it was.

    Expected behavior:
    - the program is run to serve, and `serve` raises for its not being ready alone.
    """
    site = tmp_path / "site"
    site.mkdir()
    stamped.lay(site, client)
    monkeypatch.syspath_prepend(str(site))
    program = script(f"echo '{json.dumps({'result': {'version': munus_says}})}'")

    with pytest.raises(RuntimeError, match="before it was ready"):
        serve(program)

    assert os.path.exists(program + ".served")


def test_a_client_of_a_version_no_munus_has_starts_none(
    script: Callable[..., str], tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A client whose version is none of munus's starts no munus, even one that says the same text.

    Scenario: the client is installed at `0.1.0.post1`, and the program says `0.1.0.post1`.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole, and runs nothing to serve.
    """
    site = tmp_path / "site"
    site.mkdir()
    stamped.lay(site, "0.1.0.post1")
    monkeypatch.syspath_prepend(str(site))
    program = script("""echo '{"result":{"version":"0.1.0.post1"}}'""")

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert str(refused.value) == (
        "this client is munus-client 0.1.0.post1, and no version of munus is spelled so: "
        "`serve` starts only the munus of the client's own version"
    )
    assert not os.path.exists(program + ".served")


#: What a munus older than `--version` prints for it.
OLDER = '{"ok":false,"command":"describe","error":{"code":"usage","reason":"unknown_option"}}'


@pytest.mark.parametrize(
    ("says", "how"),
    [
        ("echo hello; echo again", "ended with code 0, having printed `hello`"),
        (f"echo '{OLDER}'; exit 2", f"ended with code 2, having printed `{OLDER}`"),
        ("echo broken >&2; exit 7", "ended with code 7, having printed `broken`"),
        ("exit 1", "ended with code 1, having printed nothing"),
        ("kill -9 $$", "was ended by signal 9, having printed nothing"),
        (f"echo '{SAYS}'; exit 1", f"ended with code 1, having printed `{SAYS}`"),
        ("""echo '{"result":{"version":1}}'""", """ended with code 0, having printed `{"result":{"version":1}}`"""),
        ("printf 'x%.0s' $(seq 300)", f"ended with code 0, having printed `{'x' * 200}`"),
        (RUNS_ON, "had not ended after 1 seconds"),
    ],
    ids=["another", "older", "error", "silent", "signal", "failed", "number", "long", "hangs"],
)
def test_a_program_that_says_no_version_of_munus_is_refused(
    script: Callable[..., str], made: Path, begun: list[int], monkeypatch: pytest.MonkeyPatch, says: str, how: str
) -> None:
    """A program that says no version of munus is refused before it serves, by how it ended and what
    it printed.

    Scenario: `program` names a script that, run with `--version`, prints something else, is refused
    as an older munus is, fails with a line on standard error or with none, is killed, says the
    client's version and fails, says a number, prints 300 characters, or does not end, the longest
    it may take then a second.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole, what was printed cut to a line of 200
      characters;
    - the program was never run to serve, no folder is made, and the program runs no more.
    """
    if says == RUNS_ON:
        monkeypatch.setattr("munus_client.serve.SAYS", 1.0)
    program = script(says)

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert str(refused.value) == (
        f"`{program}` (from `program`) did not say a version of munus: run with `--version`, it {how}; {ONLY}"
    )
    assert not os.path.exists(program + ".served")
    assert list(made.iterdir()) == []
    assert [runs(process) for process in begun] == [False]


def test_a_program_that_says_its_version_and_leaves_another_running_is_taken_at_its_word(
    script: Callable[..., str]
) -> None:
    """A program that has said its version and ended has said it, whatever it started beside: that is
    ended, and its version is read.

    Scenario: `program` names a script that starts a process which holds its output, says the
    client's version and ends; run to serve, it fails.

    Expected behavior:
    - `serve` raises for its not being ready, its version taken;
    - the process it started runs no more.
    """
    program = script(f"sleep 60 & echo $! > \"$0.pid\"; echo '{SAYS}'", "exit 1")

    with pytest.raises(RuntimeError, match="ended with code 1 before it was ready"):
        serve(program)

    assert not runs(kept(program))


#: A shell's text that keeps its number, interrupts the process that started it, as a person's
#: Ctrl-C does, a second after `begun` says that it is begun, and runs on.
INTERRUPTS = f'{KEEPS}; while [ ! -e "$0.$$" ]; do sleep 0.01; done; sleep 1; kill -INT $PPID; {RUNS_ON}'


@pytest.mark.usefixtures("interruptible", "begun")
@pytest.mark.parametrize("says", [INTERRUPTS, f"echo '{SAYS}'"], ids=["version", "start"])
def test_an_interrupt_of_a_start_leaves_nothing(script: Callable[..., str], made: Path, says: str) -> None:
    """A test interrupted while the program is asked its version, or is waited for to be ready,
    leaves no process and no folder.

    Scenario: a program that interrupts the test as it is run with `--version`, or to serve, and
    runs on in silence.

    Expected behavior:
    - `serve` raises `KeyboardInterrupt`;
    - the program runs no more, and no folder is left.
    """
    program = script(says, INTERRUPTS)

    with pytest.raises(KeyboardInterrupt):
        serve(program)

    assert not runs(kept(program))
    assert list(made.iterdir()) == []


def test_a_file_that_is_no_program_is_refused(tmp_path: Path, made: Path) -> None:
    """A file that the system cannot start is refused, with the system's own words.

    Scenario: `program` names a file that no one may run.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole, and no folder is made.
    """
    program = tmp_path / "program"
    program.write_text("munus")
    program.chmod(stat.S_IRUSR)

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert str(refused.value) == (
        f"`{program}` (from `program`) did not say a version of munus: run with `--version`, it could not be started: "
        f"Permission denied; {ONLY}"
    )
    assert list(made.iterdir()) == []


def test_a_client_that_is_not_installed_starts_nothing(munus: Path, tmp_path: Path) -> None:
    """A client imported from files that no install laid has no version, and starts no munus until it
    is installed.

    Scenario: the package copied to a folder with no metadata; `MUNUS_BIN` names the munus of its
    version; then an install's metadata is laid beside it.

    Expected behavior:
    - with none, `serve` raises `RuntimeError`, its words asserted whole;
    - with it, a server answers.
    """
    site = tmp_path / "site"
    site.mkdir()
    installed(site, None)
    code = ELSEWHERE.replace("served = serve()", "try:\n    served = serve()\nexcept RuntimeError as e:\n    sys.exit(str(e))")

    bare = elsewhere(site, code, MUNUS_BIN=str(munus))
    stamped.lay(site, CLIENT)
    (tmp_path / "empty").rmdir()
    laid = elsewhere(site, code, MUNUS_BIN=str(munus))

    assert bare.stderr.strip() == (
        "this `munus_client` was imported from files that are not installed, so it has no version to match a munus to: "
        "`serve` needs `munus-client` installed from a release, which states one"
    )
    assert (laid.returncode, laid.stdout.split()[1]) == (0, "200"), laid.stderr


def test_a_system_munus_is_not_built_for_is_said(munus: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """On Windows, which munus has no build for, `serve` says so before it looks for a program.

    Scenario: `serve` on a system that Python names `win32`, `program` naming the munus of its version.

    Expected behavior:
    - it raises `RuntimeError`, its words asserted whole.
    """
    monkeypatch.setattr(sys, "platform", "win32")

    with pytest.raises(RuntimeError) as refused:
        serve(munus)

    assert str(refused.value) == "munus has no build for Windows: `serve` runs on Linux and macOS"


@pytest.mark.parametrize(
    ("does", "how"),
    [
        (
            "for i in 1 2 3 4 5 6; do echo line $i >&2; done; exit 3",
            "ended with code 3 before it was ready; its last lines on standard error:\nline 2\nline 3\nline 4\nline 5\nline 6",
        ),
        ("exit 1", "ended with code 1 before it was ready; it wrote nothing on standard error"),
        ("kill -11 $$", "was ended by signal 11 before it was ready; it wrote nothing on standard error"),
        (
            f"echo '{{\"event\":\"other\"}}'; echo why >&2; {WROTE}; {RUNS_ON}",
            "did not say `server.ready` as munus does on its first line, which was `{\"event\":\"other\"}`; "
            "its last lines on standard error:\nwhy",
        ),
        (
            "echo '{\"event\":\"other\"}'; sleep 0.2; echo why >&2; exit 3",
            "did not say `server.ready` as munus does on its first line, which was `{\"event\":\"other\"}`, and ended with code 3; "
            "its last lines on standard error:\nwhy",
        ),
        (
            f"echo '{OLDER}'; exit 5",
            f"did not say `server.ready` as munus does on its first line, which was `{OLDER}`, and ended with code 5; "
            "it wrote nothing on standard error",
        ),
        (
            "echo; kill -9 $$",
            "did not say `server.ready` as munus does on its first line, which was blank, and was ended by signal 9; "
            "it wrote nothing on standard error",
        ),
        (
            f"printf 'x%.0s' $(seq 300); echo; {WROTE}; {RUNS_ON}",
            f"did not say `server.ready` as munus does on its first line, which was `{'x' * 200}`; it wrote nothing on standard error",
        ),
        (
            f"echo '{{\"event\":\"server.ready\",\"api\":\"http://127.0.0.1:9\",\"a2a\":9}}'; {WROTE}; {RUNS_ON}",
            "said `server.ready` and gave no text for `a2a` and `token`; it wrote nothing on standard error",
        ),
        (
            f"{WROTE}; {RUNS_ON}",
            "had not said `server.ready` after 1 seconds, having printed nothing on standard output; "
            "it wrote nothing on standard error",
        ),
        (
            f"echo why >&2; printf half; {WROTE}; {RUNS_ON}",
            "had not said `server.ready` after 1 seconds, having printed `half` on standard output; "
            "its last lines on standard error:\nwhy",
        ),
        (
            f"echo shut >&2; {WROTE}; {RUNS_ON} >&-",
            "closed its standard output before it was ready; its last lines on standard error:\nshut",
        ),
    ],
    ids=[
        *("error", "silent", "crash", "another", "another, then fails", "refuses", "blank", "long", "lacks"),
        *("mute", "half", "shut"),
    ],
)
def test_a_program_that_is_never_ready_is_said_and_leaves_nothing(
    script: Callable[..., str], made: Path, begun: list[int], monkeypatch: pytest.MonkeyPatch, does: str, how: str
) -> None:
    """A program that is not ready is said by how it ended, where it did by itself, by its first line,
    and by the last lines it wrote on standard error, all of them read once it has ended; and it
    leaves no process and no folder.

    Scenario: a program that says the client's version and, run to serve, fails with six lines on
    standard error, fails in silence, or crashes; says another event, then writes why, and runs on
    or fails; refuses its start as munus does; says a blank line and is killed, or one of 300
    characters; says it is ready with no token; says nothing, or half a line; or closes its output.
    One that runs on is waited for once it wrote all it does: a second for its first line, and a
    fifth of one for its end.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole, five lines of standard error at most;
    - its process has ended, and no folder is left.
    """
    program = script(f"echo '{SAYS}'", does)
    if RUNS_ON in does:
        monkeypatch.setattr("munus_client.serve.ENDS", 0.2)
        monkeypatch.setattr("munus_client.serve.READY", 1.0)

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert str(refused.value) == f"`{program}` (from `program`) {how}"
    assert [runs(process) for process in begun] == [False, False]
    assert list(made.iterdir()) == []


#: What munus says once it is ready, its token among it, and what an error says in its place.
SECRET = '{"event":"server.ready","api":"http://127.0.0.1:9","token":"SECRET"'
UNSAID = "(a line that names `server.ready`, not repeated as it may hold the token)"


@pytest.mark.parametrize(
    ("says", "does", "how"),
    [
        (
            f"echo '{SAYS}'",
            f"printf '%s' '{SECRET},\"a2a\":'; {WROTE}; {RUNS_ON}",
            f"had not said `server.ready` after 1 seconds, having printed {UNSAID} on standard output; "
            "it wrote nothing on standard error",
        ),
        (
            f"echo '{SAYS}'",
            f"echo 'note {SECRET}}}'; exit 3",
            f"did not say `server.ready` as munus does on its first line, which was {UNSAID}, and ended with code 3; "
            "it wrote nothing on standard error",
        ),
        (
            f"echo '{SAYS}'",
            f"echo before >&2; echo '{SECRET}}}' >&2; exit 3",
            f"ended with code 3 before it was ready; its last lines on standard error:\nbefore\n{UNSAID}",
        ),
        (
            f"echo '{SECRET}}}'",
            "exit 1",
            f"did not say a version of munus: run with `--version`, it ended with code 0, having printed {UNSAID}; "
            f"{ONLY}",
        ),
    ],
    ids=["half", "text before", "standard error", "version"],
)
def test_a_line_that_may_hold_the_token_is_not_repeated(
    script: Callable[..., str], begun: list[int], monkeypatch: pytest.MonkeyPatch, says: str, does: str, how: str
) -> None:
    """No error repeats a line that names `server.ready`, which may hold the server's token, however
    the program came to say it.

    Scenario: a program that says half of munus's ready line and runs on; the line with text before
    it; the line on standard error; or the line for `--version`.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole, with no token in them.
    """
    if WROTE in does:
        monkeypatch.setattr("munus_client.serve.READY", 1.0)
    program = script(says, does)

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert "SECRET" not in str(refused.value)
    assert str(refused.value) == f"`{program}` (from `program`) {how}"


#: What an error says in place of a line that names `token`, or holds the server's.
UNTOLD = "(a line that names `token`, not repeated as it may hold the token)"


@pytest.mark.parametrize(
    ("does", "how"),
    [
        (
            "echo before >&2; echo '  Token: MADE-UP' >&2; exit 3",
            f"ended with code 3 before it was ready; its last lines on standard error:\nbefore\n{UNTOLD}",
        ),
        (
            "echo 'token: MADE-UP'; exit 3",
            f"did not say `server.ready` as munus does on its first line, which was {UNTOLD}, and ended with code 3; "
            "it wrote nothing on standard error",
        ),
        (
            """echo '{"event":"server.ready","api":"http://127.0.0.1:9","token":"MADE-UP"}'; """
            f"echo before >&2; echo 'given MADE-UP' >&2; {WROTE}; {RUNS_ON}",
            f"said `server.ready` and gave no text for `a2a`; its last lines on standard error:\nbefore\n{UNTOLD}",
        ),
    ],
    ids=["standard error", "first line", "the server's"],
)
def test_a_line_that_names_a_token_or_holds_the_server_s_is_not_repeated(
    script: Callable[..., str], begun: list[int], does: str, how: str
) -> None:
    """No error repeats a line that names `token`, in any case, nor one that holds the token that the
    program gave, as munus's own form for people and a launcher may write it.

    Scenario: a program that says a token on standard error, or on its first line, and fails with 3;
    or one whose ready line gives a token and no `a2a`, and which then writes that token on a line
    that does not name it, and runs on.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole, with no token in them.
    """
    program = script(f"echo '{SAYS}'", does)

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert "MADE-UP" not in str(refused.value)
    assert str(refused.value) == f"`{program}` (from `program`) {how}"


def test_a_program_that_removed_its_folder_is_still_said(script: Callable[..., str], made: Path) -> None:
    """A program that is not ready is said in full where it removed the folder it ran in.

    Scenario: a program that removes its folder, says another line, writes why and fails with 3.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole: the first line, the code, and why.
    """
    program = script(f"echo '{SAYS}'", 'rmdir "$PWD"; echo gone; echo why >&2; exit 3')

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert str(refused.value) == (
        f"`{program}` (from `program`) did not say `server.ready` as munus does on its first line, which was `gone`, and ended with "
        "code 3; its last lines on standard error:\nwhy"
    )
    assert list(made.iterdir()) == []


def test_a_program_whose_folder_cannot_be_removed_is_still_said(script: Callable[..., str], made: Path) -> None:
    """A program that is not ready is said in full where its folder cannot be removed, and so is that.

    Scenario: a program that puts a file where its folder was, writes why and fails with 3.

    Expected behavior:
    - `serve` raises `RuntimeError`, which gives the code, why, and the system's error for the folder.
    """
    program = script(f"echo '{SAYS}'", 'rmdir "$PWD"; echo file > "$PWD"; echo why >&2; exit 3')

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    [left] = made.iterdir()
    said, why, unremoved = str(refused.value).split("\n")
    assert said == f"`{program}` (from `program`) ended with code 3 before it was ready; its last lines on standard error:"
    assert why == "why"
    assert unremoved.endswith(f"Not a directory: '{left}'")


def test_a_test_has_a_client_for_each_of_its_agents(munus: Path) -> None:
    """A client of the server acts as the principal it is given, with no credential handed over, and
    none is made without one.

    Scenario: a server where the owner has declared `agent`, open to any principal; ana sends bo a
    task, which he takes and answers. A client is asked for with no principal. A runtime is
    handed the server's URL and its token, and reads ana's seat as her, over HTTP.

    Expected behavior:
    - ana's wait gives bo's answer;
    - the client with no principal is a `TypeError`;
    - the runtime is answered 200.
    """
    with serve(munus) as served:
        served.client("owner").rule("agent", eligible="any", scope="key")
        ana, bo = served.client("ana", deadline=5.0), served.client("bo")
        ana.register("agent/ana")
        bo.register("agent/bo")
        task = ana.send("agent/ana", "agent/bo", "status?")["opened"][0]["fact"]
        bo.take("agent/bo", task)
        bo.answer("agent/bo", task, "all well")
        waited = ana.wait_task("agent/ana", task)
        with pytest.raises(TypeError, match="principal"):
            served.client()  # type: ignore[call-arg]
        reading = urllib.request.Request(
            served.api + "/v1/spaces/dev/reads",
            data=json.dumps({"as": {"seat": "agent/ana"}, "of": {"seat": "agent/ana"}}).encode(),
            headers={"authorization": f"Bearer {served.token}", "munus-principal": "ana", "content-type": "application/json"},
        )
        with urllib.request.urlopen(reading, timeout=5) as read:
            status = read.status

    assert waited["answer"]["text"] == "all well"
    assert ana.deadline == 5.0
    assert status == 200


def test_a_held_clock_moves_only_when_a_test_moves_it(munus: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """A held clock moves forward to where a test moves it, and stands still otherwise; a move to
    the past is refused, and moves nothing.

    Scenario: a server whose clock is held, in a shell that names a proxy where nothing listens; the
    clock moved a minute on, to the same time again, then to ten seconds before, and to -1, which
    the server takes for no time.

    Expected behavior:
    - each of the two moves answers the time moved to, and the clock holds it after;
    - the others raise `ValueError`, its words asserted whole, and the clock holds what it held.
    """
    for name in ("http_proxy", "HTTP_PROXY", "all_proxy"):
        monkeypatch.setenv(name, "http://127.0.0.1:9")
    with serve(munus, held=True) as served:
        began = served.now()
        moves = [served.moved(began + 60), served.moved(began + 60), served.now()]
        said = []
        for past in (began + 50, -1):
            with pytest.raises(ValueError) as refused:
                served.moved(past)
            said.append(str(refused.value))
        after = served.now()

    assert moves == [began + 60] * 3
    assert said == [f"the held clock is at {began + 60} and only moves forward: `to` is {to}" for to in (began + 50, -1)]
    assert after == began + 60


def test_a_move_the_server_refuses_raises_its_refusal(munus: Path) -> None:
    """A move that the server refuses raises the refusal of its reason, and moves nothing.

    Scenario: a server whose clock is held; a move past the year 9999, and one to half a second.

    Expected behavior:
    - each raises the refusal `malformed`, and the clock holds what it held.
    """
    with serve(munus, held=True) as served:
        began = served.now()
        for to in (253_402_300_800, began + 0.5):
            with pytest.raises(MunusError) as refused:
                served.moved(to)  # type: ignore[arg-type]
            assert refused.value.reason == "malformed"
        assert served.now() == began


@pytest.mark.parametrize(("ending", "how"), [("exit 4", "ended with code 4"), ("kill -9 $$", "was ended by signal 9")])
def test_a_clock_of_a_server_that_has_ended_says_how_it_ended(
    script: Callable[..., str], made: Path, ending: str, how: str
) -> None:
    """A move and a read of the clock of a server that has ended say how it ended; after a stop, that
    it was stopped.

    Scenario: a program that says it is ready and then fails, or is killed; its clock moved and
    read, before its stop and after.

    Expected behavior:
    - `moved` and `now` each raise `RuntimeError`, the words asserted whole, before the stop and after;
    - the stop raises nothing, and leaves no folder.
    """
    program = script(f"echo '{SAYS}'", f"{READY}; {ending}")
    said = []

    def asked(served: Served) -> None:
        for call in (lambda: served.moved(2_000_000_000), served.now):
            with pytest.raises(RuntimeError) as refused:
                call()
            said.append(str(refused.value))

    with serve(program, held=True) as served:
        asked(served)
    asked(served)

    ended, stopped = f"the server has ended: `{program}` {how}", "the server was stopped, and holds no clock"
    assert said == [ended, ended, stopped, stopped]
    assert list(made.iterdir()) == []


def told(error: BaseException | None) -> str:
    """`error` and each error behind it, then each thread alive: what a failed assertion says."""
    chain = []
    while error is not None:
        chain.append(f"{type(error).__name__}: {error}")
        error = error.__cause__ or error.__context__
    return "\n".join([*chain, "threads alive:", *(thread.name for thread in threading.enumerate())])


def test_a_clock_whose_server_gives_no_answer_is_unreachable(
    script: Callable[..., str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """A server that runs and does not answer a move is said to give no answer, once the move has
    waited its longest.

    Scenario: a program that says it is ready and runs on, first at an address where nothing
    listens, then at one where the test takes the call's connection and holds it, saying nothing,
    until all is asserted. The first waits a fifth of a second for the program's end; the second,
    half a second for its answer, where an end would be waited for thirty: it is read, then moved.

    Expected behavior:
    - `now` raises `Unreachable`, a `MunusError`, for each: refused, then timed out, that within ten
      seconds, as a server that let a move time out is not waited for to end;
    - `moved` raises as `now` does, within those ten seconds;
    - the connections held are one for each of the two calls: a move that is not answered is not
      followed by a read.
    """
    monkeypatch.setattr("munus_client.serve.MOVES", 0.5)
    monkeypatch.setattr("munus_client.serve.ENDS", 0.2)
    program = script(f"echo '{SAYS}'", f"{READY}; {RUNS_ON}")
    held: list[socket.socket] = []

    with serve(program, held=True) as served:
        with pytest.raises(Unreachable) as refused:
            served.now()
        with Taker(held.append) as silent:
            served.api = f"http://127.0.0.1:{silent.port}"
            monkeypatch.setattr("munus_client.serve.ENDS", 30.0)
            began = time.monotonic()
            with pytest.raises(Unreachable) as unanswered:
                served.now()
            with pytest.raises(Unreachable) as unmoved:
                served.moved(2_000_000_000)
            took = time.monotonic() - began

    no_answer = "the server gave no whole answer to a call of its clock: "
    assert str(refused.value).startswith(no_answer) and "refused" in str(refused.value), told(refused.value)
    assert str(unanswered.value) == f"{no_answer}timed out", told(unanswered.value)
    assert str(unmoved.value) == f"{no_answer}timed out", told(unmoved.value)
    assert took < 10
    asked = [call.recv(65536).split(b"\r\n")[0] for call in held]
    assert asked == [b"POST /v1/clock HTTP/1.1"] * 2, told(unmoved.value)
    for call in held:
        call.close()


def test_a_clock_whose_answer_is_not_munus_s_says_to_see_what_answers(script: Callable[..., str]) -> None:
    """A call of the clock that something other than munus answers fails in words of its own, since
    its caller gave no URL: `serve` read it.

    Scenario: a program that says it is ready and runs on, and at the address it said another
    program's answer, a page not found, to a read of the clock.

    Expected behavior:
    - `now` raises `NotTheShape`, of the answer's status, 404;
    - its `fix` says to see what answers at `served.api`, and nothing of a URL to give.
    """
    program = script(f"echo '{SAYS}'", f"{READY}; {RUNS_ON}")

    def answering(call: socket.socket) -> None:
        call.recv(65536)
        call.sendall(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n")
        call.close()

    with serve(program, held=True) as served, Taker(answering) as other:
        served.api = f"http://127.0.0.1:{other.port}"
        with pytest.raises(NotTheShape) as answered:
            served.now()

    assert answered.value.status == 404
    assert answered.value.fix == (
        "See that what answers at `served.api` is the munus that `serve` started: "
        "this answer to a call of its clock is none of its shapes."
    )


def test_a_clock_that_is_not_held_is_neither_moved_nor_read(munus: Path) -> None:
    """A server that does not hold its clock says so to a move and to a read of it.

    Scenario: a server started without `held`.

    Expected behavior:
    - `moved` and `now` each raise `RuntimeError`, the words asserted whole.
    """
    with serve(munus) as served:
        said = []
        for call in (lambda: served.moved(2_000_000_000), served.now):
            with pytest.raises(RuntimeError) as refused:
                call()
            said.append(str(refused.value))

    assert said == ["the server does not hold its clock: it was started without `held=True`"] * 2


def test_a_stop_leaves_no_server_and_no_folder(munus: Path, made: Path) -> None:
    """A stop ends the server and removes the empty folder it ran in; a second does nothing, and a
    `with` block stops at its end, as it raises too.

    Scenario: a server stopped twice; then one whose `with` block raises.

    Expected behavior:
    - while each serves, it answers, and one folder is there, holding nothing;
    - after it, nothing answers and no folder is there;
    - the block's own error is raised.
    """
    served = serve(munus)
    running = (answers(served.api), [list(folder.iterdir()) for folder in made.iterdir()])
    served.stop()
    served.stop()
    stopped = (answers(served.api), list(made.iterdir()))
    with pytest.raises(LookupError, match="the test's own"):
        with serve(munus) as raised:
            within = (answers(raised.api), [list(folder.iterdir()) for folder in made.iterdir()])
            raise LookupError("the test's own")

    assert running == within == (True, [[]])
    assert stopped == (False, [])
    assert (answers(raised.api), list(made.iterdir())) == (False, [])


def test_two_servers_run_at_once(munus: Path) -> None:
    """Each server has a port and a store of its own, so two run at once.

    Scenario: a server started while another serves; the owner declares a role in the second.

    Expected behavior:
    - both answer, at two addresses, and once the first is stopped the second still does.
    """
    with serve(munus) as second:
        with serve(munus) as first:
            both = (answers(first.api), answers(second.api))
            addresses = {first.api, first.a2a, second.api, second.a2a}
        alone = (answers(first.api), answers(second.api))

    assert both == (True, True)
    assert len(addresses) == 4
    assert alone == (False, True)


def test_the_server_runs_in_the_empty_folder_made_for_it(script: Callable[..., str], made: Path) -> None:
    """The program runs in the folder made for it, never in the test's own.

    Scenario: a program that keeps the name of the folder it runs in, and says it is ready.

    Expected behavior:
    - it runs in the one folder made, which holds nothing.
    """
    program = script(f"echo '{SAYS}'", f'pwd -P > "$0.runs"; {READY}; {RUNS_ON}')

    with serve(program):
        folders = [(os.path.realpath(folder), list(folder.iterdir())) for folder in made.iterdir()]

    assert folders == [(Path(program + ".runs").read_text().strip(), [])]


def test_a_program_that_ignores_the_stop_is_killed(
    script: Callable[..., str], made: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A program that does not end when it is asked to is killed once the longest wait has passed,
    counted once.

    Scenario: a program that ignores `SIGTERM` and says it is ready; the longest wait a second and a
    half.

    Expected behavior:
    - the stop takes that long at least, and under twice as long;
    - the program runs no more, and no folder is left.
    """
    monkeypatch.setattr("munus_client.serve.ENDS", 1.5)
    program = script(f"echo '{SAYS}'", f"{KEEPS}; trap '' TERM; {READY}; {RUNS_ON}")
    served = serve(program)

    began = time.monotonic()
    served.stop()
    took = time.monotonic() - began

    assert 1.5 <= took < 3
    assert not runs(kept(program))
    assert list(made.iterdir()) == []


def test_a_stop_ends_every_process_of_the_group(script: Callable[..., str]) -> None:
    """A stop leaves no process of the program's group, one that ignores the signal and holds no
    output among them.

    Scenario: a program that starts a process which ignores `SIGTERM` and has closed its output, and
    then says it is ready.

    Expected behavior:
    - after the stop, that process runs no more.
    """
    member = "trap '' TERM; echo $$ > \"$0.pid\"; exec sleep 60"
    starts = f"/bin/sh -c '{member.replace(chr(39), chr(39) + chr(92) + chr(39) * 2)}' \"$0\" >&- 2>&- &"
    waits = 'while [ ! -s "$0.pid" ]; do sleep 0.01; done'
    program = script(f"echo '{SAYS}'", f"{starts}\n{waits}\n{READY}\n{RUNS_ON}")

    serve(program).stop()

    assert not runs(kept(program))


#: A program of Python's that starts a process in a session of its own, which holds its output, and
#: keeps its number in the file it is given.
LEAVES = """
import subprocess, sys
left = subprocess.Popen(["sleep", "60"], start_new_session=True)
open(sys.argv[1], "w").write(str(left.pid))
"""


@pytest.mark.parametrize("ready", [True, False], ids=["ready", "never ready"])
def test_a_process_that_left_the_group_and_holds_the_output_is_said(
    script: Callable[..., str], tmp_path: Path, made: Path, begun: list[int], monkeypatch: pytest.MonkeyPatch, ready: bool
) -> None:
    """A stop that cannot end what the program started, as a process in a session of its own, says so
    and does not wait for it.

    Scenario: a program that starts a process in a session of its own, which holds its output, and
    then says it is ready, and is stopped; or fails.

    Expected behavior:
    - `stop`, or `serve` after its refusal, raises `RuntimeError`, the words asserted whole;
    - the program runs no more, no folder is left, and a second stop does nothing.
    """
    monkeypatch.setattr("munus_client.serve.ENDS", 0.5)
    monkeypatch.setattr("munus_client.serve.DIES", 1.0)
    (tmp_path / "leaves.py").write_text(LEAVES)
    leaves = f"{sys.executable} -I -S {tmp_path / 'leaves.py'} \"$0.left\""
    program = script(f"echo '{SAYS}'", f"{KEEPS}; {leaves}; {f'{READY}; {RUNS_ON}' if ready else f'echo no; {WROTE}; exit 1'}")

    try:
        with pytest.raises(RuntimeError) as refused:
            served = serve(program)
            served.stop()
        if ready:
            served.stop()
    finally:
        os.kill(int(Path(program + ".left").read_text()), signal.SIGKILL)

    refusal = (
        f"`{program}` (from `program`) did not say `server.ready` as munus does on its first line, which was `no`, and ended with "
        "code 1; it wrote nothing on standard error\n"
    )
    assert str(refused.value) == ("" if ready else refusal) + (
        f"`{program}` was stopped, and 1 seconds later a process still holds its output: `serve` ends the process group "
        "that the program leads, and no process that left it"
    )
    assert not runs(kept(program))
    assert list(made.iterdir()) == []


def test_a_program_the_system_does_not_end_is_said_and_stopped_by_a_later_stop(
    script: Callable[..., str], made: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A stop whose signals the system refuses says that the program still runs, and a later one ends
    it.

    Scenario: a program that says it is ready; the system refuses each signal to its group, then
    takes them.

    Expected behavior:
    - the first stop raises `RuntimeError`, its words asserted whole;
    - after the second, the program runs no more, and no folder is left.
    """
    program = script(f"echo '{SAYS}'", f"{KEEPS}; {READY}; {RUNS_ON}")
    served = serve(program)

    def refused_by_the_system(group: int, sent: int) -> None:
        raise PermissionError

    with monkeypatch.context() as system:
        system.setattr("munus_client.serve.ENDS", 0.5)
        system.setattr("munus_client.serve.DIES", 1.0)
        system.setattr(os, "killpg", refused_by_the_system)
        with pytest.raises(RuntimeError) as refused:
            served.stop()
    served.stop()

    assert str(refused.value) == f"`{program}` still runs 1 seconds after `serve` asked the system to kill its process group"
    assert not runs(kept(program))
    assert list(made.iterdir()) == []


@pytest.mark.usefixtures("interruptible")
def test_a_stop_that_is_interrupted_is_finished_by_the_next(
    script: Callable[..., str], made: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A stop interrupted while it waits does not give the program up: the next one ends it.

    Scenario: a program that, asked to end, interrupts the test and runs on; stopped twice, the
    longest wait of the second a second.

    Expected behavior:
    - the first stop raises `KeyboardInterrupt`;
    - after the second, the program runs no more, and no folder is left.
    """
    interrupts = "trap 'trap \"\" TERM; kill -INT $PPID' TERM"
    program = script(f"echo '{SAYS}'", f"{KEEPS}; {interrupts}; {READY}; while :; do sleep 0.1; done")
    served = serve(program)

    with pytest.raises(KeyboardInterrupt):
        served.stop()
    monkeypatch.setattr("munus_client.serve.ENDS", 1.0)
    served.stop()

    assert not runs(kept(program))
    assert list(made.iterdir()) == []


#: Forks the process that serves; the child ends as the test appends, and the parent, once it has,
#: says whether the server still answers and whether its folder is there.
FORKS = """
import os, tempfile
child = os.fork()
if child == 0:
    {ending}
ended = os.waitstatus_to_exitcode(os.waitpid(child, 0)[1])
print(ended, urllib.request.urlopen(served.api + "/livez").status, len(os.listdir(tempfile.gettempdir())), flush=True)
"""


@pytest.mark.parametrize("ending", ["sys.exit(7)", "served.stop(); sys.exit(7)"], ids=["exit", "stop"])
def test_a_forked_process_ends_nothing_of_its_parent_s(munus: Path, tmp_path: Path, made: Path, ending: str) -> None:
    """A process forked from the one that serves leaves its parent's server alone as it ends.

    Scenario: a Python starts a server and forks; the child exits normally with 7, or first stops the
    server it was handed; the parent waits for it, and then ends.

    Expected behavior:
    - the child ended with 7, and after it the server answers and its folder is there;
    - once the parent has ended, nothing answers and no folder is left.
    """
    site = tmp_path / "site"
    site.mkdir()

    ran = elsewhere(installed(site), ELSEWHERE + FORKS.format(ending=ending), MUNUS_BIN=str(munus), TMPDIR=str(made))

    assert ran.returncode == 0, ran.stderr
    first, second = ran.stdout.splitlines()
    assert second == "7 200 1"
    assert not answers(first.split()[0])
    assert list(made.iterdir()) == []


def test_a_stop_takes_a_folder_that_is_gone_as_removed(munus: Path, made: Path) -> None:
    """A stop whose folder was removed before it ends the server and raises nothing.

    Scenario: a server whose folder the test removes, stopped twice; then one in a `with` block that
    removes it and passes.

    Expected behavior:
    - neither stop raises, nor does the block's end;
    - after each, nothing answers.
    """
    served = serve(munus)
    shutil.rmtree(made)
    served.stop()
    served.stop()
    made.mkdir()
    with serve(munus) as within:
        shutil.rmtree(made)

    assert not answers(served.api)
    assert not answers(within.api)


def test_a_folder_that_a_stop_cannot_remove_is_said(munus: Path, made: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """A folder that is still there after a stop is never passed over in silence.

    Scenario: a server stopped where the system says, as its folder is removed, that a file in it is
    not there, and leaves the folder.

    Expected behavior:
    - the stop raises `FileNotFoundError`, and nothing answers.
    """
    served = serve(munus)

    def left(folder: str) -> None:
        raise FileNotFoundError(folder)

    with monkeypatch.context() as system:
        system.setattr(shutil, "rmtree", left)
        with pytest.raises(FileNotFoundError):
            served.stop()

    assert not answers(served.api)


def test_a_launcher_ends_with_the_munus_it_runs(munus: Path, script: Callable[..., str]) -> None:
    """A launcher that runs munus beside it, and passes no signal on, ends with that munus.

    Scenario: `program` names a script that runs munus and waits for it, as npm's launcher does.

    Expected behavior:
    - the server answers;
    - after the stop, nothing answers.
    """
    runs_munus = f'"{munus}" "$@"\nexit $?'
    program = script(runs_munus, runs_munus)

    served = serve(program)
    running = answers(served.api)
    served.stop()

    assert running
    assert not answers(served.api)


def test_a_log_that_the_test_never_reads_does_not_hold_the_stop(munus: Path, script: Callable[..., str]) -> None:
    """A server whose log fills more than a pipe holds stops as one whose log is read: with 0.

    Scenario: `program` names a script that runs munus and keeps the code it ended with; the owner
    declares 400 roles, each a line of the log, and the server is stopped.

    Expected behavior:
    - munus ended with 0, which it does only where its last lines were written.
    """
    program = script(f'"{munus}" "$@"', f'trap : TERM\n"{munus}" "$@"\ncode=$?\necho $code > "$0.code"\nexit $code')

    with serve(program) as served:
        owner = served.client("owner")
        for role in range(400):
            owner.rule(f"role-{role}", eligible="any", scope="key")

    assert Path(f"{program}.code").read_text() == "0\n"


def test_a_variable_of_the_shell_s_changes_nothing_of_the_server(munus: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """The server reads none of the shell's `MUNUS_` variables.

    Scenario: a shell whose `MUNUS_` variables ask for production, another space, a held clock, prose
    and a store in a folder.

    Expected behavior:
    - the owner's rule of a role lands in the space `dev`;
    - `/v1/clock` is no route, 404: the clock is the system's.
    """
    for name, value in {
        "MODE": "production",
        "SPACE": "other",
        "CLOCK": "held",
        "OUTPUT": "human",
        "STORE_KIND": "directory",
        "STORE_DATA": "/nowhere",
    }.items():
        monkeypatch.setenv(f"MUNUS_{name}", value)

    with serve(munus) as served:
        receipt = served.client("owner").rule("agent", eligible="any", scope="key")
        moving = urllib.request.Request(
            served.api + "/v1/clock",
            data=b'{"to":"0"}',
            headers={"authorization": f"Bearer {served.token}", "munus-principal": "owner"},
        )
        with pytest.raises(urllib.error.HTTPError) as unrouted:
            urllib.request.urlopen(moving, timeout=5)

    assert receipt["opened"] == []
    assert unrouted.value.code == 404


#: Two roles as the setting `charter.roles` takes them, each naming its five fields.
ROLES: list[dict[str, Any]] = [
    {"name": "agent", "match": "exact", "lease": "none", "scope": "key", "eligible": "any"},
    {"name": "desk", "match": "exact", "lease": "none", "scope": "key", "eligible": ["bo"]},
]


def test_the_roles_and_the_limits_a_test_gives_stand_before_its_first_call(munus: Path) -> None:
    """A server's roles and limits are those its test gives, from the first call, and its clock is held
    beside them.

    Scenario: a server given the roles `agent`, open to any principal, and `desk`, to bo alone, and a
    burst of two messages a minute, its clock held. With no rule of the owner's, ana and bo register
    at `agent`; ana sends bo three messages, the clock then moves a minute on, and she sends the
    third again. The owner makes a `rule` of `agent`, and one of the burst.

    Expected behavior:
    - ana's third message is refused by the burst, and lands a minute on;
    - bo registers at `desk`, and ana is refused `not_eligible`;
    - the owner's rules are refused `chartered` and `limit_chartered`;
    - the log's lines after the first say that each role and the burst were declared.
    """
    with serve(munus, held=True, roles=ROLES, limits={"burst": "2/1m"}) as served:
        ana, bo = served.client("ana"), served.client("bo")
        ana.register("agent/ana")
        bo.register("agent/bo")
        bo.register("desk/bo")
        with pytest.raises(MunusError) as kept_out:
            ana.register("desk/ana")
        for said in ("one", "two"):
            ana.send("agent/ana", "agent/bo", said)
        with pytest.raises(Burst):
            ana.send("agent/ana", "agent/bo", "three")
        served.moved(served.now() + 60)
        ana.send("agent/ana", "agent/bo", "three")
        with pytest.raises(Chartered):
            served.client("owner").rule("agent", eligible=["ana"], scope="key")
        with pytest.raises(LimitChartered):
            served.client("owner").act({"act": "rule", "as": "owner", "declared": [["limit", [["burst", "9/1m"]]]]})

    assert kept_out.value.reason == "not_eligible"
    applied = [(line.get("role"), line.get("limit"), line.get("value"), line["change"]) for line in served.log[1:4]]
    assert applied == [("agent", None, None, "declared"), ("desk", None, None, "declared"), (None, "burst", "2/1m", "declared")]


@pytest.mark.parametrize(
    ("settings", "setting", "change"),
    [
        ({"roles": [{"name": "agent"}]}, "charter.roles", "each giving each of `name`, `match`, `lease`, `scope` and `eligible` once"),
        ({"limits": {"bursts": "2/1m"}}, "charter.limits", "in place of `bursts` in `charter.limits`; the nearest are `burst`"),
        ({"roles": [], "limits": {"burst": "two"}}, "charter.limits", "Give `burst` of `charter.limits` a count in a window"),
    ],
    ids=["a role in part", "no such limit", "no such form"],
)
def test_a_role_or_a_limit_the_server_does_not_take_is_refused_by_name(
    munus: Path, made: Path, begun: list[int], settings: dict[str, Any], setting: str, change: str
) -> None:
    """A role or a limit that the server does not take raises the server's own refusal, with the change
    it asks for.

    Scenario: a role that gives its name alone; a limit of no known name; and one whose value is in
    another form, beside a list of no roles.

    Expected behavior:
    - `serve` raises `SettingsRefused`, whose details name the setting and the change, and whose note,
      which a traceback prints, says the change;
    - its process has ended, and no folder is left.
    """
    with pytest.raises(SettingsRefused) as refused:
        serve(munus, **settings)

    assert refused.value.details["setting"] == setting
    assert change in refused.value.details["change"]
    [note] = refused.value.__notes__
    assert note.endswith(refused.value.details["change"])
    assert [runs(process) for process in begun] == [False, False]
    assert list(made.iterdir()) == []


def test_a_refused_setting_says_what_its_stop_could_not_do(script: Callable[..., str], made: Path) -> None:
    """The refusal of a setting is raised where the folder cannot be removed, and so is that said.

    Scenario: a program that puts a file where its folder was, and refuses its start for a limit, as
    munus does.

    Expected behavior:
    - `serve` raises `SettingsRefused`, with a note of the change and one of the system's error.
    """
    refusal = {"code": "generic", "reason": "settings_refused", "message": "No.", "details": {"change": "Give another."}}
    line = json.dumps({"ok": False, "error": refusal, "fix": "Start again."})
    program = script(f"echo '{SAYS}'", f'rmdir "$PWD"; echo file > "$PWD"; echo \'{line}\'; exit 1')

    with pytest.raises(SettingsRefused) as refused:
        serve(program, limits={"burst": "two"})

    [left] = made.iterdir()
    change, unremoved = refused.value.__notes__
    assert str(refused.value) == "settings_refused: No. Start again."
    assert change == "`serve` gives `roles` as `MUNUS_CHARTER_ROLES` and `limits` as `MUNUS_CHARTER_LIMITS`: Give another."
    assert unremoved.endswith(f"Not a directory: '{left}'")


@pytest.mark.parametrize(
    ("value", "raised", "words"),
    [
        ({"ana"}, TypeError, "set is not JSON serializable"),
        (float("nan"), ValueError, "not JSON compliant"),
        (float("inf"), ValueError, "not JSON compliant"),
    ],
    ids=["a set", "nan", "inf"],
)
def test_what_is_no_json_is_refused_before_anything_starts(
    munus: Path, made: Path, begun: list[int], value: Any, raised: type[Exception], words: str
) -> None:
    """A role or a limit that JSON has no form for raises Python's own error, and starts no server.

    Scenario: a role whose `eligible` is a set, not a number, or endless; and a limit that is each.

    Expected behavior:
    - `serve` raises `TypeError` for the set and `ValueError` for the two numbers, given as a role's
      and as a limit's; no process is begun, and no folder is made.
    """
    with pytest.raises(raised, match=words):
        serve(munus, roles=[{**ROLES[0], "eligible": value}])
    with pytest.raises(raised, match=words):
        serve(munus, limits={"burst": value})

    assert begun == []
    assert list(made.iterdir()) == []


def test_the_log_says_what_happened_and_never_the_token(munus: Path) -> None:
    """The log's lines are given in their order, each parsed, the first of them `server.ready` with
    every field but its token; once the server has stopped, all of them are there.

    Scenario: a server where ana sends bo a task, which he takes and answers; its log read once as it
    serves, and again after its stop.

    Expected behavior:
    - as it serves, the first line is `server.ready`, holding the server's address and no `token`;
    - after the stop, the lines from ana's send on are the send, the take, the answer, the plane's end,
      the task's ending and the server's stop, each revision one past the last;
    - no line holds the token.
    """
    with serve(munus, roles=ROLES) as served:
        ana, bo = served.client("ana"), served.client("bo")
        ana.register("agent/ana")
        bo.register("agent/bo")
        serving = served.log
        task = ana.send("agent/ana", "agent/bo", "status?")["opened"][0]["fact"]
        bo.take("agent/bo", task)
        bo.answer("agent/bo", task, "all well")
        ana.wait_task("agent/ana", task)

    ready = serving[0]
    assert (ready["event"], ready["api"], ready["a2a"]) == ("server.ready", served.api, served.a2a)
    assert "token" not in ready
    log = served.log
    assert log[0]["event"] == "server.ready"
    assert served.token not in json.dumps(log)
    [sent] = [place for place, line in enumerate(log) if line.get("act") == "send"]
    told = [(line["event"], line.get("act", line.get("ending", line.get("why")))) for line in log[sent:]]
    assert told == [
        *(("act.landed", act) for act in ("send", "take", "answer", "end")),
        ("task.ended", "completed"),
        ("server.stopped", "terminated"),
    ]
    revisions = [int(line["revision"]) for line in log[sent : sent + 4]]
    assert revisions == list(range(revisions[0], revisions[0] + 4))
    assert {line.get("task") for line in log[sent:-1]} == {task}


def test_the_log_holds_the_first_line_as_soon_as_the_server_is_ready(
    script: Callable[..., str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """The log can be read the moment `serve` answers, however little the system then runs of the
    thread that reads it.

    Scenario: a program that says it is ready; the thread that reads its output is held right where it
    says that the first line has come, until the log was read.

    Expected behavior:
    - the log holds `server.ready`, without its token.
    """
    read = threading.Event()

    class Holding(threading.Event):
        def set(self) -> None:
            super().set()
            read.wait(5)

    monkeypatch.setattr("munus_client.serve.threading", SimpleNamespace(Event=Holding, Thread=threading.Thread))
    program = script(f"echo '{SAYS}'", f"{READY}; {RUNS_ON}")

    with serve(program) as served:
        try:
            log = served.log
        finally:
            read.set()

    assert log == [{"event": "server.ready", "api": "http://127.0.0.1:9", "a2a": "http://127.0.0.1:9"}]


def test_a_line_of_the_log_that_comes_in_parts_is_whole() -> None:
    """A line of the log is one line, however many reads bring it.

    Scenario: a server's output read in five parts: the first line with the start of the second, the
    middle of the second, its end with the start of the third, the third's end, and nothing.

    Expected behavior:
    - the lines kept are the three, each whole.
    """
    first, second, third = b'{"event":"server.ready"}', b'{"event":"act.landed","act":"send"}', b'{"event":"server.stopped"}'
    parts = [first + b"\n" + second[:9], second[9:20], second[20:] + b"\n" + third[:5], third[5:] + b"\n", b""]

    class InParts(io.BytesIO):
        def read(self, size: int | None = -1, /) -> bytes:
            return parts.pop(0)

    output = _Output(InParts())

    assert output.over(5)
    assert output.lines == [first, second, third]


def test_a_change_to_a_log_that_was_read_changes_no_later_one(script: Callable[..., str]) -> None:
    """Each read of the log gives lines of its own, which the test may change.

    Scenario: a program that says it is ready, is stopped, and whose log is read twice, the lines of the
    first read emptied, and the list too, before the second.

    Expected behavior:
    - the second read holds `server.ready`, as the program said it.
    """
    with serve(script(f"echo '{SAYS}'", f"{READY}; {RUNS_ON}")) as served:
        pass

    changed = served.log
    changed[0].clear()
    changed.clear()

    assert served.log == [{"event": "server.ready", "api": "http://127.0.0.1:9", "a2a": "http://127.0.0.1:9"}]


def test_a_log_s_line_that_is_no_object_or_was_cut_short_is_left_out(script: Callable[..., str]) -> None:
    """What a program prints beside its log, and a line that its end cut short, are no lines of the log;
    a name the client does not know is.

    Scenario: a program that says it is ready, then prints a launcher's note, a number, an empty line,
    a list 100,000 deep, an event of no known name, and half an event, and ends.

    Expected behavior:
    - the log holds `server.ready` and the event of no known name, as it was printed.
    """
    program = script(
        f"echo '{SAYS}'",
        f"""{READY}; echo 'a note'; echo 5; echo; head -c 100000 /dev/zero | tr '\\0' '['; echo; echo '{{"event":"new.name","level":"info","held":["a"]}}'; printf '{{"event":'; {KEEPS}""",
    )

    with serve(program) as served:
        last = time.monotonic() + 5
        while not os.path.exists(program + ".pid") and time.monotonic() < last:
            time.sleep(0.01)

    assert served.log == [
        {"event": "server.ready", "api": "http://127.0.0.1:9", "a2a": "http://127.0.0.1:9"},
        {"event": "new.name", "level": "info", "held": ["a"]},
    ]


def test_a_first_line_with_no_end_is_refused_at_its_bound(
    script: Callable[..., str], made: Path, begun: list[int], monkeypatch: pytest.MonkeyPatch
) -> None:
    """A program whose first line grows past what a ready line could be is refused with no wait for the
    line's end: once the program has ended, or `ENDS` has passed.

    Scenario: a program that prints 70,000 characters with no end of line, and runs on; the bound of a
    first line is 65,536, and `ENDS` is a fifth of a second.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole, before the wait for a first line ends;
    - its process has ended, and no folder is left.
    """
    monkeypatch.setattr("munus_client.serve.ENDS", 0.2)
    program = script(f"echo '{SAYS}'", f"head -c 70000 /dev/zero | tr '\\0' x; {RUNS_ON}")

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert str(refused.value) == (
        f"`{program}` (from `program`) did not say `server.ready` as munus does on its first line, which was `{'x' * 200}`; "
        "it wrote nothing on standard error"
    )
    assert [runs(process) for process in begun] == [False, False]
    assert list(made.iterdir()) == []


def test_a_ready_line_that_was_cut_short_is_refused(script: Callable[..., str], made: Path) -> None:
    """A program that says it is ready, and closes its output before the end of that line, is not ready.

    Scenario: a program that prints a whole `server.ready` but for its end of line, and ends with 0.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole, which hold no token;
    - no folder is left.
    """
    program = script(f"echo '{SAYS}'", READY.replace("echo", "printf %s"))

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert str(refused.value) == (
        f"`{program}` (from `program`) did not say `server.ready` as munus does on its first line, which was "
        "(a line that names `server.ready`, not repeated as it may hold the token), and ended with code 0; "
        "it wrote nothing on standard error"
    )
    assert list(made.iterdir()) == []


@pytest.mark.parametrize(
    "first",
    [b"y\n", b"y", b"no server.ready\n", b'{"event":"note","of":"server.ready"}\n', b"server.ready"],
    ids=["lines", "one line", "lines that name it", "another event that names it", "one line that names it"],
)
def test_nothing_is_kept_of_a_program_that_is_no_munus(first: bytes) -> None:
    """A program that prints without end is read, so that it is never held, and not kept.

    Scenario: 4 MB of what is no `server.ready`, as lines and as one line; and as much whose first
    line only names `server.ready`: in plain words, in an event of another name, and with no end.

    Expected behavior:
    - all of it is read, and what is kept is under 200 KB.
    """
    reading, writing = os.pipe()
    output = _Output(os.fdopen(reading, "rb", buffering=0))
    with os.fdopen(writing, "wb") as program:
        program.write(first * (4_000_000 // len(first)))

    assert output.over(5)
    assert len(output.line) + sum(map(len, output.lines)) < 200_000


def test_a_move_of_a_server_about_to_end_says_how_it_ended(script: Callable[..., str]) -> None:
    """A call of the clock refused a moment before the server ends says how it ended.

    Scenario: a program that says it is ready at an address where nothing listens, and fails with 4
    a third of a second later; its clock is read at once.

    Expected behavior:
    - `now` raises `RuntimeError`, its words asserted whole.
    """
    program = script(f"echo '{SAYS}'", f"{READY}; sleep 0.3; exit 4")

    with serve(program, held=True) as served:
        with pytest.raises(RuntimeError) as refused:
            served.now()

    assert str(refused.value) == f"the server has ended: `{program}` ended with code 4"


def test_a_forked_process_does_not_say_that_its_parent_s_server_ended(script: Callable[..., str], tmp_path: Path) -> None:
    """A process forked from the one that serves cannot see whether the server ended, and says at once
    that it gave no answer.

    Scenario: a Python starts a program that says it is ready, at an address where nothing listens,
    and runs on; it forks, and the child reads the clock.

    Expected behavior:
    - the child's `now` raises `Unreachable` within five seconds, where an end would be waited for
      fifteen.
    """
    program = script(f"echo '{SAYS}'", f"{READY}; {RUNS_ON}")
    site = tmp_path / "site"
    site.mkdir()

    ran = elsewhere(installed(site), CHILD_ASKS, MUNUS_BIN=program)

    assert (ran.returncode, ran.stdout) == (0, "Unreachable True\n"), ran.stderr


#: Starts a server with its clock held and forks; the child says what a read of the clock raises.
CHILD_ASKS = """
import os, sys, time
sys.path.insert(0, sys.argv[1])
from munus_client.serve import serve
served = serve(held=True)
child = os.fork()
if child == 0:
    began = time.monotonic()
    try:
        served.now()
    except Exception as error:
        print(type(error).__name__, time.monotonic() - began < 5, flush=True)
    os._exit(0)
os.waitpid(child, 0)
"""

#: Starts a server and stops it, the stop interrupted; then ends normally.
INTERRUPTED = """
import signal, sys
sys.path.insert(0, sys.argv[1])
signal.signal(signal.SIGINT, signal.default_int_handler)
from munus_client import serve as module
served = module.serve()
try:
    served.stop()
except KeyboardInterrupt:
    print("interrupted", flush=True)
module.ENDS = 0.2
"""


def test_a_normal_exit_finishes_a_stop_that_was_interrupted(script: Callable[..., str], tmp_path: Path, made: Path) -> None:
    """A process whose stop was interrupted, and that ends normally, leaves nothing.

    Scenario: a Python starts a program that, asked to end, interrupts it and runs on; it stops the
    program once, and ends.

    Expected behavior:
    - the program runs no more, and no folder is left.
    """
    interrupts = "trap 'trap \"\" TERM; kill -INT $PPID' TERM"
    program = script(f"echo '{SAYS}'", f"{KEEPS}; {interrupts}; {READY}; while :; do sleep 0.1; done")
    site = tmp_path / "site"
    site.mkdir()

    ran = elsewhere(installed(site), INTERRUPTED, MUNUS_BIN=program, PATH=os.environ["PATH"], TMPDIR=str(made))

    assert (ran.returncode, ran.stdout) == (0, "interrupted\n"), ran.stderr
    assert not runs(kept(program))
    assert list(made.iterdir()) == []


def test_a_munus_whose_launcher_ended_first_says_its_last_lines(script: Callable[..., str]) -> None:
    """A munus that ends after its launcher is given the time to end by itself, as its log says.

    Scenario: a program that runs another beside it and ends at once when it is asked to; the other
    says that it is ready and, asked to end, says a third of a second later that it stopped.

    Expected behavior:
    - the log's last line is `server.stopped`.
    """
    program = script(f"echo '{SAYS}'", "trap 'exit 0' TERM; /bin/sh \"$0.munus\" & wait")
    stops = "sleep 0.3; echo \"{\\\"event\\\":\\\"server.stopped\\\"}\"; exit 0"
    Path(f"{program}.munus").write_text(f"trap '{stops}' TERM\n{READY}\nwhile :; do sleep 0.01; done\n")

    with serve(program) as served:
        pass

    assert served.log[-1] == {"event": "server.stopped"}


def test_an_ending_is_seen_with_no_waitid(script: Callable[..., str], made: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """A Python that has no `waitid`, as one before 3.13 on macOS, sees a program end by its queue of
    the kernel's events.

    Scenario: where the system has that queue, `waitid` is taken away; a program that says it is ready
    is stopped, and another fails before it is ready. On a system without the queue, which always has
    `waitid`, the two run as they are.

    Expected behavior:
    - the first runs no more; the second is said by its code; no folder is left.
    """
    if hasattr(select, "kqueue"):
        monkeypatch.delattr(os, "waitid", raising=False)
    program = script(f"echo '{SAYS}'", f'{KEEPS}; [ -e "$0.again" ] && exit 6; {READY}; {RUNS_ON}')

    serve(program).stop()
    stopped = not runs(kept(program))
    Path(f"{program}.again").touch()
    with pytest.raises(RuntimeError, match="ended with code 6 before it was ready"):
        serve(program)

    assert stopped
    assert list(made.iterdir()) == []


def test_the_readme_s_examples_run_as_they_are(munus: Path, tmp_path: Path) -> None:
    """Each example of the README's section on testing is a test that passes as it is written.

    Scenario: the section's two blocks of Python, each in a file of its own, run by pytest with
    `MUNUS_BIN` naming munus, and the package installed.

    Expected behavior:
    - pytest passes the one test of each.
    """
    page = (PACKAGE.parents[1] / "README.md").read_text()
    section = page.split("## Test against munus\n", 1)[1].split("\n## ", 1)[0]
    blocks = [part.split("```", 1)[0] for part in section.split("```python\n")[1:]]
    assert len(blocks) == 2
    for number, block in enumerate(blocks):
        (tmp_path / f"test_example_{number}.py").write_text(block)
    site = tmp_path / "site"
    site.mkdir()

    ran = subprocess.run(
        [sys.executable, "-B", "-m", "pytest", "-q", "-p", "no:cacheprovider"],
        cwd=tmp_path,
        env={"PATH": os.environ["PATH"], "MUNUS_BIN": str(munus), "PYTHONPATH": str(installed(site))},
        capture_output=True,
        text=True,
        timeout=60,
    )

    assert "2 passed" in ran.stdout, ran.stdout + ran.stderr
