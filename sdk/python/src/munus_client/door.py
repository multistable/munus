# SPDX-License-Identifier: Apache-2.0
"""The door's side of a bell and of a wake's call (§8.4): the checks a door makes of a bell munus
rang, or of a call it made, and the answer it gives. The door is the caller's own route, in
whatever server it runs; this module reads what came and writes what goes back, and calls nothing.

**The checks**, in order, each raising its refusal (`errors.BellRefused` for a bell):

1. its `authorization` is a bearer token one the caller's check lets in, or is absent and the check
   lets none in, as a server on a laptop rings (`BellUnsigned`): in a cluster, munus's workload
   token; any other `authorization` is refused, never read as none;
2. its `content-digest`, `sha-256=:<base64>:` as RFC 9530 writes it, is its body's (`BellAltered`):
   the body arrived as it was sent. The digest is no signature, since it is not keyed: the token
   alone says the bell is munus's, so a door takes the bell's task and address as a hint, and the
   pull of its turn as what it holds;
3. its body is a bell's shape (`BellMalformed`);
4. its `counts_until` has not passed by the door's clock, in the store's seconds (`BellStale`): a
   reply past it counts for nothing, so a door that took the task then would hold a task munus
   never gave it.

A door that a check refuses answers the refusal's `status`, which munus reads as no reply, and does
nothing the bell asks; munus rings again on its schedule. A bell that passes is answered with
status 200 and `reply(...)`: `taken`, the runtime has the task in hand and will pull it in a turn;
`refused`, it declines it; or `gone`, the task's key is gone at this door. A bell carries
nothing the task says: the runtime reads that with its own credential, by a pull.

**A wake's call** (§8.4, rule 7) is checked as a bell is, raising the call's own refusals
(`errors.CallRefused`: `CallUnsigned`, `CallAltered`, `CallMalformed` and `CallStale`): its token,
its digest, its shape, the call's (`wake`, `address`, `attempt`, `counts_until`), and its time. A
door that serves both catches `errors.DoorRefused`, the base of either. One that passes is answered
with status 200 and `called()`, `ok`: a turn will run at the address. A wake is owed only where the
runtime's own card says it may be woken (`Client.card(wakeable=True)`), so a door that answers bells
alone must not declare it: a call it reads as a bell fails the bell's shape, and munus reads its
refusal as no answer and calls again on its schedule, for 24 hours at most after a wake was asked.

**Which to use.** A door that serves one kind reads it with `Door.bell` or `Door.call`. A door that
serves both, at one URL, reads what came with `Door.came` and matches the case it returns, `BellCame`
or `CallCame`; it never reads the body itself to tell which came. A call comes to the bell's URL
with a bell's headers, so `came` checks the token and the digest first, raising the bell's
`BellUnsigned` and `BellAltered`, whose status is the call's and whose `why` names "the bell's or
call's" token or digest: munus reads any refusal's status as no answer, and nothing is said of a
kind not yet read. Only then is the body read, once, and its kind told by the rule of §8.4: a call
is an object that names `wake` and no `hand`, and checked as a call; anything else is checked as a
bell, which names `hand` and `task` and no `wake`, so a body that is no object, names both or
neither is refused as `BellMalformed`. A body that cannot be read, no JSON or nested past the
reader's depth, or a whole number past the reader's digits, is its kind's malformed refusal, from
any of the three.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import json
import math
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from typing import Any, NamedTuple

from .errors import (
    BellAltered,
    BellMalformed,
    BellStale,
    BellUnsigned,
    CallAltered,
    CallMalformed,
    CallStale,
    CallUnsigned,
    DoorRefused,
)
from .wire.bell import Bell
from .wire.call import Call
from .wire.rung import Reply

#: The content type of a reply.
REPLY_TYPE = "application/json"

#: The fields of a bell, each a text; the last two whole numbers.
FIELDS = ("hand", "task", "address", "attempt", "counts_until")

#: The fields of a wake's call, each a text; the last two whole numbers.
CALL_FIELDS = ("wake", "address", "attempt", "counts_until")


class Refusals(NamedTuple):
    """The refusal each of the door's checks raises, for one kind of what comes: a bell or a call."""

    #: Its token is not one the door lets in.
    unsigned: type[DoorRefused]
    #: Its digest is not its body's.
    altered: type[DoorRefused]
    #: Its body is not its shape.
    malformed: type[DoorRefused]
    #: Its `counts_until` has passed.
    stale: type[DoorRefused]


