# SPDX-License-Identifier: Apache-2.0
"""What a call to munus fails with: the plane's refusal, as the wire's problem says it, one
subclass for each reason of the registry (`reasons.REFUSALS`); an act left unsure, which hands back
its retry; a call the server did not let in; an answer that is not the call's shape; a read or a
signal that came to no answer by the client's deadline; a server the client does not trust with
its token; at a door, a bell or a wake's call its checks refuse, each named for what it refuses;
and a turn whose end found tasks its caller was never shown. Every failure of the client's own says
what to do next, `fix`, in the words the TypeScript client says it in, but for `Untrusted`, whose
remedy is Python's, and for the held clock's `NotTheShape`, worded where `munus_client.serve`
raises it; a refusal's `fix` is the server's."""

from __future__ import annotations

import json
import re
from typing import TYPE_CHECKING, Any, Literal

if TYPE_CHECKING:
    from .retry import Retry
    from .turn import Turn
    from .wire.receipt import Receipt
    from .wire.signalled import Shown


class MunusError(Exception):
    """A call to munus that came to no answer of the shape it asked for."""

    #: What to do next, in words that hold no token and no server's address; empty for a class that
    #: gives none, as a caller's own may.
    fix: str = ""


class Refused(MunusError):
    """The plane refused the call: the problem it answered, field by field.

    `reason` names the refusal and `code` its class, which a program branches on; `details` holds
    its facts by name; `fix` says what to do; `answers` says who can clear it, `caller`, `owner` or
    `operator`; `rule` names the guard that refused, where one did. The class of a refusal is the
    subclass named for its reason, where the registry knows it.
    """

    #: The reason this class is raised for; none for a reason the registry does not know.
    reason: str | None = None

    #: Who can clear a refusal: the member the problem carries as a member's name (`reasons.NAME`),
    #: one a later version adds kept as its text; where it carries none or anything else, the member
    #: of the class's reason, and none for a reason the registry does not know.
    answers: str | None = None

    #: The receipt of an act the plane recorded though it refuses what the act asked, as an apply
    #: whose plan's pass failed (`Client.apply`); none for an act it did not record.
    receipt: Receipt | None = None

    def __init__(self, problem: dict[str, Any]) -> None:
        self.problem = problem
        self.status: int = problem.get("status", 0)
        self.code: str = problem.get("code", "")
        self.reason = problem.get("reason")
        self.message: str = problem.get("title", "")
        self.details: dict[str, Any] = problem.get("details", {})
        self.fix: str = problem.get("fix", "")
        carried = problem.get("answers")
        self.answers = carried if _named(carried) else type(self).answers
        self.rule: str | None = problem.get("rule")
        self.page: str = problem.get("type", "")
        super().__init__(f"{self.reason}: {self.message} {self.fix}")


def _named(carried: object) -> bool:
    """Whether `carried` is a member's name, spelt as the wire spells one (`reasons.NAME`)."""
    # `reasons` imports this module, so its spelling is read once a refusal is made.
    from .reasons import NAME

    return isinstance(carried, str) and re.fullmatch(NAME, carried) is not None


class Unsure(MunusError):
    """An act whose call ended with no answer that says whether it was recorded: it may have
    landed. Its `retry` sends it again, byte for byte, under its id, through `Client.again`."""

    fix = "Send the act again with `client.again(error.retry)`, as often as it takes: it lands once."

    def __init__(self, retry: Retry, why: str) -> None:
        self.retry = retry
        self.why = why
        super().__init__(f"the act `{retry.id}` may or may not have landed: {why}")


class Unauthenticated(MunusError):
    """The server did not let the call in: its token was refused, with nothing more said."""

    fix = (
        "Give the client a token this server trusts, its own or its issuer's: it did not take the one the "
        "client read twice."
    )


class NotTheShape(MunusError):
    """The server's answer was not the call's shape: its status, and its body as it came."""

    fix = "Give the client the URL of munus's API, the `api` its `serve` prints: this answer is none of its shapes."

    def __init__(self, status: int, body: bytes) -> None:
        self.status = status
        self.body = body
        super().__init__(f"an answer of status {status} that is not the call's shape")


def part_of(answer: dict[str, Any], name: str) -> Any:
    """The part `name` of `answer`, a 200's JSON object, that the client reads itself, as a signal's
    answer names what it kept: a JSON object. Raises `NotTheShape`, of status 200 and `answer` as
    its body, where it holds none, or one that is no object."""
    held = answer.get(name)
    if not isinstance(held, dict):
        raise NotTheShape(200, json.dumps(answer).encode())
    return held


def list_of(holder: Any, name: str, answer: dict[str, Any]) -> list[Any]:
    """The list `name` of `holder`, `answer` or a part of it, a 200's JSON object, that the client
    reads itself, as a wait's `seen` or a pull's `shown`. Raises `NotTheShape`, of status 200 and
    `answer` as its body, where it holds none, or one that is no list."""
    held = holder.get(name) if isinstance(holder, dict) else None
    if not isinstance(held, list):
        raise NotTheShape(200, json.dumps(answer).encode())
    return held


