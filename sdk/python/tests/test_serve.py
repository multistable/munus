# SPDX-License-Identifier: Apache-2.0
"""A test's munus, `munus_client.serve`: the program found and held to the client's own version, a
client for each agent, the held clock, and a stop that leaves nothing. A program that is no such
munus is a script here, which says a version and then does what the test tells it to."""

from __future__ import annotations

import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from collections.abc import Callable
from pathlib import Path

import pytest
import stamped

from munus_client import MunusError
from munus_client.serve import serve

#: The program's version and the client's, as PyPI spells it.
OWN, CLIENT = stamped.versions()

#: The client's package, which the suite reads from here.
PACKAGE = Path(__file__).resolve().parents[1] / "src" / "munus_client"

#: How each refusal of a program ends: what `serve` starts.
ONLY = f"`serve` starts only the munus of the client's own version, {OWN}"

#: What a munus of the client's version prints for `--version`.
SAYS = json.dumps({"ok": True, "command": "describe", "args": {"version": True}, "result": {"version": OWN}})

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


@pytest.fixture(scope="session")
def shell(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """The one program that each of `script`'s is: it runs the shell's text kept beside the name it
    is run by, in `.says` for `--version` and in `.does` for anything else. One file for the run,
    since a busy macOS may hold the first run of a new program for many seconds."""
    path = tmp_path_factory.mktemp("shell") / "program"
    path.write_text('#!/bin/sh\nif [ "$1" = --version ]; then\n. "$0.says"\nelse\n. "$0.does"\nfi\n')
    path.chmod(0o755)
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


def installed(folder: Path, version: str | None = CLIENT) -> Path:
    """`folder` with the client's package copied in, and the metadata of an install at `version`
    where one is given."""
    shutil.copytree(PACKAGE, folder / "munus_client", ignore=shutil.ignore_patterns("__pycache__"))
    if version is not None:
        stamped.lay(folder, version)
    return folder


def elsewhere(site: Path, code: str, **variables: str) -> subprocess.CompletedProcess[str]:
    """`code`, run by a Python that reads none of the suite's path, in an empty folder, with
    `variables` alone, the package in `site`."""
    empty = site.parent / "empty"
    empty.mkdir()
    return subprocess.run(
        [sys.executable, "-I", "-B", "-c", code, str(site)],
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


@pytest.mark.parametrize("other", ["0.0.1", f"{OWN}.1", f"{OWN}+build", CLIENT + ".0", "0.1.0-dev.3", "soon"])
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
        ("sleep 30", "had not ended after 1 seconds"),
    ],
    ids=["another", "older", "error", "silent", "signal", "failed", "number", "long", "hangs"],
)
def test_a_program_that_says_no_version_of_munus_is_refused(
    script: Callable[..., str], made: Path, monkeypatch: pytest.MonkeyPatch, says: str, how: str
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
    - the program was never run to serve, and no folder is made.
    """
    if says.startswith("sleep"):
        monkeypatch.setattr("munus_client.serve.SAYS", 1.0)
    program = script(says)

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert str(refused.value) == (
        f"`{program}` (from `program`) did not say a version of munus: run with `--version`, it {how}; {ONLY}"
    )
    assert not os.path.exists(program + ".served")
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
            "echo '{\"event\":\"other\"}'; echo why >&2; exec sleep 30",
            "did not say `server.ready` on its first line; its last lines on standard error:\nwhy",
        ),
        (
            "echo shut >&2; exec sleep 30 >&-",
            "closed its standard output before it was ready; its last lines on standard error:\nshut",
        ),
    ],
    ids=["error", "silent", "crash", "another", "shut"],
)
def test_a_program_that_is_never_ready_is_said_and_leaves_nothing(
    script: Callable[..., str], tmp_path: Path, made: Path, monkeypatch: pytest.MonkeyPatch, does: str, how: str
) -> None:
    """A program that is not ready is said by how it ended, with the last lines it wrote on standard
    error, and leaves no process and no folder.

    Scenario: a program that says the client's version and, run to serve, fails with six lines on
    standard error, fails in silence, crashes, says another event and runs on, or closes its output
    and runs on, waited for then for a second at the longest.

    Expected behavior:
    - `serve` raises `RuntimeError`, its words asserted whole, five lines of standard error at most;
    - its process has ended, and no folder is left.
    """
    program = script(f"echo '{SAYS}'", f'echo $$ > "$0.pid"\n{does}')
    if ">&-" in does:
        monkeypatch.setattr("munus_client.serve.ENDS", 1.0)

    with pytest.raises(RuntimeError) as refused:
        serve(program)

    assert str(refused.value) == f"`{program}` (from `program`) {how}"
    with pytest.raises(ProcessLookupError):
        os.kill(int(Path(program + ".pid").read_text()), 0)
    assert list(made.iterdir()) == []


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
    clock moved a minute on, to the same time again, then to ten seconds before.

    Expected behavior:
    - each of the two moves answers the time moved to, and the clock holds it after;
    - the third raises `ValueError`, its words asserted whole, and the clock holds what it held.
    """
    for name in ("http_proxy", "HTTP_PROXY", "all_proxy"):
        monkeypatch.setenv(name, "http://127.0.0.1:9")
    with serve(munus, held=True) as served:
        began = served.now()
        moves = [served.moved(began + 60), served.moved(began + 60), served.now()]
        with pytest.raises(ValueError) as refused:
            served.moved(began + 50)
        after = served.now()

    assert moves == [began + 60] * 3
    assert str(refused.value) == f"the held clock is at {began + 60} and only moves forward: `to` is {began + 50}"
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


def test_a_launcher_ends_with_the_munus_it_runs(munus: Path, tmp_path: Path) -> None:
    """A launcher that runs munus beside it, and passes no signal on, ends with that munus.

    Scenario: `program` names a script that runs munus and waits for it, as npm's launcher does.

    Expected behavior:
    - the server answers;
    - after the stop, nothing answers.
    """
    program = tmp_path / "munus"
    program.write_text(f'#!/bin/sh\n"{munus}" "$@"\nexit $?\n')
    program.chmod(0o755)

    served = serve(program)
    running = answers(served.api)
    served.stop()

    assert running
    assert not answers(served.api)


def test_a_log_that_the_test_never_reads_does_not_hold_the_stop(munus: Path, tmp_path: Path) -> None:
    """A server whose log fills more than a pipe holds stops as one whose log is read: with 0.

    Scenario: `program` names a script that runs munus and keeps the code it ended with; the owner
    declares 400 roles, each a line of the log, and the server is stopped.

    Expected behavior:
    - munus ended with 0, which it does only where its last lines were written.
    """
    program = tmp_path / "munus"
    program.write_text(f'#!/bin/sh\ntrap : TERM\n"{munus}" "$@"\ncode=$?\n[ "$1" = serve ] && echo $code > "$0.code"\nexit $code\n')
    program.chmod(0o755)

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


def test_the_readme_s_example_runs_as_it_is(munus: Path, tmp_path: Path) -> None:
    """The example of the README's section on testing is a test that passes as it is written.

    Scenario: the section's one block of Python, in a file of its own, run by pytest with `MUNUS_BIN`
    naming munus, and the package installed.

    Expected behavior:
    - pytest passes its one test.
    """
    page = (PACKAGE.parents[1] / "README.md").read_text()
    section = page.split("## Test against munus\n", 1)[1].split("\n## ", 1)[0]
    blocks = [part.split("```", 1)[0] for part in section.split("```python\n")[1:]]
    assert len(blocks) == 1
    (tmp_path / "test_example.py").write_text(blocks[0])
    site = tmp_path / "site"
    site.mkdir()

    ran = subprocess.run(
        [sys.executable, "-B", "-m", "pytest", "-q", "-p", "no:cacheprovider", "test_example.py"],
        cwd=tmp_path,
        env={"PATH": os.environ["PATH"], "MUNUS_BIN": str(munus), "PYTHONPATH": str(installed(site))},
        capture_output=True,
        text=True,
        timeout=60,
    )

    assert "1 passed" in ran.stdout, ran.stdout + ran.stderr
