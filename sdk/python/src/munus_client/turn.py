# SPDX-License-Identifier: Apache-2.0
"""A runtime's turn at a seat (§4.6), and the duty it ends with.

A turn is opened by its first pull, which fetches tasks the runtime holds into it and shows their
messages, and is ended by `attend`, naming it. Inside it the runtime answers, refuses or gives back
what it was shown, and may take a task again; `Turn` makes each act as the turn's seat.

**The duty before `attend`.** An `attend` may end any task its turn fetched, and the plane cannot
know which answers reached the runtime. So where a pull of the turn went unanswered, or the
runtime took again a task the turn had fetched, a take whose answer was lost counting as held, the
turn pulls again before it attends, naming each such task it has not seen end or given back. A pull
refused `not_held` is made again a task at a time, each refused one given up. The duty is met once
such a pull is answered or nothing named is still held; and where a pull is refused `turn_ended`,
the turn has ended and no `attend` is made.

**Leaving the turn.** A turn whose body returns meets the duty and attends. One whose body raises
neither pulls nor attends: the turn ends unfinished at its line, so that a task its runtime cannot
get through is counted towards being set aside, and never completed for an attention it did not
get.
"""

from __future__ import annotations

import uuid
from types import TracebackType
from typing import TYPE_CHECKING, Any

from .errors import Unreachable, Unsure
from .reasons import NotHeld, TurnEnded
from .wire.receipt import Receipt
from .wire.signalled import PullKept

if TYPE_CHECKING:
    from .client import Client


class Turn:
    """A turn named `name` at `seat`, made by `client`: a context, attended as it closes."""

    def __init__(self, client: Client, seat: str, name: str | None = None) -> None:
        self.client = client
        self.seat = seat
        self.name = name if name is not None else "t-" + uuid.uuid4().hex
        #: Each task a pull of the turn named, answered or not, in the order first named.
        self.named: list[str] = []
        #: Each task the duty names again before `attend`.
        self.owed: list[str] = []
        #: Each task the turn saw end, or gave back, by its own act.
        self.left: set[str] = set()
        #: Whether the turn has ended, by `attend` or as a pull refused `turn_ended` told.
        self.ended = False

    def __enter__(self) -> Turn:
        return self

    def __exit__(
        self,
        kind: type[BaseException] | None,
        error: BaseException | None,
        trace: TracebackType | None,
    ) -> None:
        if kind is None and not self.ended and self.settled():
            self.client.attend(self.seat, self.name)
            self.ended = True

    def pull(self, tasks: list[str]) -> PullKept:
        """Fetches `tasks`, held at the turn's seat, into the turn, and answers what it showed. A
        pull that comes to no answer is owed again before the turn attends."""
        for task in tasks:
            if task not in self.named:
                self.named.append(task)
        try:
            return self.client.pull(self.seat, self.name, tasks)
        except Unreachable:
            self.owe(tasks)
            raise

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
        """Takes `task` into custody, again where the turn fetched it before: then it is owed to
        the pull before `attend`, and so it is where the take's answer was lost."""
        again = task in self.named
        try:
            receipt = self.client.take(self.seat, task)
        except Unsure:
            if again:
                self.owe([task])
            raise
        self.left.discard(task)
        if again:
            self.owe([task])
        return receipt

    def leaving(self, task: str, receipt: Receipt) -> Receipt:
        """Notes that `task` has ended, or was given back, by the act `receipt` records."""
        self.left.add(task)
        return receipt

    def owe(self, tasks: list[str]) -> None:
        """Owes `tasks` to the pull before `attend`."""
        for task in tasks:
            if task not in self.owed:
                self.owed.append(task)

    def settled(self) -> bool:
        """Meets the duty before `attend`: answers whether the turn is still open to attend."""
        due = [task for task in self.owed if task not in self.left]
        if not due:
            return True
        try:
            self.client.pull(self.seat, self.name, due)
            return True
        except NotHeld:
            pass
        except TurnEnded:
            self.ended = True
            return False
        for task in due:
            try:
                self.client.pull(self.seat, self.name, [task])
            except NotHeld:
                continue
            except TurnEnded:
                self.ended = True
                return False
        return True
