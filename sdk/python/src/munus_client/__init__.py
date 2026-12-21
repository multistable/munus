# SPDX-License-Identifier: Apache-2.0
"""The client of munus over its HTTP API, in pure Python: `Client` sends the acts, signals and
reads of the wire's shapes, its typed models generated from the wire's published schemas
(`munus_client.wire`), and raises the wire's refusals as exceptions of their reasons
(`munus_client.reasons`), keeping an act's id and bytes across every attempt (`Retry`); a runtime's
`Turn`, which meets its duty before it attends; and a door's checks of a bell or a wake's call
(`Door`), what came to a door that serves both (`Came`: `BellCame` or `CallCame`), and its answers,
`reply` and `called`."""

from .client import LONGEST_TOKEN, Client, WaitedWithAnswer
from .door import BellCame, CallCame, Came, Door, called, reply
from .errors import (
    BellAltered,
    BellMalformed,
    BellRefused,
    BellStale,
    BellUnsigned,
    CallAltered,
    CallMalformed,
    CallRefused,
    CallStale,
    CallUnsigned,
    DoorRefused,
    MunusError,
    NotTheShape,
    Refused,
    Unauthenticated,
    UnseenTasks,
    Unreachable,
    Unsure,
    Untrusted,
)
from .reasons import REASONS, REFUSALS
from .retry import Retry
from .turn import Turn

__all__ = [
    "LONGEST_TOKEN",
    "REASONS",
    "REFUSALS",
    "BellAltered",
    "BellCame",
    "BellMalformed",
    "BellRefused",
    "BellStale",
    "BellUnsigned",
    "CallAltered",
    "CallCame",
    "CallMalformed",
    "CallRefused",
    "CallStale",
    "CallUnsigned",
    "Came",
    "Client",
    "Door",
    "DoorRefused",
    "MunusError",
    "NotTheShape",
    "Refused",
    "Retry",
    "Turn",
    "Unauthenticated",
    "UnseenTasks",
    "Unreachable",
    "Unsure",
    "Untrusted",
    "WaitedWithAnswer",
    "called",
    "reply",
]