class Unreachable(MunusError):
    """A read or a signal that came to no whole answer by the client's deadline, or at once from a
    host whose name has no address or to which no route leads: why. A signal may have landed; made
    again it states the same, a door or a card in place of any stated since."""

    fix = (
        "See that munus is serving at the client's server, then make the same call again: a read changes "
        "nothing, and a signal states the same again, a door or a card in place of any stated since."
    )


class Untrusted(MunusError):
    """A server the client does not trust with the call's token, to which it sent nothing and does
    not send again: `cause` says why, as the reason `server_untrusted` names it. `in_clear`, a
    server written `http` whose host has no address of this machine or a private network, to which
    no connection was made; `certificate`, a certificate the context does not trust for the
    server's host; `handshake`, a server that answered no TLS handshake the client takes. By
    default Python trusts the bundle it reads or `SSL_CERT_FILE` names, and on Windows the
    certificate store as well, never the keychain on macOS: a certificate it does not trust is
    answered by naming the authority's bundle in `SSL_CERT_FILE`, or by giving the client a context
    that trusts it (`context=`), never by writing the server `http://`."""

    #: The words of each cause.
    WORDS = {
        "in_clear": (
            "the server is written `http://`, and its host has no address on this machine or a private network, "
            "so its token would cross the internet in clear: write it `https://`"
        ),
        "certificate": "The server's certificate is not one this client trusts for its host.",
        "handshake": "The server answered no TLS handshake this client takes.",
    }

    #: What to do next on each cause.
    FIXES = {
        "in_clear": (
            "Write the server `https://`; where it serves no TLS, reach it at an address on this machine, "
            "as a port-forward gives, or on a private network."
        ),
        "certificate": (
            "Where this Python does not know the authority that issued the server's certificate, name the "
            "authority's bundle in `SSL_CERT_FILE` before the client is made, or give the client a context that "
            "trusts it (`context=`); where the certificate is for another host or out of its dates, check the "
            "server's host, or tell whoever runs the server. Never write the server `http://`: the token would "
            "cross the network in clear."
        ),
        "handshake": (
            "Check the server's port: it answers no TLS that this client takes. A server on this machine or a "
            "private network that serves no TLS is written `http://`; for any other, tell whoever runs it."
        ),
    }

    def __init__(self, cause: Literal["in_clear", "certificate", "handshake"]) -> None:
        self.cause = cause
        self.fix = self.FIXES[cause]
        super().__init__(self.WORDS[cause])


class DoorRefused(MunusError):
    """What a door's checks refuse, a bell (`BellRefused`) or a wake's call (`CallRefused`): the
    door answers it with `status`, which the plane reads as no answer, and does nothing it asks."""

    fix = (
        "Answer with `status` and do nothing it asks: munus reads it as no answer, and rings or calls again "
        "on its schedule."
    )

    #: The status a door answers it with.
    status: int = 400

    def __init__(self, why: str) -> None:
        self.why = why
        super().__init__(why)


class BellRefused(DoorRefused):
    """A door's bell that its checks refuse (`door.Door.bell`): the plane reads the refusal as no
    reply, and rings again on its schedule. `door.Door.came` raises it too for what came before its
    kind is read, a bell or a wake's call alike, and for a body that is no call."""


class BellUnsigned(BellRefused):
    """The bell's `authorization` is not a bearer token, or its token is not one the door's check
    lets in: it may not be the plane's. From `door.Door.came`, it is said of a bell or a call alike,
    since the token is judged before the body is read."""

    status = 401


class BellAltered(BellRefused):
    """The bell's `content-digest` is missing, or is not its body's: the body did not arrive as it
    was sent. The digest is no signature: only the token says the bell is munus's. From
    `door.Door.came`, it is said of a bell or a call alike, since the digest is judged before the
    body is read."""


class BellMalformed(BellRefused):
    """The bell's body is not a bell's shape."""


class BellStale(BellRefused):
    """The time by which a reply to the bell counts has passed, by the door's clock: a reply would
    count for nothing, so the hand is not taken."""

    status = 409


class CallRefused(DoorRefused):
    """A wake's call that a door's checks refuse (`door.Door.call`): the plane reads the refusal as
    no answer, and calls again on its schedule, for 24 hours at most after a wake was asked."""


class CallUnsigned(CallRefused):
    """The call's `authorization` is not a bearer token, or its token is not one the door's check
    lets in: it may not be the plane's."""

    status = 401


class CallAltered(CallRefused):
    """The call's `content-digest` is missing, or is not its body's: the body did not arrive as it
    was sent."""


class CallMalformed(CallRefused):
    """The call's body is not a call's shape."""


class CallStale(CallRefused):
    """The time by which an answer to the call counts has passed, by the door's clock: an answer
    would count for nothing, so no turn is started for it."""

    status = 409


class UnseenTasks(MunusError):
    """A turn's end found tasks it holds that its caller was never shown: no cursor and no
    `attend` were made, and the turn is open. `tasks` are those tasks, now shown, each with its
    message; handle them, then end the `turn` again."""

    fix = "Handle each of `tasks`, now shown, then end the `turn` again: it attends nothing unseen."

    def __init__(self, turn: Turn, tasks: list[Shown]) -> None:
        self.turn = turn
        self.tasks = tasks
        names = ", ".join(shown["task"] for shown in tasks)
        super().__init__(f"the turn `{turn.name}` holds tasks its caller was never shown: {names}")
