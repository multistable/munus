# SPDX-License-Identifier: Apache-2.0
"""What each failure of the client's own says to do next, `fix`: the words of the table every client
that has them reads. A refusal is left out, as its `fix` is the server's, and so is empty where what
answered is no munus and wrote none."""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

from munus_client import (
    BellRefused,
    CallRefused,
    Client,
    DoorRefused,
    MunusError,
    NotTheShape,
    Refused,
    Retry,
    Unauthenticated,
    Unreachable,
    UnseenTasks,
    Unsure,
    Untrusted,
)

#: The table of the failures, a row for each kind, which the TypeScript client's test reads too.
ROWS: list[dict[str, Any]] = json.loads(
    (Path(__file__).resolve().parents[3] / "crates" / "wire" / "fixtures" / "failures.json").read_text()
)["failures"]


def beneath(of: type[MunusError]) -> list[type[MunusError]]:
    """The classes of the package made from `of`, at any depth."""
    made = [kind for kind in of.__subclasses__() if kind.__module__.startswith("munus_client.")]
    return [kind for one in made for kind in (one, *beneath(one))]


def failures() -> list[MunusError]:
    """An error of each kind of failure of the client's own, one for each cause or check it has."""
    retry = Retry("http://127.0.0.1:7117", "dev", "ana", "c-1", "sha256:00", b"{}")
    turn = Client("http://127.0.0.1:7117", lambda: "").turn("agent/bo")
    doors = [DoorRefused, BellRefused, CallRefused, *beneath(BellRefused), *beneath(CallRefused)]
    return [
        Unsure(retry, "no whole answer"),
        Unauthenticated("the server did not take the call's token, read twice"),
        NotTheShape(404, b"<html>"),
        Unreachable("no connection"),
        Untrusted("in_clear"),
        Untrusted("certificate"),
        Untrusted("handshake"),
        UnseenTasks(turn, []),
        *[door("the bell's bearer token is not one this door lets in") for door in doors],
    ]


def kind(error: MunusError) -> str:
    """The kind the table names `error` by: its class's name, or that of the class just under
    `MunusError` it is made from, as `not_the_shape` for `NotTheShape`."""
    named = type(error).__mro__[type(error).__mro__.index(MunusError) - 1].__name__
    return re.sub(r"(?<=.)(?=[A-Z])", "_", named).lower()


def row(error: MunusError) -> str:
    """What the table says to do next on `error`, by its cause where it has one."""
    [found] = [row for row in ROWS if row["failure"] == kind(error)]
    said = found["fix"] if "fix" in found else found["fix_in"]["python"]
    return said if isinstance(said, str) else said[error.cause]  # type: ignore[attr-defined]


def test_each_failure_of_the_client_s_own_says_what_to_do_next_as_the_table_does() -> None:
    """Each failure of the client's own has a `fix`, its row's in the table of the failures, and none
    has no row.

    Scenario: an error of each class of the package made from `MunusError` that is no refusal: an
    act left unsure, a token refused twice, an answer of another shape, a call that came to no
    answer, a server not trusted for each of its three causes, a turn's end that found tasks not
    shown, and each refusal of a door's checks. `Refused` and its classes are left out by name.

    Expected behavior:
    - the errors are of every such class, and their kinds are the table's rows, each named once;
    - each one's `fix` is its row's, `Untrusted`'s that of its cause;
    - `Untrusted` has words and a `fix` for the same causes, and its row has those causes' and no other;
    - the base has an empty one, which a caller's own class made from it has too.
    """
    errors = failures()

    said = {(type(error).__name__, getattr(error, "cause", None)): getattr(error, "fix", None) for error in errors}

    own = {found for found in beneath(MunusError) if not issubclass(found, Refused)}
    assert {type(error) for error in errors} == own
    assert sorted(row["failure"] for row in ROWS) == sorted({kind(error) for error in errors})
    assert said == {(type(error).__name__, getattr(error, "cause", None)): row(error) for error in errors}
    [untrusted] = [found for found in ROWS if found["failure"] == "untrusted"]
    assert set(Untrusted.WORDS) == set(Untrusted.FIXES)
    assert untrusted["fix_in"]["python"] == Untrusted.FIXES
    assert MunusError("a caller's own").fix == ""
