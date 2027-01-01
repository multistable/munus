# SPDX-License-Identifier: Apache-2.0
"""The client of munus over its HTTP API: an act, a signal or a read at a time, each a `POST` under
`/v1/spaces/<space>/`, sending one of the wire's shapes and answered with another, or with the
wire's problem, raised as the refusal of its reason (`errors.Refused`, `reasons.REFUSALS`).

**Whether an act was recorded.** An act carries the id its author made before it was first sent,
and every attempt sends the same bytes. A call ends sure, where an answer says whether the act was
recorded, or unsure, where none does, raising `errors.Unsure` with the act's `Retry`, which
`Client.again` sends again under its id. The verdict is over every attempt, and sorts a refusal as
the command line does (`crates/cli/cli`, over the Rust client of `crates/cli/client`), but in two
places, each after an attempt that may have landed: a second 401 at a served munus, which the
command line answers `credential_refused`, keeping the act; and a 409 whose reason this client's
registry does not know, which the command line raises as the refusal, and this client leaves
unsure. A retry that `Client.again` sends may have landed before, by this client or another, so an
attempt of it is always taken to have landed before the first:

- a receipt that names the act's id and digest: recorded;
- a problem of 409 that is the wire's refusal, each of its fields given and its reason one the
  registry knows (`reasons.REFUSALS`), the plane's own, `superseded` among them, whatever came
  before: not recorded, since the server reads the act's id before it, and answers a retry of an
  act recorded under it with its receipt; and so such a problem of 400 to 499 whose reason is
  `id_conflict`;
- a first 401: the token may have lapsed between its minting and its arrival, so it is read again
  and the act sent once more, at once;
- a second 401, any other problem of 400 to 499, which a server gives before it reads the act's
  id, or a proxy before it, a 409 that is not the wire's among them, or 501: not recorded where no
  attempt before it may have landed, else unsure;
- any other answer, a problem of 500 to 599 but 501 or of the code `transient`, no whole answer, or
  no connection: the act may have landed, and it is sent again, the same bytes, after a pause that
  doubles, until it is sure or the client's deadline passes, unsure;
- a host whose name has no address, or to which no route leads: unsure at once, never sent again;
- a server the client does not trust with the token (`errors.Untrusted`): a certificate the
  context does not trust for its host, no TLS handshake, or a server written `http` whose host has
  no address of this machine or a private network: nothing was sent, so not recorded where no
  attempt before it may have landed, else unsure; never sent again;
- an issuer that raises as the token is read for an attempt: nothing was sent, so its own error
  where no attempt before it may have landed, else unsure, naming the error's class alone and
  raised from it; never sent again.

An answer that asks for a pause in `Retry-After`, as a `busy` does, is tried again no sooner than
that: a second where the server is full, what is left of its drain where it is stopping. A pause
asked past the call's deadline is not waited: the call fails at once, as at the deadline.

A read and a signal are sent again so too, a 401 once, and fail `errors.Unreachable` at the
deadline, or at once from a host that cannot be reached, and `errors.Untrusted` at once from a
server not trusted; an issuer that raises has its error raised as it is. A wait is a read held by
the server until
what it names has ended or its seconds have passed, the server's sixty where its caller states
none, which the client then states itself. Each attempt asks for the whole seconds left of the
wait, counted from its first, which asks for all of them, so that a wait whose connection drops
part-way ends within its own time and never asks for its whole length again; each attempt's
timeout is the client's own and the seconds it asks, and the call's deadline the client's own and
the wait's seconds.
Where the one task it saw ended by an answer, the client then reads that message, a call of its own,
and gives it beside the ending (`WaitedWithAnswer`).

What came back to a seat, its news, is read by `Client.read_news`, which moves nothing, and handed
to the caller and reported as shown by `Client.show_news`, a page at a time, each once the caller
has dealt with it.

A runtime's turn is `Client.turn`, a context that pulls, acts and ends by `attend`, meeting the
duty before it (`turn.Turn`); a door checks the bells munus rings it with by `door.Door`.

The token is read from the callable the caller gives at every attempt, so that an issuer's token
is fresh, and one past `LONGEST_TOKEN` bytes, or an issuer's answer that is no text, is refused,
`ValueError`, before anything is sent, or leaves an act unsure where an attempt before it may have
landed, as an issuer that raises does; in
development the principal is stated in `munus-principal`, which the server believes
there alone. The client keeps no token between calls, and no frame that outlives an attempt holds
one: a traceback shown with its locals shows it only of an error raised inside the attempt itself,
whose frames read it. Of what its calls answered, it keeps, of a turn, only
what the turn watches (`Client.watch`), the attend it left unsure, and only until the turn
has ended: the receipt that `again` of this client answers of it, however an earlier `again`
ended (`Client.settled`), so that the turn counts as ended. An attend that another client, or a
later process, sent again is not this client's to know: the turn counts as ended at its next
`end`, which sends it again once more and is answered its receipt. It keeps too the hold and the
incarnation its registrations were answered with, which its acts as those seats say they are made
under.
"""

from __future__ import annotations

import errno
import http.client
import inspect
import ipaddress
import json
import math
import operator
import socket
import ssl
import time
import uuid
from collections.abc import Callable, Sequence
from typing import Any, Literal, NotRequired
from urllib.parse import quote

from . import digest
from .errors import NotTheShape, Refused, Unauthenticated, Unreachable, Unsure, Untrusted, list_of, part_of
from .reasons import REFUSALS, EmptySelection, PlanEnded, SelectionRepeats
from .retry import Retry
from .server import address, written
from .turn import Turn
from .wire.receipt import Receipt
from .wire.seen import NewsItem, Seen
from .wire.signal import Skill
from .wire.signalled import CardKept, CursorKept, DoorKept, NewsKept, PullKept, Signalled
from .wire.waited import MessageSeen, Waited

#: What a call answers in, as its `accept` header states: its shape, or a problem.
ACCEPTED = "application/json, application/problem+json"

#: How long the server holds a wait that states no seconds, in the store's seconds.
WAIT = 60

#: The longest a wait may state, in the store's seconds: the server refuses a longer one.
LONGEST_WAIT = 300

#: The most items of a list that a read may ask for in one answer, its `first`.
LONGEST_PAGE = 100

#: The status of the plane's own refusal of an act, which the server gives once it has read the
#: act's id: its decision on that id, whatever an attempt before it did, as the command line's,
#: where its problem is the wire's refusal (`_planes`); a 409 of anything in front of the server has
#: read no id, and decides nothing.
PLANE = 409