#: What a bell's checks raise.
BELL_REFUSALS = Refusals(BellUnsigned, BellAltered, BellMalformed, BellStale)

#: What a wake's call's checks raise.
CALL_REFUSALS = Refusals(CallUnsigned, CallAltered, CallMalformed, CallStale)


@dataclass(frozen=True)
class BellCame:
    """What came to a door that serves both kinds was a bell, and it passed every check."""

    #: The bell.
    bell: Bell


@dataclass(frozen=True)
class CallCame:
    """What came to a door that serves both kinds was a wake's call, and it passed every check."""

    #: The call.
    call: Call


#: What came to a door that serves bells and calls at one URL, once every check passes: one of two
#: cases, which a caller matches exhaustively.
Came = BellCame | CallCame


class Door:
    """A door's checks of the bells munus rings it with.

    `verified` is called with each bell's bearer token, or `None` where it carries none, and says
    whether it is the plane's; `now` gives the door's time, in the store's seconds, a whole number
    or a float, as `time.time` gives it: one that is not finite is the caller's fault, and a read
    of a bell or a call then raises `ValueError` naming `now`.
    """

    def __init__(self, verified: Callable[[str | None], bool], now: Callable[[], float]) -> None:
        self.verified = verified
        self.now = now

    def bell(self, headers: Mapping[str, str], body: bytes) -> Bell:
        """The bell that `body` carries, with `headers` as it came, once every check passes."""
        self._admitted(headers, body, "the bell's", BELL_REFUSALS)
        return self._timely(shaped(body, "bell", FIELDS, BellMalformed), "bell", BellStale)  # type: ignore[return-value]

    def call(self, headers: Mapping[str, str], body: bytes) -> Call:
        """The wake's call that `body` carries, with `headers` as it came, once every check
        passes."""
        self._admitted(headers, body, "the call's", CALL_REFUSALS)
        return self._timely(shaped(body, "call", CALL_FIELDS, CallMalformed), "call", CallStale)  # type: ignore[return-value]

    def came(self, headers: Mapping[str, str], body: bytes) -> Came:
        """What came, with `headers` as it came, at a door that serves bells and calls at one URL:
        a bell or a wake's call, once every check passes. The token and the digest are checked
        before the body is read, raising the bell's refusals; the body is then read once, and its
        kind's checks raise that kind's."""
        self._admitted(headers, body, "the bell's or call's", BELL_REFUSALS)
        value = parsed(body, "body", BellMalformed)
        if isinstance(value, dict) and "wake" in value and "hand" not in value:
            call = formed(value, "call", CALL_FIELDS, CallMalformed)
            return CallCame(self._timely(call, "call", CallStale))  # type: ignore[arg-type]
        if isinstance(value, dict) and "wake" in value:
            raise BellMalformed("the body names both `wake` and `hand`: a bell names no `wake`, a call no `hand`")
        bell = formed(value, "bell", FIELDS, BellMalformed)
        return BellCame(self._timely(bell, "bell", BellStale))  # type: ignore[arg-type]

    def _admitted(self, headers: Mapping[str, str], body: bytes, whose: str, refused: Refusals) -> None:
        """Passes where `headers` bear a token the door lets in and a digest of `body`; else raises
        the refusal of `refused` for the first that fails, its `why` saying `whose` it was."""
        named = {name.lower(): value for name, value in headers.items()}
        token = bearer(named.get("authorization"))
        if token == "":
            raise refused.unsigned(f"{whose} `authorization` is not a bearer token")
        if not self.verified(token):
            raise refused.unsigned(f"{whose} bearer token is not one this door lets in")
        if not digested(named.get("content-digest"), body):
            raise refused.altered(f"{whose} `content-digest` is missing or is not its body's")

    def _timely(self, came: dict[str, str], what: str, stale: type[DoorRefused]) -> dict[str, str]:
        """`came`, `what` it is, where its `counts_until` has not passed by the door's clock; else
        `stale`. Raises `ValueError` where the clock gives no finite number: a NaN, passing no
        comparison, or minus infinity would read every bell as fresh, and infinity every one as
        stale."""
        now = self.now()
        if not -math.inf < now < math.inf:
            raise ValueError(f"`now` gave {now!r}, which is not a finite number of the store's seconds")
        if now > int(came["counts_until"]):
            raise stale(f"an answer to the {what} counted until {came['counts_until']}, which has passed")
        return came


