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
`refused`, it declines it; or `gone`, its key is gone at this door for the registration's life. A
bell carries nothing the task says: the runtime reads that with its own credential, by a pull.

**A wake's call** (§8.4, rule 7) is checked as a bell is, raising the call's own refusals
(`errors.CallRefused`: `CallUnsigned`, `CallAltered`, `CallMalformed` and `CallStale`): its token,
its digest, its shape, the call's (`wake`, `address`, `attempt`, `counts_until`), and its time. A
door that serves both catches `errors.DoorRefused`, the base of either. One that passes is answered
with status 200 and `called()`, `ok`: a turn will run at the address. A call comes to the bell's
URL with a bell's headers, so a door tells the two apart by the body: a call names `wake` and no
`hand`. A wake is
owed only where the runtime's own card says it may be woken (`Client.card(wakeable=True)`), so a
door that answers bells alone must not declare it: a call it reads as a bell fails the bell's
shape, and munus reads its refusal as no answer and calls again until the wake's fold ends.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import json
from collections.abc import Callable, Mapping
from typing import NamedTuple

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


class Door:
    """A door's checks of the bells munus rings it with.

    `verified` is called with each bell's bearer token, or `None` where it carries none, and says
    whether it is the plane's; `now` gives the door's time, in the store's seconds.
    """

    def __init__(self, verified: Callable[[str | None], bool], now: Callable[[], int]) -> None:
        self.verified = verified
        self.now = now

    def bell(self, headers: Mapping[str, str], body: bytes) -> Bell:
        """The bell that `body` carries, with `headers` as it came, once every check passes."""
        return self._checked(headers, body, "bell", FIELDS, BELL_REFUSALS)  # type: ignore[return-value]

    def call(self, headers: Mapping[str, str], body: bytes) -> Call:
        """The wake's call that `body` carries, with `headers` as it came, once every check
        passes."""
        return self._checked(headers, body, "call", CALL_FIELDS, CALL_REFUSALS)  # type: ignore[return-value]

    def _checked(
        self, headers: Mapping[str, str], body: bytes, what: str, fields: tuple[str, ...], refused: Refusals
    ) -> dict[str, str]:
        """What `body` carries, `what` of `fields`, once every check passes, in their order, each
        raising its refusal of `refused`."""
        named = {name.lower(): value for name, value in headers.items()}
        token = bearer(named.get("authorization"))
        if token == "":
            raise refused.unsigned(f"the {what}'s `authorization` is not a bearer token")
        if not self.verified(token):
            raise refused.unsigned(f"the {what}'s bearer token is not one this door lets in")
        if not digested(named.get("content-digest"), body):
            raise refused.altered(f"the {what}'s `content-digest` is missing or is not its body's")
        came = shaped(body, what, fields, refused.malformed)
        if self.now() > int(came["counts_until"]):
            raise refused.stale(f"an answer to the {what} counted until {came['counts_until']}, which has passed")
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
    """Whether `header`, a `content-digest`, holds the SHA-256 of `body`, among any others."""
    if header is None:
        return False
    expected = base64.b64encode(hashlib.sha256(body).digest()).decode()
    for member in header.split(","):
        name, _, value = member.strip().partition("=")
        if name.strip().lower() == "sha-256" and value.startswith(":") and value.endswith(":"):
            return hmac.compare_digest(value[1:-1], expected)
    return False


def shaped(
    body: bytes,
    what: str = "bell",
    fields: tuple[str, ...] = FIELDS,
    malformed: type[DoorRefused] = BellMalformed,
) -> dict[str, str]:
    """`body` as `what`, a bell or a call: an object of its `fields`, each a non-empty text, the
    attempt and the time whole numbers; else `malformed`, its kind's refusal."""
    try:
        value = json.loads(body)
    except ValueError as error:
        raise malformed(f"the {what}'s body is not JSON: {error}") from error
    if not isinstance(value, dict):
        raise malformed(f"the {what}'s body is not an object")
    for field in fields:
        text = value.get(field)
        if not isinstance(text, str) or not text:
            raise malformed(f"the {what} has no `{field}`")
    for field in ("attempt", "counts_until"):
        if not (value[field].isascii() and value[field].isdigit()):
            raise malformed(f"the {what}'s `{field}` is not a whole number: `{value[field]}`")
    return {field: value[field] for field in fields}