#: The longest token a call carries, in bytes: 8 KiB, far past any issuer's. A server reads a
#: call's head into 16 KiB and answers 431 past it, having read nothing of the call; a token past
#: this is refused before anything is sent, so that an act is never left unsure by it.
LONGEST_TOKEN = 8 * 1024

#: The networks of this machine and of private networks, the only ones a call in plain `http` is
#: made to: loopback, IPv4's private ranges, its shared range, link-local of both kinds, and IPv6's
#: unique-local range; the list of the Rust client (`crates/cli/client/src/private.rs`).
PRIVATE = tuple(
    ipaddress.ip_network(network)
    for network in (
        "127.0.0.0/8",
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "100.64.0.0/10",
        "169.254.0.0/16",
        "::1/128",
        "fc00::/7",
        "fe80::/10",
    )
)


def _seconds(retry_after: str) -> float:
    """The pause in seconds that a `Retry-After` of whole seconds asks for; none where it asks none
    or is written otherwise, as a date, or in digits that are not ASCII, which Python counts as
    digits but reads as no number."""
    return float(retry_after) if retry_after.isascii() and retry_after.isdigit() else 0.0


def _held(seconds: int | None) -> int:
    """The seconds a wait holds: `seconds`, a whole number from 0 to `LONGEST_WAIT`, any that
    Python reads as one (`operator.index`) but a `bool`, or the server's `WAIT` where none are
    given. Raises `ValueError`, naming the argument and the value, for any other, a text or a
    float among them, before the token is read or anything is sent: the caller's mistake is never
    rewritten into another wait."""
    if seconds is None:
        return WAIT
    try:
        whole = None if isinstance(seconds, bool) else operator.index(seconds)
    except TypeError:
        whole = None
    if whole is None or not 0 <= whole <= LONGEST_WAIT:
        raise ValueError(f"`seconds` is a whole number of seconds from 0 to {LONGEST_WAIT}, not {seconds!r}")
    return whole


def _left(hold: float, elapsed: float) -> int:
    """What is left of `hold` once `elapsed` has passed, in whole seconds, and never more than is
    left: none once it has passed."""
    return math.floor(max(hold - elapsed, 0.0))


def private(address: str) -> bool:
    """Whether `address`, as a lookup gives it, is of this machine or a private network (`PRIVATE`).
    An IPv4 address written inside IPv6 (`::ffff:a.b.c.d`) is the IPv4 address it is; any other
    IPv6 address is judged as itself, so one of NAT64's prefix, which leads to a public IPv4
    address, is public."""
    judged = ipaddress.ip_address(address)
    if isinstance(judged, ipaddress.IPv6Address) and judged.ipv4_mapped is not None:
        judged = judged.ipv4_mapped
    return any(judged in network for network in PRIVATE)


def _bearer(token: str) -> str:
    """What `authorization` says with `token`, the white space round it left out, as a file that
    holds one ends in a newline. Raises `ValueError` for an issuer that gave no text, naming the
    type it gave, for a token a header cannot carry, or one past `LONGEST_TOKEN` bytes, which a
    server answers 431, saying why and nothing of the token."""
    if not isinstance(token, str):
        raise ValueError(f"the issuer gave a token of type `{type(token).__name__}`, not a text")
    token = token.strip()
    if not all("!" <= character <= "~" for character in token):
        raise ValueError("the token holds a space, a control character or one beyond ASCII, which a header cannot carry")
    if len(token) > LONGEST_TOKEN:
        raise ValueError(f"the token is longer than the {LONGEST_TOKEN} bytes a call carries")
    return f"Bearer {token}"


class WaitedWithAnswer(Waited):
    """What a wait answers, as the wire gives it, and beside it what the answer says."""

    answer: NotRequired[MessageSeen]
    """The message that answered the one task the wait saw, its `text` what the answer says; left out where that task ended otherwise, as its `ending` and `detail` say, or has not ended; where the waiter is not shown that message; and where its read failed for good, as `Client.read_message` of the task's `answer` then raises."""


def _planes(problem: dict[str, Any]) -> bool:
    """Whether `problem` is the wire's refusal, as the plane gives it: each of its fields given, a
    text `type`, `title`, `code` and `fix` and an object `details`, and a reason the registry knows
    (`reasons.REFUSALS`); a problem of anything in front of the server is not."""
    texts = all(isinstance(problem.get(field), str) for field in ("type", "title", "code", "fix"))
    return texts and isinstance(problem.get("details"), dict) and problem.get("reason") in REFUSALS


def _applied(receipt: Receipt) -> Receipt:
    """`receipt`, where it is no receipt of an apply whose pass failed; where it is, raises
    `PlanEnded`, its details the state a read of the plan's gated act shows and the failed check's
    values, and its `receipt` this one, which the plane recorded: what `apply` and `again` answer."""
    ended = receipt.get("ended")
    if ended is None:
        return receipt
    refused = PlanEnded(digest.problem("plan_ended", {**ended["details"], "state": ended["ending"]}))
    refused.receipt = receipt
    raise refused


def refusal(problem: dict[str, Any]) -> Refused:
    """The exception `problem` raises: the refusal of its reason, a `Refused` where the registry
    does not know it."""
    return REFUSALS.get(problem.get("reason", ""), Refused)(problem)


def _nothing_of(returned: object) -> None:
    """Raises `TypeError` where `returned`, what the `show` of a page of news gave back, is not None:
    a coroutine, which is closed, a generator and any other lazy value have shown nothing yet."""
    if returned is None:
        return
    if inspect.iscoroutine(returned):
        returned.close()
    raise TypeError(
        f"`show` returned `{type(returned).__name__}`, not None, so its page is not reported and stays news. "
        "`show` returns nothing, and only once every item it was handed was shown. An `async def` or a "
        "generator has shown none yet: give a plain function that runs it to its end before it returns. "
        "To keep a page as news, raise."
    )


def made_as(seat: str) -> str | dict[str, str]:
    """What an act or a read is made as: `owner`, for the scope's owner, or an agent's seat."""
    return "owner" if seat == "owner" else {"seat": seat}


def _eligible(eligible: Literal["any"] | Sequence[str] | None) -> str | list[str] | None:
    """What a `rule` states as `eligible`: `any`, the bare word, which admits every principal, or
    the list of the principals that alone may; on the wire a list is always principals, so `["any"]`
    names a principal so called. Raises `ValueError` for another text, which would be read as no
    form, and for an empty sequence, which names nobody."""
    if eligible is None or eligible == "any":
        return eligible
    if isinstance(eligible, str):
        raise ValueError(
            f"`eligible` is `any` or a sequence of principals, not the text `{eligible}`: "
            f"a principal is named as `[{eligible!r}]`"
        )
    named = list(eligible)
    if not named:
        raise ValueError("`eligible` names one principal at least, or is `any`")
    return named