def reply(word: Reply) -> bytes:
    """The body of a door's answer of status 200: its reply, `taken`, `refused` or `gone`."""
    return json.dumps({"reply": word}, separators=(",", ":")).encode()


def called() -> bytes:
    """The body of a door's answer of status 200 to a wake's call: `ok`, a turn will run."""
    return json.dumps({"reply": "ok"}, separators=(",", ":")).encode()


def bearer(authorization: str | None) -> str | None:
    """The token an `authorization` header bears; `None` for none, and an empty text for a header
    that is not a bearer's or bears nothing, which the door refuses before any check."""
    if authorization is None:
        return None
    scheme, _, token = authorization.strip().partition(" ")
    return token.strip() if scheme.lower() == "bearer" else ""


def digested(header: str | None, body: bytes) -> bool:
    """Whether `header`, a `content-digest`, holds the SHA-256 of `body`, among any others. A value
    that is not ASCII is no text of base64, so it holds no digest."""
    if header is None:
        return False
    expected = base64.b64encode(hashlib.sha256(body).digest()).decode()
    for member in header.split(","):
        name, _, value = member.strip().partition("=")
        if name.strip().lower() == "sha-256" and value.startswith(":") and value.endswith(":"):
            return value.isascii() and hmac.compare_digest(value[1:-1], expected)
    return False


def shaped(
    body: bytes,
    what: str = "bell",
    fields: tuple[str, ...] = FIELDS,
    malformed: type[DoorRefused] = BellMalformed,
) -> dict[str, str]:
    """`body` as `what`, a bell or a call: an object of its `fields`, each a non-empty text, the
    attempt and the time whole numbers; else `malformed`, its kind's refusal."""
    return formed(parsed(body, f"{what}'s body", malformed), what, fields, malformed)


def parsed(body: bytes, what: str, malformed: type[DoorRefused]) -> Any:
    """`body` read as JSON, once; else `malformed`, for a body that is no JSON or is nested past the
    reader's depth, `what` naming it."""
    try:
        return json.loads(body)
    except (ValueError, RecursionError) as error:
        raise malformed(f"the {what} cannot be read as JSON: {error}") from error


def formed(value: Any, what: str, fields: tuple[str, ...], malformed: type[DoorRefused]) -> dict[str, str]:
    """`value`, read from a body, as `what`, a bell or a call: an object of its `fields`, each a
    non-empty text, the attempt and the time whole numbers the reader can read; else `malformed`."""
    if not isinstance(value, dict):
        raise malformed(f"the {what}'s body is not an object")
    for field in fields:
        text = value.get(field)
        if not isinstance(text, str) or not text:
            raise malformed(f"the {what} has no `{field}`")
    for field in ("attempt", "counts_until"):
        if not (value[field].isascii() and value[field].isdigit()):
            raise malformed(f"the {what}'s `{field}` is not a whole number: `{value[field]}`")
        try:
            int(value[field])
        except ValueError as error:
            raise malformed(f"the {what}'s `{field}` has more digits than the reader reads") from error
    return {field: value[field] for field in fields}
