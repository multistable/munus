# SPDX-License-Identifier: Apache-2.0
"""The door's side of a bell (§8.4): the checks a door makes of a bell munus rang, and the reply it
answers with. The door is the caller's own route, in whatever server it runs; this module reads
what came and writes what goes back, and calls nothing.

**The checks**, in order, each raising its refusal (`errors.BellRefused`):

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
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import json
from collections.abc import Callable, Mapping

from .errors import BellAltered, BellMalformed, BellStale, BellUnsigned
from .wire.bell import Bell
from .wire.rung import Reply

#: The content type of a reply.
REPLY_TYPE = "application/json"

#: The fields of a bell, each a text; the last two whole numbers.
FIELDS = ("hand", "task", "address", "attempt", "counts_until")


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
        named = {name.lower(): value for name, value in headers.items()}
        token = bearer(named.get("authorization"))
        if token == "":
            raise BellUnsigned("the bell's `authorization` is not a bearer token")
        if not self.verified(token):
            raise BellUnsigned("the bell's bearer token is not one this door lets in")
        if not digested(named.get("content-digest"), body):
            raise BellAltered("the bell's `content-digest` is missing or is not its body's")
        bell = shaped(body)
        if self.now() > int(bell["counts_until"]):
            raise BellStale(f"a reply to the bell counted until {bell['counts_until']}, which has passed")
        return bell


def reply(word: Reply) -> bytes:
    """The body of a door's answer of status 200: its reply, `taken`, `refused` or `gone`."""
    return json.dumps({"reply": word}, separators=(",", ":")).encode()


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


def shaped(body: bytes) -> Bell:
    """`body` as a bell: an object of the five fields, each a non-empty text, the attempt and the
    time whole numbers."""
    try:
        value = json.loads(body)
    except ValueError as error:
        raise BellMalformed(f"the bell's body is not JSON: {error}") from error
    if not isinstance(value, dict):
        raise BellMalformed("the bell's body is not an object")
    for field in FIELDS:
        text = value.get(field)
        if not isinstance(text, str) or not text:
            raise BellMalformed(f"the bell has no `{field}`")
    for field in ("attempt", "counts_until"):
        if not (value[field].isascii() and value[field].isdigit()):
            raise BellMalformed(f"the bell's `{field}` is not a whole number: `{value[field]}`")
    return {field: value[field] for field in FIELDS}  # type: ignore[return-value]