def _named_twice(seats: Sequence[str]) -> str | None:
    """The seat of a list named a second time first, in the list's order, which `selection_repeats`
    names as its `address`; None where each is named once."""
    seen: set[str] = set()
    for seat in seats:
        if seat in seen:
            return seat
        seen.add(seat)
    return None


class _NoAnswer(Exception):
    """No whole answer came: `sent` where the request may have reached the server, and `nowhere`
    where the server's host cannot be reached, which is never tried again."""

    def __init__(self, why: str, sent: bool, nowhere: bool = False) -> None:
        super().__init__(why)
        self.why = why
        self.sent = sent
        self.nowhere = nowhere


#: What a lookup says of a name that has no address; a name server's "try again" is not among it.
_NO_ADDRESS = {socket.EAI_NONAME, getattr(socket, "EAI_NODATA", socket.EAI_NONAME)}

#: What an attempt to connect says where no route leads to the host.
_NO_ROUTE = {errno.EHOSTUNREACH, errno.ENETUNREACH}


def _nowhere(error: OSError) -> bool:
    """Whether `error`, of an attempt to connect, says that the host cannot be reached: its name
    has no address, or no route leads to it."""
    if isinstance(error, socket.gaierror):
        return error.errno in _NO_ADDRESS
    return error.errno in _NO_ROUTE


