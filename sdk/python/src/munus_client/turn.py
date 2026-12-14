# SPDX-License-Identifier: Apache-2.0
"""A runtime's turn at a seat (§4.6), and how it ends: an `attend` ends only what its caller saw.

A turn is opened by its first pull, which fetches tasks the runtime holds into it, and is ended by
`attend`, naming it, which completes each task the turn fetched that the cursor shows was shown
and that nothing else ended. Inside it the runtime answers, refuses or gives back what it was
shown, and may take a task again; `Turn` makes each act as the turn's seat.

**What counts as shown.** A task counts as shown once a pull of the turn has returned it to the
caller, and only then: what `Turn.pull` answers, and what `Turn.end` hands back. The duty's own
pulls show nothing.

**The duty before `attend`.** An `attend` may end any task its turn fetched, and the plane cannot
know which answers reached the runtime. So where a pull of the turn went unanswered, which may have
fetched what it named, or the runtime took again a task the turn had fetched, a take whose answer
was lost counting as held, the turn pulls again before it attends, naming each such task it has not
seen end or given back. A pull refused, `not_held` or otherwise, fetched nothing, and owes nothing.
A duty's pull refused `not_held` is made again a task at a time, each refused one given up; the
duty is met once each is answered or given up, and once the turn has ended.

**The end** (`Turn.end`): it meets the duty; where the duty's pulls list a task the turn holds that
its caller was never shown, it makes no cursor and no `attend`, and hands those tasks back, now
shown, for the caller to handle before it ends the turn again. What a duty's pull lists stays on
the turn until it is handed back, so an `end` that raises on a later pull loses none of it, and
the next `end` hands it back. Otherwise it reports the cursor through the last task shown, where
one was, so that the `attend` ends nothing unseen, then attends.
A turn past its line, an hour from its first pull, is told to the caller as `TurnEnded`, whether
the duty found work or not.

**As a context**, a turn whose body returns ends, raising `UnseenTasks` where tasks are handed
back, the turn still open; one whose body raises neither pulls nor attends, and ends unfinished at
its line, so that a task its runtime cannot get through is counted towards being set aside, never
completed for an attention it did not get.
"""

from __future__ import annotations

import uuid
from types import TracebackType
from typing import TYPE_CHECKING, Any

from .errors import UnseenTasks, Unreachable, Unsure
from .reasons import NotHeld, TurnEnded
from .wire.receipt import Receipt
from .wire.signalled import PullKept, Shown

if TYPE_CHECKING:
    from .client import Client


class Turn:
    """A turn named `name` at `seat`, made by `client`: ended by `end`, or as its context closes."""

    def __init__(self, client: Client, seat: str, name: str | None = None) -> None:
        self.client = client
        self.seat = seat
        self.name = name if name is not None else "t-" + uuid.uuid4().hex
        #: Each task the turn may have fetched: named by a pull answered, or come to no answer.
        self.fetched: list[str] = []
        #: Each task the duty names again before `attend`, in the order first owed.
        self.owed: list[str] = []
        #: Each task shown to the caller, by a pull's answer or by `end`, in the order shown.
        self.shown: list[str] = []
        #: Each task the turn saw end, or gave back, by its own act.
        self.left: set[str] = set()
        #: What the duty's pulls listed and `end` has not yet handed back, in the order listed.
        self.listed: list[Shown] = []
        #: Whether the turn has ended, by `attend` or at its line.
        self.ended = False

    def __enter__(self) -> Turn:
        return self

    def __exit__(
        self,
        kind: type[BaseException] | None,
        error: BaseException | None,
        trace: TracebackType | None,
    ) -> None:
        if kind is None:
            unseen = self.end()
            if unseen:
                raise UnseenTasks(self, unseen)

    def pull(self, tasks: list[str]) -> PullKept:
        """Fetches `tasks`, held at the turn's seat, into the turn, and answers what it shows the
        caller. A pull that comes to no answer may have fetched them, and is owed again before the
        turn attends; a refused one fetched nothing."""
        try:
            kept = self.client.pull(self.seat, self.name, tasks)
        except Unreachable:
            joined(self.fetched, tasks)
            joined(self.owed, tasks)
            raise
        joined(self.fetched, tasks)
        self.owed = [task for task in self.owed if task not in tasks]
        joined(self.shown, [shown["task"] for shown in kept["shown"]])
        return kept

    def answer(self, task: str, content: Any) -> Receipt:
        """Answers `task` with `content`, which completes it."""
        return self.leaving(task, self.client.answer(self.seat, task, content))

    def refuse(self, task: str, *, reason: str | None = None) -> Receipt:
        """Refuses `task`, giving `reason` where given."""
        return self.leaving(task, self.client.refuse(self.seat, task, reason=reason))

    def release(self, task: str) -> Receipt:
        """Gives `task` back to its seat, to be handed again."""
        return self.leaving(task, self.client.release(self.seat, task=task))

    def take(self, task: str) -> Receipt:
        """Takes `task` into custody, again where the turn may have fetched it: then it is owed to
        the duty before `attend`, and so it is where the take's answer was lost."""
        try:
            receipt = self.client.take(self.seat, task)
        except Unsure:
            self.holding(task)
            raise
        self.holding(task)
        return receipt

    def holding(self, task: str) -> None:
        """Notes that the turn holds `task` again, by a take that landed or may have: owed to the
        duty where the turn may have fetched it."""
        self.left.discard(task)
        if task in self.fetched:
            joined(self.owed, [task])

    def leaving(self, task: str, receipt: Receipt) -> Receipt:
        """Notes that `task` has ended, or was given back, by the act `receipt` records."""
        self.left.add(task)
        return receipt

    def end(self) -> list[Shown]:
        """Ends the turn: answers the tasks its duty found that the caller was never shown, the
        turn left open, or nothing once it has attended. Raises `TurnEnded` for a turn past its
        line."""
        if self.ended:
            return []
        self.duty()
        unseen = [shown for shown in self.listed if shown["task"] not in self.shown]
        self.listed = []
        if unseen:
            joined(self.shown, [shown["task"] for shown in unseen])
            return unseen
        if self.shown:
            try:
                self.client.cursor(self.seat, self.shown[-1])
            except Unreachable:
                pass
        try:
            self.client.attend(self.seat, self.name)
        except TurnEnded:
            self.ended = True
            raise
        self.ended = True
        return []

    def duty(self) -> None:
        """Meets the duty before `attend`, keeping what its pulls list on the turn, each task once,
        until `end` hands it back: so a pull that raises loses nothing an earlier one listed. Once
        the turn has ended it keeps nothing, and its `attend` tells."""
        alone = False
        while True:
            due = [task for task in self.owed if task not in self.left]
            if not due:
                return
            named = due[:1] if alone else due
            try:
                kept = self.client.pull(self.seat, self.name, named)
            except NotHeld:
                if alone:
                    self.owed.remove(named[0])
                alone = True
                continue
            except TurnEnded:
                self.listed = []
                return
            self.owed = [task for task in self.owed if task not in named]
            for shown in kept["shown"]:
                if all(shown["task"] != seen["task"] for seen in self.listed):
                    self.listed.append(shown)


def joined(into: list[str], tasks: list[str]) -> None:
    """Adds each of `tasks` to `into` that it does not hold, in order."""
    for task in tasks:
        if task not in into:
            into.append(task)