class Client:
    """A client of one munus server, in one space, as one principal.

    `server` is the server's URL: `https://<host>[:<port>]`, port 443 where it names none, its
    certificate checked by `context`, the system's roots and the host's name where none is given;
    or `http://<host>[:<port>]`, port 80 where it names none, called only at an address of this
    machine or a private network, which the client looks up and connects to itself, and never
    with `context`. `token` is called for the bearer token at every attempt, and the white space
    round what it gives is left out; `principal` is stated in development, and left out where the
    token says who calls. `timeout` bounds one attempt's connection, and its answer beside what a
    wait holds; `deadline` bounds every attempt of one call. A host whose name has no address, or
    to which no route leads, is said at once, and so is a server the client does not trust.
    """

    def __init__(
        self,
        server: str,
        token: Callable[[], str],
        *,
        principal: str | None = None,
        space: str = "dev",
        timeout: float = 10.0,
        deadline: float = 10.0,
        pause: float = 0.05,
        longest: float = 1.0,
        context: ssl.SSLContext | None = None,
    ) -> None:
        secured, self._host, self._port = address(server)
        #: The server's URL in its one written form, which this client's retries name.
        self._written = written(server)
        #: What checks the server's certificate, over `https`; none over `http`.
        self._context = (ssl.create_default_context() if context is None else context) if secured else None
        self.server = server
        self.token = token
        self.principal = principal
        self.space = space
        self.timeout = timeout
        self.deadline = deadline
        self.pause = pause
        self.longest = longest
        #: Each act a turn watches, by id, until the turn forgets it: its receipt once `again` has
        #: answered one, none until then.
        self._watched: dict[str, Receipt | None] = {}
        #: What the acts made as each seat this client registered say they are made under: the hold
        #: its last registration there was answered with, and the incarnation it was last told of
        #: that hold, where it was told one.
        self._under: dict[str, dict[str, str]] = {}
        #: The last hold each seat's registrations were answered with together with an incarnation,
        #: and that incarnation.
        self._starts: dict[str, dict[str, str]] = {}

    # Acts.

    def act(self, act: dict[str, Any]) -> Receipt:
        """Sends `act`, as the wire spells it, and answers its receipt. An act with no `id` is given
        one first, which every attempt sends."""
        if "id" not in act:
            act = {"id": "c-" + uuid.uuid4().hex, **act}
        body = json.dumps(act, separators=(",", ":"), ensure_ascii=False).encode()
        retry = Retry(self._written, self.space, self.principal, act["id"], digest.of(act), body)
        return self._kept(retry, landed=False)

    def again(self, retry: Retry) -> Receipt:
        """Sends `retry` again, byte for byte, and answers the act's receipt; where a turn watches
        the act (`watch`), the client keeps that receipt for it (`settled`), whatever an earlier
        `again` raised. A retry may have been sent before, by this client or another, so it is sent
        as an act that may have landed: only its receipt, or the plane's refusal, a 409 that is the
        wire's, makes it sure, and a second 401, a refusal given before the act's id is read, as a
        proxy's 429 or 409, a token it cannot send, or an issuer that raises, leaves it unsure. An
        apply whose pass failed raises `PlanEnded` with its receipt, as `apply` does."""
        if (written(retry.server), retry.space, retry.principal) != (self._written, self.space, self.principal):
            raise ValueError("a retry is sent again only to its own server, space and principal")
        return _applied(self._kept(retry, landed=True))

    def _kept(self, retry: Retry, *, landed: bool) -> Receipt:
        """Sends `retry`, where `landed` says whether it may have landed before, and answers the
        act's receipt, which the client keeps where a turn watches the act; a take of a seat keeps
        the hold it began (`_begun`)."""
        receipt = self._sent(retry, landed=landed)
        self._begun(json.loads(retry.body), receipt)
        if retry.id in self._watched:
            self._watched[retry.id] = receipt
        return receipt

    def _begun(self, act: dict[str, Any], receipt: Receipt) -> None:
        """Keeps the hold that `receipt` says `act` began, where `act` takes the seat it is made
        as: what this client's acts as that seat are made under from now on (`_act`). The
        answer to a retry names no incarnation once a newer start, or the hold's end, has come
        since. The client then keeps the one it was last told of that hold (`_starts`), so that one
        that another start replaced is still refused."""
        seat = act["as"]["seat"] if isinstance(act.get("as"), dict) else None
        if act["act"] != "take" or seat not in act.get("declared", []):
            return
        for opened in receipt.get("opened", [])[:1]:
            hold = {"hold": opened["fact"]}
            if "incarnation" in receipt:
                self._starts[seat] = {**hold, "incarnation": receipt["incarnation"]}
            told = self._starts.get(seat, hold)
            self._under[seat] = told if told["hold"] == opened["fact"] else hold

    def watch(self, id: str) -> None:
        """Keeps the receipt that `again` answers of the act `id` from now on, until `forget`: what
        a turn does with its attend left unsure, so that it counts as ended once this client has
        settled that attend (`settled`)."""
        self._watched.setdefault(id, None)

    def forget(self, id: str) -> None:
        """Keeps nothing more of the act `id`: what a turn does once it has ended."""
        self._watched.pop(id, None)

    def settled(self, id: str) -> Receipt | None:
        """The receipt of the act `id`, where a turn watches it and `again` has since answered it;
        none otherwise."""
        return self._watched.get(id)

    def _sent(self, retry: Retry, *, landed: bool) -> Receipt:
        """Sends `retry`, byte for byte, until it is sure or the deadline passes, and answers the
        act's receipt; `landed` says whether it may have landed before the call."""
        renewed = False
        pause = self.pause
        ends = time.monotonic() + self.deadline
        while True:
            asked = 0.0
            try:
                status, problem, answer, asked = self._attempt("acts", retry.body, self._issued(retry, landed))
            except _NoAnswer as missing:
                landed = landed or missing.sent
                why = missing.why
                if missing.nowhere:
                    raise Unsure(retry, why) from None
            except (ValueError, Untrusted) as unsendable:
                # A token this attempt cannot send, or a server it does not trust with it, is sent
                # nothing, but an attempt before it may have landed: the act is then unsure, never
                # refused as though nothing was sent.
                if landed:
                    raise Unsure(retry, f"{unsendable}, after an attempt that may have landed") from None
                raise
            else:
                if status == 200 and isinstance(answer, dict) and problem is None:
                    if answer.get("id") == retry.id and answer.get("digest") == retry.digest:
                        return answer  # type: ignore[return-value]
                    landed, why = True, "a receipt of another act"
                elif status == 401:
                    if not renewed:
                        renewed = True
                        continue
                    if landed:
                        raise Unsure(retry, "401 after an attempt that may have landed")
                    raise Unauthenticated("the server did not take the call's token, read twice")
                elif problem is not None:
                    reason, code = problem.get("reason"), problem.get("code")
                    decided = status == PLANE or (400 <= status < 500 and reason == "id_conflict")
                    if decided and _planes(problem):
                        raise refusal(problem)
                    if (400 <= status < 500 or status == 501) and code != "transient":
                        if landed:
                            raise Unsure(retry, f"`{reason}` after an attempt that may have landed")
                        raise refusal(problem)
                    landed, why = True, f"`{reason}`"
                else:
                    landed, why = True, f"an answer of status {status} that is not a receipt"
            waited = max(pause, asked)
            if time.monotonic() + waited > ends:
                raise Unsure(retry, why)
            time.sleep(waited)
            pause = min(pause * 2, self.longest)

    def _issued(self, retry: Retry | None = None, landed: bool = False) -> str:
        """The token the caller's issuer gives for one attempt, read in a frame of its own and
        handed straight to the attempt, so that no frame that outlives the attempt holds it. Where
        the issuer raises, this attempt sends nothing: an act, `retry`, an attempt of which may have
        landed before it (`landed`), is then unsure, its retry kept so that it is never made again
        as a new act, naming the error's class alone, since its words may quote what it was minting,
        and raised from it; else the issuer's own error is raised as it is."""
        try:
            return self.token()
        except Exception as error:
            if retry is not None and landed:
                raise Unsure(
                    retry, f"the token could not be read ({type(error).__name__}), after an attempt that may have landed"
                ) from error
            raise

    def send(
        self,
        as_: str,
        to: str | Sequence[str],
        content: Any,
        *,
        about: str | None = None,
        reply_by: int | None = None,
        joins: bool = False,
        thread: str | None = None,
        context: str | None = None,
        deadline: int | None = None,
        turn: str | None = None,
        parent: str | None = None,
        wake: bool = False,
        plan: bool = False,
        expires: int | None = None,
        id: str | None = None,
    ) -> Receipt:
        """Sends `content` to the seat `to`, made as `as_`, with a deadline, an instant of the
        ledger's time in seconds, and a turn, its name or `none`, where given (§4.2, §10); asking
        for a wake at `to` where `wake` is true, which the receipt's `wake` says was decided (§8.4,
        rule 7).

        `to` may be a list of seats, any sequence but a text, stated first as a list in its order:
        the plane reads it as one selection and opens a task at each of its seats, its receipt's
        `opened` naming their message, the root of the copies, or the one task of a list of one, and
        giving no outcome (§4.7, §13); `wait` on that message lists each task by its `id`. A list
        that names no seat raises `EmptySelection`, and one that names a seat twice
        `SelectionRepeats`, its `address` the seat whose second mention comes first, before
        anything is sent, as the plane refuses each; the plane refuses a list beside `about` or
        `thread`, `about_on_a_selection`.

        Where nobody holds an address the send is to, its receipt's `unheld` names it, while a task
        the send opened there is still open.

        `about` names a task: from one of its two seats to the other, what is sent joins the task
        while it is open, and the receipt's `opened` names the message; else it opens a new one.
        With it, `reply_by`, an instant of the ledger's time, makes a message from the task's holder
        a question, which stops the task's clock until the reply or that time; and `joins` refuses
        the send, `closed` once the task has ended, where it would open a new one (§4.3).

        `parent` names the task the send is for, one that `turn` fetched: needed where that turn
        fetched several and the send opens a new task, which is then made under it, and a turn that
        fetched one task needs none (§10). The plane refuses a send that needs one and names none
        `parent_unnamed`, a task the turn did not fetch `not_fetched`, and a parent with no turn
        `parent_without_turn`; a send that joins its task reads no parent. A turn of `Client.turn`
        sends in itself (`Turn.send`).

        `thread` names the first message of a conversation, in which the send opens a new task. A
        send about neither starts a conversation, which `context` names in its sender's own words,
        256 characters at most, shown to whoever is shown what it says (§4.1).

        `plan` makes the send a plan, which is recorded and sends nothing until its author applies
        it (`apply_read`, `apply`): its receipt's `opened` names the gated act it waits as, which
        `read_gated` reads, and its `plan` the digest an apply names. `expires`, an instant of the
        ledger's time, is when it expires unapplied, else the plane's own term (§5).

        Raises `ValueError`, before anything is sent, where two of these say what no one send does:
        `about` with `thread`, `context` with either, `reply_by` or `joins` without `about`,
        `joins` with a deadline or a parent, or `expires` without `plan`."""
        if about is not None and thread is not None:
            raise ValueError("a send is about a task, or in the thread of a message, one of the two")
        if context is not None and (about is not None or thread is not None):
            raise ValueError("a send about a task or in a thread names no conversation of its own")
        if about is None and (reply_by is not None or joins):
            raise ValueError("a send that waits for a reply, or may only join, says what task it is about")
        if joins and deadline is not None:
            raise ValueError("a send that may only join opens no task for a deadline to end")
        if joins and parent is not None:
            raise ValueError("a send that may only join opens no task to be made under a parent")
        if expires is not None and not plan:
            raise ValueError("a send expires unapplied only as a plan")
        declared: list[Any] = [to if isinstance(to, str) else list(to)]
        if not isinstance(to, str) and not to:
            raise EmptySelection(digest.problem("empty_selection", {}))
        twice = None if isinstance(to, str) else _named_twice(to)
        if twice is not None:
            raise SelectionRepeats(digest.problem("selection_repeats", {"address": twice}))
        if about is not None:
            declared.append(["about", ["task", about]])
        if thread is not None:
            declared.append(["about", ["message", thread]])
        if context is not None:
            declared.append(["context", context])
        if deadline is not None:
            declared.append(["deadline", str(deadline)])
        if expires is not None:
            declared.append(["expires", str(expires)])
        if joins:
            declared.append(["joins", True])
        if parent is not None:
            declared.append(["parent", ["task", parent]])
        if plan:
            declared.append(["plan", True])
        if reply_by is not None:
            declared.append(["reply_by", str(reply_by)])
        if turn is not None:
            declared.append(["turn", turn])
        asks: dict[str, Any] = {"wake": True} if wake else {}
        return self.act(self._act("send", as_, declared, id, content=content, **asks))

    def apply(self, as_: str, plan: str, *, id: str | None = None) -> Receipt:
        """Applies the plan whose digest is `plan`, made as `as_`, the seat that made it: its pass
        sends what it holds, and the receipt names what that opened (§5).

        Raises `PlanEnded` where the plan no longer waits, as where its pass failed, which ends it:
        its `details` hold the `state` a read of its gated act shows, and the failed check's
        values, and its `receipt` the apply's own, which the plane recorded and a retry is answered
        with."""
        return _applied(self.act(self._act("apply", as_, [["plan", plan]], id)))

    def apply_read(self, as_: str, seen: Seen, *, id: str | None = None) -> Receipt:
        """Applies the plan that `seen`, a read of its gated act (`read_gated`), shows, made as
        `as_`: by the digest of the form it shows, which this client computes (`digest.plan`), so
        that what is applied is what was read; a plan the plane knows by another digest refuses it
        `plan_digest`. Raises `ValueError`, before anything is sent, where `seen` shows no plan's
        form."""
        form = seen.get("gated", {}).get("plan", {}).get("form")  # type: ignore[union-attr]
        if form is None:
            raise ValueError("an apply of a read needs the read of a gated act that shows its plan")
        return self.apply(as_, digest.plan(form), id=id)

    def answer(self, as_: str, task: str, content: Any, *, id: str | None = None) -> Receipt:
        """Answers `task` with `content`, made as `as_` (§4.3)."""
        return self.act(self._act("answer", as_, [["task", task]], id, content=content))

    def refuse(self, as_: str, task: str, *, reason: str | None = None, id: str | None = None) -> Receipt:
        """Refuses `task`, made as `as_`, giving `reason`, `declined`, `failed` or `gone`, where given
        (§4.5)."""
        declared: list[Any] = [["reason", reason]] if reason is not None else []
        return self.act(self._act("refuse", as_, [*declared, ["task", task]], id))

    def release(
        self, as_: str, *, task: str | None = None, hold: str | None = None, id: str | None = None
    ) -> Receipt:
        """Gives back `task`, or ends the hold `hold`, made as `as_`: one of the two (§4.4, §3.3)."""
        if (task is None) == (hold is None):
            raise ValueError("a release names a task or a hold, one of the two")
        named = ["task", task] if task is not None else ["hold", hold]
        return self.act(self._act("release", as_, [named], id))

    def take(self, as_: str, task: str, *, id: str | None = None) -> Receipt:
        """Takes `task` into custody, made as `as_` (§4.4)."""
        return self.act(self._act("take", as_, [["task", task]], id))

    def register(self, seat: str, *, incarnation: int | None = None, id: str | None = None) -> Receipt:
        """Takes `seat` as its principal's registration, made as that seat, presenting the live
        `incarnation` where a replica joins it (§3.3). Each act this client then makes as the seat,
        or as one under it, says the start it is made under: once a newer start has replaced it,
        each is refused, raising `Superseded`, and its runtime stops. A take that fails leaves
        the client acting under the start it had."""
        declared: list[Any] = [seat]
        if incarnation is not None:
            declared.append(["incarnation", str(incarnation)])
        return self.act(self._act("take", seat, declared, id))

    def rule(
        self,
        role: str,
        *,
        eligible: Literal["any"] | Sequence[str] | None = None,
        lease: str | None = None,
        match: str | None = None,
        scope: str | None = None,
        id: str | None = None,
    ) -> Receipt:
        """Declares `role`, made as the space's owner (§3.1, §3.2): who may take its seats,
        `eligible`, `any` or the principals that alone may, a sequence of one at least; its `lease`,
        `none`; how a take's seat covers its seats, `match`, `exact` or `prefix`; and its `scope`,
        `key`; each where given. A later rule of the role replaces what it states of it, and ends no
        hold: a principal it leaves out keeps the holds it has until they end.

        Raises `ValueError`, before anything is sent, where `eligible` is a text other than `any` or
        an empty sequence."""
        declared: list[Any] = [role]
        stated = (("eligible", _eligible(eligible)), ("lease", lease), ("match", match), ("scope", scope))
        for name, value in stated:
            if value is not None:
                declared.append([name, value])
        return self.act(self._act("rule", "owner", declared, id))

    def attend(self, as_: str, turn: str, *, id: str | None = None) -> Receipt:
        """Ends the turn `turn`, made as `as_` (§4.6)."""
        return self.act(self._act("attend", as_, [turn], id))

    # Signals.

    def signal(self, signal: dict[str, Any]) -> Signalled:
        """Sends `signal`, as the wire spells it, and answers what was kept."""
        return self._call("signals", signal)  # type: ignore[return-value]

    def pull(self, as_: str, turn: str, tasks: list[str], *, at: str | None = None) -> PullKept:
        """Fetches `tasks` into the turn `turn`, made as `as_`, at the seat `at` where they are not
        at `as_` (§4.6)."""
        return self._pull(as_, turn, tasks, at, [False])

    def _pull(self, as_: str, turn: str, tasks: list[str], at: str | None, reached: list[bool]) -> PullKept:
        """`pull`, setting `reached`'s one cell once an attempt of it may have reached the plane
        (`_call`), which may then have fetched `tasks`: what a turn's pull owes by (`Turn.pull`)."""
        pull: dict[str, Any] = {"as": made_as(as_), "turn": turn, "tasks": tasks}
        if at is not None:
            pull["at"] = at
        return part_of(self._call("signals", {"pull": pull}, reached=reached), "pull")  # type: ignore[no-any-return]

    def cursor(self, as_: str, task: str) -> CursorKept:
        """Reports, made as `as_`, that its runtime has shown its agent the task `task`, after the
        showing: of the tasks a turn fetched, an `attend` ends only those so reported (§4.6, §7)."""
        signal = {"cursor": {"as": made_as(as_), "task": task}}
        return part_of(self.signal(signal), "cursor")  # type: ignore[arg-type,no-any-return]

    def door(
        self, registration: str, url: str, *, wait: int | None = None, at_once: int | None = None
    ) -> DoorKept:
        """Opens the door of `registration` at `url`, with its wait and its hands at once where
        given (§3.4, §8.4)."""
        door: dict[str, Any] = {"registration": registration, "url": url}
        if wait is not None:
            door["wait"] = str(wait)
        if at_once is not None:
            door["at_once"] = str(at_once)
        return part_of(self.signal({"door": door}), "door")  # type: ignore[arg-type,no-any-return]

    def card(
        self,
        registration: str,
        *,
        wait: int | None = None,
        repeat_safe: bool | None = None,
        shared_state: bool | None = None,
        wakeable: bool | None = None,
        arrivals_wake: bool | None = None,
        name: str | None = None,
        summary: str | None = None,
        version: str | None = None,
        skills: Sequence[Skill] = (),
        accepts: Sequence[str] = (),
        gives: Sequence[str] = (),
    ) -> CardKept:
        """States the card of `registration`: what its runtime says of itself (§8.4, §12), among
        it whether what runs there may be woken, and whether each arrival wakes it, which only a
        runtime that may be woken says (§8.4, rule 7). A door whose runtime says it may be woken
        answers a wake's call (`Door.call`).

        It also says what its address is for, to whoever reads it (`read_card`): its `name`, a
        `summary`, its runtime's `version`, its `skills`, each an `id` and a `summary`, with a
        `name`, `tags` and `examples` where they help, and the media types it `accepts` and
        `gives`. The card stands in place of the one before it, whole: what is left out is no
        longer said, `wakeable` among it. The answer is the card as it now stands, with its
        registration; a server before cards said what their address is for answers with the
        registration alone, and keeps none of these words.

        Raises `ValueError`, before anything is sent, where one of the last three is a text."""
        card: dict[str, Any] = {"registration": registration}
        if wait is not None:
            card["wait"] = str(wait)
        if repeat_safe is not None:
            card["repeat_safe"] = repeat_safe
        if shared_state is not None:
            card["shared_state"] = shared_state
        if wakeable is not None:
            card["wakeable"] = wakeable
        if arrivals_wake is not None:
            card["arrivals_wake"] = arrivals_wake
        said = (("name", name), ("summary", summary), ("version", version))
        card |= {field: value for field, value in said if value is not None}
        listed = (("skills", skills), ("accepts", accepts), ("gives", gives))
        for field, values in listed:
            if isinstance(values, str):
                raise ValueError(f"`{field}` is a sequence, and never a text: {values!r}")
            if values:
                card[field] = list(values)
        return part_of(self.signal({"card": card}), "card")  # type: ignore[arg-type,no-any-return]

    # Reads.

    def read(self, as_: str, of: dict[str, str]) -> Seen:
        """Reads `of`, a thing as the wire names it, made as `as_` (§8.3)."""
        return self._call("reads", {"as": made_as(as_), "of": of})  # type: ignore[return-value]

    def read_task(self, as_: str, task: str) -> Seen:
        """Reads the task `task`, made as `as_`."""
        return self.read(as_, {"task": task})

    def read_message(self, as_: str, message: str) -> Seen:
        """Reads the message `message`, made as `as_`, its sender's seat or the seat it is to: who
        said it, and its `text`, what it says (§8.3). The `answer` of a task an answer ended names
        one; any other reader sees `nothing`, as of an id that names nothing."""
        return self.read(as_, {"message": message})

    def read_gated(self, as_: str, gated: str) -> Seen:
        """Reads the gated act `gated`, made as `as_`, the seat that made it: where it stands, and
        for a plan its form, of which an apply names the digest (`apply_read`), and what it says;
        any other reader sees `nothing` (§5, §8.3)."""
        return self.read(as_, {"gated": gated})

    def read_hold(self, as_: str, hold: str) -> Seen:
        """Reads the hold `hold`, made as `as_`: a replica learns the live incarnation so (§3.3)."""
        return self.read(as_, {"hold": hold})

    def read_card(self, as_: str, seat: str) -> Seen:
        """Reads the card of the address `seat`, made as `as_`: what the runtime that serves it says
        it is for and how it is reached (§12), or `nothing` where nobody serves it, several
        principals do, or its runtime gave no card. The server shows it to whoever it lets in,
        whatever `as_` is."""
        return self.read(as_, {"card": seat})

    def read_news(self, seat: str, *, first: int | None = None, after: str | None = None) -> Seen:
        """Reads the news of `seat`, made as `seat`: what came back to it that no report has passed
        yet, the answers, the endings and the messages that joined its tasks among it, in the order
        served, each item with its `mark`; the tasks to take there, or held, are not in it (§4.6).
        It gives every item where no `first` is given; else at most `first` of them, from 1 to
        `LONGEST_PAGE`, and `more` where others follow, which a further read takes as `after`. It
        moves nothing, so the next read gives the same: `show_news` reports what it hands over. Who
        does not attend `seat` is answered `nothing`."""
        page = {name: value for name, value in (("first", first), ("after", after)) if value is not None}
        return self._call("reads", {"as": made_as(seat), "of": {"news": seat}, **page})  # type: ignore[no-any-return]

    def show_news(self, seat: str, show: Callable[[list[NewsItem]], None]) -> NewsKept | None:
        """Hands `show` the news of `seat` (`read_news`), in the order served, a page of at most
        `LONGEST_PAGE` items at a time, and reports each page as shown once `show` has returned None
        of it, by the mark of its last item, made as `seat` (§4.6). Answers what the last report
        kept, or None where nothing was new, or `seat` is not the caller's to attend, and `show` was
        not called.

        **`show` returns nothing, and only once the runtime has shown its agent every item it was
        handed, and what each says.** An item names a message and does not carry its text, so `show`
        reads it: `read_message` of a joined message's `fact`, or of an ending's `answer`. What it
        returns of counts as shown, and no later call hands it over: a `show` that only puts the
        items aside passes answers that nobody read. To keep its page as news, it raises.

        Where `show` raises, its page is not reported, its error is raised as it is, and the next
        call hands that page over again, the pages before it reported already. So it is where `show`
        returns anything but None, which raises `TypeError`: what an `async def` or a generator
        returns has shown nothing yet. A report that comes to no answer raises `Unreachable`, and
        may have counted; one refused `Malformed` did not, and neither did one answered `{}`, with
        no `kept`: `seat` is no longer the caller's, as after a restore of the space. Register again
        where it is not, then call this again."""
        kept: NewsKept | None = None
        after: str | None = None
        while True:
            seen = self.read_news(seat, first=LONGEST_PAGE, after=after)
            if "nothing" in seen:
                return kept
            news = part_of(seen, "news")  # type: ignore[arg-type]
            items = list_of(news, "items", seen)  # type: ignore[arg-type]
            if items:
                report = {"news": {"as": made_as(seat), "mark": items[-1]["mark"]}}
                _nothing_of(show(items))  # type: ignore[func-returns-value]
                kept = part_of(self.signal(report), "news")  # type: ignore[arg-type]
            after = news.get("more")
            if after is None:
                return kept

    def wait(
        self,
        as_: str,
        of: dict[str, str],
        *,
        seconds: int | None = None,
        until: Literal["ended", "asked"] = "ended",
    ) -> WaitedWithAnswer:
        """Waits, made as `as_`, until `of`, a task or a message, has ended or `seconds` have
        passed, the server's 60 where none are given, 0 answered at once (§1.3): answers `ended`,
        `not_ended` or `nothing`, with what the waiter sees, each task a message opened by its `id`. Where `of` is the waiter's own seat,
        it waits until a task waits there for a holder, and answers that `waiting` (`wait_seat`). Where `until` is `asked`, it waits
        until `of` has ended or has a question open, whoever asked it, a task `input_required`, or for a
        message each task it opened ended or asking and one asking, and answers that `asked`. And,
        where it sees one task and an
        answer ended it, `answer`, that message, by a second read. Where that read comes to no
        answer by the deadline, the wait raises `Unreachable` and is safe to make again: what has
        ended is answered at once. Where it fails for good, refused or of no shape, the ending is
        answered without `answer`, and `read_message` of the task's `answer` raises why. `seconds`
        that is not a whole number from 0 to `LONGEST_WAIT`, a `bool`, a text and a float among
        them, raises `ValueError`, nothing sent."""
        hold = _held(seconds)
        also = "" if until == "ended" else f"&until={until}"
        waited: WaitedWithAnswer = self._call(
            lambda left: f"waits?seconds={left}{also}", {"as": made_as(as_), "of": of}, hold=hold
        )
        listed = list_of(waited, "seen", waited)  # type: ignore[arg-type]
        answers = [seen["task"].get("answer") for seen in listed if "task" in seen]
        if len(answers) == 1 and answers[0] is not None:
            try:
                said = self.read_message(as_, answers[0])
            except (Refused, Unauthenticated, NotTheShape):
                return waited
            if "message" in said:
                waited["answer"] = said["message"]
        return waited

    def wait_task(
        self,
        as_: str,
        task: str,
        *,
        seconds: int | None = None,
        until: Literal["ended", "asked"] = "ended",
    ) -> WaitedWithAnswer:
        """Waits, made as `as_`, until the task `task` has ended, or asks where `until` is
        `asked`, or `seconds` have passed; where an answer ended it, `answer` is that message, its
        `text` what it says (`wait`)."""
        return self.wait(as_, {"task": task}, seconds=seconds, until=until)

    def wait_seat(self, seat: str, *, seconds: int | None = None) -> WaitedWithAnswer:
        """Waits, made as `seat`, on that seat until a task waits there for a holder, or `seconds`
        have passed, the server's 60 where none are given: answers `waiting`, or `not_ended`, with
        the seat as it then stands, its `waiting` the tasks a runtime takes before it pulls new
        work. A wait names no task held: a runtime that starts again reads its seat first, whose
        `held` names them (`read`). A waiter that does not attend the seat is refused `not_holder`,
        as an act made as it is (`wait`)."""
        return self.wait(seat, {"seat": seat}, seconds=seconds)

    def wait_changed(
        self, seat: str, task: str, *, joined: int, position: str, seconds: int | None = None
    ) -> WaitedWithAnswer:
        """Waits, made as `seat`, until the task `task` changes past what the seat saw: `joined`
        messages joined to it, read in `position`. Whoever sees the task may wait so, its holder
        for the reply to a question it asked. Answers `changed` where a
        message joined it past those, a reply among them, or it reads in another position;
        `ended` where it ended; `not_ended` once `seconds` pass. It answers at once where the task
        already changed, so a reply that came between two waits is never lost. `seconds` is taken
        as `wait` takes it."""
        hold = _held(seconds)
        also = f"&until=changed&joined={joined}&position={quote(position, safe='')}"
        waited: WaitedWithAnswer = self._call(
            lambda left: f"waits?seconds={left}{also}", {"as": made_as(seat), "of": {"task": task}}, hold=hold
        )
        return waited

    # Turns.

    def turn(self, seat: str, *, name: str | None = None, carry: list[str] | None = None) -> Turn:
        """A turn at `seat`, named `name`, or a name of its own: a context whose pulls and acts are
        made as `seat`, and which ends by `attend` as it closes (§4.6), owing the tasks of `carry`,
        what the turn before it at the seat `carried`."""
        return Turn(self, seat, name, carry)

    # The calls.

    def _act(self, word: str, as_: str, declared: list[Any], id: str | None, **content: Any) -> dict[str, Any]:
        """The act `word`, made as `as_`, stating `declared`, with its content where it has one, and
        the hold it is made under, where this client registered that seat or one above it and the
        act is no take of a seat, which presents its incarnation itself."""
        act: dict[str, Any] = {"act": word, "as": made_as(as_), "declared": declared, **content}
        above = [seat for seat in self._under if f"{as_}/".startswith(f"{seat}/")]
        if above and not (word == "take" and as_ in declared):
            act["under"] = self._under[max(above, key=len)]
        return {"id": id, **act} if id is not None else act

    def _call(
        self,
        route: str | Callable[[int], str],
        shape: dict[str, Any],
        *,
        hold: float = 0.0,
        reached: list[bool] | None = None,
    ) -> Any:
        """Sends `shape` on `route`, again while no answer comes, and answers what came, a JSON
        object: a 200 that is none raises `NotTheShape`, as any answer below 500 that is no
        problem does, the call reaching the plane; `hold` is
        how long the server may hold the call before it answers. A held call's `route` is made of
        the whole seconds left of `hold`, counted from its first attempt, which asks for all of it,
        and each attempt is given its timeout and those seconds, so that a call whose connection
        dropped part-way ends within its own time. `reached`'s one cell is set once an
        attempt was sent and may have reached the plane, as `_sent`'s `landed` is, one ended while
        its request was being written or its answer read among them: whatever ends the call, a
        caller can tell whether it may have moved something."""
        reached = [False] if reached is None else reached
        body = json.dumps(shape, separators=(",", ":"), ensure_ascii=False).encode()
        renewed = False
        pause = self.pause
        begun = time.monotonic()
        ends = begun + self.deadline + hold
        first = True
        while True:
            left = _left(hold, 0.0 if first else time.monotonic() - begun)
            first = False
            path = route if isinstance(route, str) else route(left)
            asked = 0.0
            flying = [False]
            try:
                status, problem, answer, asked = self._attempt(path, body, self._issued(), hold=left, flying=flying)
            except _NoAnswer as missing:
                reached[0] = reached[0] or missing.sent
                if missing.nowhere:
                    raise Unreachable(missing.why) from None
                why = missing.why
            except BaseException:
                reached[0] = reached[0] or flying[0]
                raise
            else:
                if status == 200 and problem is None and isinstance(answer, dict):
                    reached[0] = True
                    return answer
                if status == 401:
                    if not renewed:
                        renewed = True
                        continue
                    raise Unauthenticated("the server did not take the call's token, read twice")
                if problem is None:
                    reached[0] = True
                    if status < 500:
                        raise NotTheShape(status, json.dumps(answer).encode())
                    why = f"an answer of status {status} that is not a problem"
                elif (status < 500 and problem.get("code") != "transient") or status == 501:
                    raise refusal(problem)
                else:
                    reached[0] = True
                    why = f"`{problem.get('reason')}`"
            waited = max(pause, asked)
            if time.monotonic() + waited > ends:
                raise Unreachable(why)
            time.sleep(waited)
            pause = min(pause * 2, self.longest)

    def _attempt(
        self, route: str, body: bytes, token: str, *, hold: float = 0.0, flying: list[bool] | None = None
    ) -> tuple[int, dict[str, Any] | None, Any, float]:
        """One attempt with `token`, read for it from the caller's issuer, given the client's
        timeout and `hold`: its status, the problem or the answer it carries, and the seconds its
        `Retry-After` asks the client to pause before the next, none where it asks none. Raises
        `ValueError` for a token it cannot send, and `Untrusted` where the server is not trusted
        with the token, each having sent nothing. `flying`'s one cell, where given, is set
        immediately before the request is written: from there on, whatever ends the attempt, it
        may have reached the plane."""
        path = f"/v1/spaces/{quote(self.space, safe='')}/{route}"
        headers = {
            "authorization": _bearer(token),
            "content-type": "application/json",
            "accept": ACCEPTED,
        }
        if self.principal is not None:
            headers["munus-principal"] = self.principal
        if self._context is not None:
            connection = http.client.HTTPSConnection(
                self._host, self._port, timeout=self.timeout, context=self._context
            )
        else:
            connection = http.client.HTTPConnection(self._host, self._port, timeout=self.timeout)
        try:
            try:
                if self._context is not None:
                    connection.connect()
                else:
                    connection.sock = self._checked()
            except ssl.SSLCertVerificationError as error:
                raise Untrusted("certificate") from error
            except (ssl.SSLEOFError, ssl.SSLZeroReturnError) as error:
                # A handshake the server cut short, as one going down does, says nothing of its
                # TLS: no connection was made, as the Rust client reads it, and it is tried again.
                raise _NoAnswer(f"no connection: {error}", sent=False) from error
            except ssl.SSLError as error:
                raise Untrusted("handshake") from error
            except TimeoutError as error:
                raise _NoAnswer(f"no connection within {self.timeout:g} s", sent=False) from error
            except OSError as error:
                raise _NoAnswer(f"no connection: {error}", sent=False, nowhere=_nowhere(error)) from error
            if connection.sock is not None:
                connection.sock.settimeout(self.timeout + hold)
            try:
                if flying is not None:
                    flying[0] = True
                connection.request("POST", path, body=body, headers=headers)
                response = connection.getresponse()
                answered = response.read()
            except (OSError, http.client.HTTPException) as error:
                raise _NoAnswer(f"no whole answer: {error}", sent=True) from error
        finally:
            connection.close()
        kind = response.getheader("content-type", "")
        asked = _seconds(response.getheader("retry-after", ""))
        try:
            value = json.loads(answered) if answered else None
        except ValueError:
            return response.status, None, None, asked
        if kind.startswith("application/problem+json") and isinstance(value, dict):
            if value.get("status") == response.status:
                return response.status, value, None, asked
            return response.status, None, value, asked
        return response.status, None, value, asked

    def _checked(self) -> socket.socket:
        """A socket connected in plain `http` to the server, at the first of its host's addresses
        of this machine or a private network that takes it, in the lookup's order: the host is
        looked up once, and the address checked is the address connected to. Raises `Untrusted`,
        `in_clear`, where none is private, before any socket opens; else the last attempt's error
        where none takes it."""
        resolved = socket.getaddrinfo(self._host, self._port, 0, socket.SOCK_STREAM)
        checked = [found for found in resolved if private(str(found[4][0]))]
        if not checked:
            raise Untrusted("in_clear")
        failed = OSError(errno.ECONNREFUSED, "no address took the connection")
        for family, kind, protocol, _, address in checked:
            made = socket.socket(family, kind, protocol)
            try:
                made.settimeout(self.timeout)
                made.connect(address)
            except OSError as error:
                made.close()
                failed = error
            else:
                return made
        raise failed
