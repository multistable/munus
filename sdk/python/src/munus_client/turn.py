# SPDX-License-Identifier: Apache-2.0
"""A runtime's turn at a seat (§4.6), and how it ends: an `attend` ends only what its caller saw.

A turn is opened by its first pull, which fetches tasks the runtime holds into it, and is ended by
`attend`, naming it, which completes each task the turn fetched that the cursor shows was shown
and that nothing else ended. Inside it the runtime answers, refuses or gives back what it was
shown, may take a task again, and sends messages of its own; `Turn` makes each act as the turn's
seat, and names the turn in each message it sends (§10).

**What counts as shown.** A task counts as shown once a pull of the turn has returned it to the
caller, and only then: what `Turn.pull` answers, and what `Turn.end` hands back. The duty's own
pulls show nothing.

**The duty before `attend`.** An `attend` may end any task its turn fetched, and the plane cannot
know which answers reached the runtime. So where a pull of the turn failed after an attempt of it
was sent and may have reached the plane, whatever then ended it, a refusal on a later attempt
among them, or came to no answer, either of which may have fetched what it named, or the runtime
took again a task the turn had fetched, a take whose answer was lost counting as held, the turn
pulls again before it attends, naming each such task it has not seen end or given back. A pull that
failed before anything it sent may have reached the plane owes nothing, unless it came to no answer
at all (`Unreachable`), which owes as before, whether or not anything was sent.
A duty's pull refused `not_held` is made again a task at a time, each refused one given up; the
duty is met once each is answered or given up, and once the turn has ended.

**The end** (`Turn.end`): it meets the duty; where the duty's pulls list a task the turn holds that
its caller was never shown, it makes no cursor and no `attend`, and hands those tasks back, now
shown, for the caller to handle before it ends the turn again. What a duty's pull lists stays on
the turn until it is handed back, so an `end` that raises on a later pull loses none of it, and
the next `end` hands it back. Otherwise it reports, then attends. A cursor is reported for each task
the turn showed, in the order shown, but for one it answered, refused or gave back itself, or may
have, and has not taken again; the attend then completes each task so reported that its seat still
holds and has not taken on. It may have where that act came to no answer (`Unsure`), or where
anything but a failure of the client's own ended its call, and the task may be another's since:
only a take of it that lands has it reported again. The first report that comes to no answer is
the last, and the turn is attended all the same: the `attend` may then end less than it would
have, never more.
A turn past its line, an hour from its first pull, is told to the caller as `TurnEnded`, whether
the duty found work or not.

**An attend left unsure.** An `attend` whose answers are lost raises `Unsure`, and the turn keeps
its retry: it may have ended the turn. The turn then ends by that attend alone, never by a new one,
which the plane would refuse `no_such_turn` once the first had landed. Its client watches that
attend (`Client.watch`): settled through the client's `again`, by the caller or by a further
`end`, which sends it again under its id, the turn counts as ended, whatever an earlier `again`
raised, and a further `end` answers from the client's record of that receipt (`Client.settled`),
sending nothing. An attend that another client, or a later process, sent again is not in that
record: the turn counts as ended at its next `end`, which sends it again once more and is answered
its receipt. Once the turn has ended, its client keeps nothing of it.

**As a context**, a turn whose body returns ends, raising `UnseenTasks` where tasks are handed
back, the turn still open; one whose body raises neither pulls nor attends, and ends unfinished at
its line, so that a task its runtime cannot get through is counted towards being set aside, never
completed for an attention it did not get.

**The carry** (`Turn.carried`). A task the turn showed may stay held once the turn has ended: one
its seat has taken on, one whose report came to no answer or was never made, and any, shown or
still owed, of a turn that passed its line. `carried` then gives the tasks that stay so: each the
turn showed or still owed, that it did not see end or give back, and that a read does not find
closed, a task whose read comes to no answer staying. The run keeps that list, and the next turn at
the seat takes it as its `carry` and owes each task to its duty, so that its end pulls each again
and hands it back, shown, before its cursors and `attend` can end it. A carried task that has since
ended, or been given back, is refused `not_held` and given up, as any owed task is; and a turn
whose pulls were all refused, which the plane never opened, ends with nothing to attend. A turn
that has not ended carries nothing; one whose attend was left unsure has ended once that attend is
settled.
"""

from __future__ import annotations

import uuid
from types import TracebackType
from typing import TYPE_CHECKING, Any

from .errors import MunusError, Refused, UnseenTasks, Unreachable, Unsure, list_of
from .reasons import NoSuchTurn, NotHeld, TurnEnded
from .wire.receipt import Receipt
from .wire.signalled import PullKept, Shown

if TYPE_CHECKING:
    from collections.abc import Callable, Sequence

    from .client import Client
    from .retry import Retry


class Turn:
    """A turn named `name` at `seat`, made by `client`, owing the tasks of `carry`, what the turn
    before it at the seat `carried`: ended by `end`, or as its context closes."""

    def __init__(
        self, client: Client, seat: str, name: str | None = None, carry: list[str] | None = None
    ) -> None:
        self.client = client
        self.seat = seat
        self.name = name if name is not None else "t-" + uuid.uuid4().hex
        #: Each task the turn may have fetched: named by a pull answered, or come to no answer, or
        #: carried, which its duty pulls.
        self.fetched: list[str] = list(carry or [])
        #: Each task the duty names again before `attend`, in the order first owed, the carry first.
        self.owed: list[str] = list(carry or [])
        #: Each task shown to the caller, by a pull's answer or by `end`, in the order shown.
        self.shown: list[str] = []
        #: Each task the turn saw end, or gave back, by its own act.
        self.left: set[str] = set()
        #: Each task whose answer, refusal or give-back by the turn may have landed, or that the
        #: turn gave back and may not have taken again, until a take of it lands: the turn may hold
        #: it no more, and reports it by no cursor.
        self.doubted: set[str] = set()
        #: What the duty's pulls listed and `end` has not yet handed back, in the order listed.
        self.listed: list[Shown] = []
        #: Whether the turn has ended, by `attend` or at its line.
        self.ended = False
        #: Whether a pull of the turn was answered, which opens it.
        self.opened = False
        #: The retry of the turn's `attend` left unsure, until it is settled: the one act that ends
        #: the turn from then on.
        self.attending: Retry | None = None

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
        caller. A pull that fails after an attempt of it may have reached the plane, whatever ended
        it, a refusal or an interrupt among them, or that comes to no answer, may have fetched them,
        and is owed again before the turn attends; one that sent nothing that may have reached owes
        nothing, unless it came to no answer at all (`Unreachable`), which owes as before."""
        reached = [False]
        try:
            kept = self.client._pull(self.seat, self.name, tasks, None, reached)
            shown = [each["task"] for each in list_of(kept, "shown", {"pull": kept})]
        except BaseException as error:
            if reached[0] or isinstance(error, Unreachable):
                joined(self.fetched, tasks)
                joined(self.owed, tasks)
            raise
        joined(self.fetched, tasks)
        self.opened = True
        self.owed = [task for task in self.owed if task not in tasks]
        joined(self.shown, shown)
        return kept

    def send(
        self,
        to: str | Sequence[str],
        content: Any,
        *,
        about: str | None = None,
        reply_by: int | None = None,
        joins: bool = False,
        thread: str | None = None,
        context: str | None = None,
        deadline: int | None = None,
        parent: str | None = None,
        wake: bool = False,
        plan: bool = False,
        expires: int | None = None,
        id: str | None = None,
    ) -> Receipt:
        """Sends `content` to `to`, a seat or a list of seats, naming the turn by itself, and each
        other argument as `Client.send` takes it. `parent` is the task the message is for, one that
        the turn fetched: needed where the turn fetched several and the message opens a new task.
        Where no pull of the turn has been answered yet, the send says `turn: none`, since such a
        turn cannot be named, and the task it opens has no parent (§10)."""
        return self.client.send(
            self.seat,
            to,
            content,
            about=about,
            reply_by=reply_by,
            joins=joins,
            thread=thread,
            context=context,
            deadline=deadline,
            turn=self.name if self.opened else "none",
            parent=parent,
            wake=wake,
            plan=plan,
            expires=expires,
            id=id,
        )

    def answer(self, task: str, content: Any) -> Receipt:
        """Answers `task` with `content`, which completes it."""
        return self.leaving(task, lambda: self.client.answer(self.seat, task, content))

    def refuse(self, task: str, *, reason: str | None = None) -> Receipt:
        """Refuses `task`, giving `reason` where given."""
        return self.leaving(task, lambda: self.client.refuse(self.seat, task, reason=reason))

    def release(self, task: str) -> Receipt:
        """Gives `task` back to its seat, to be handed again."""
        return self.leaving(task, lambda: self.client.release(self.seat, task=task))

    def take(self, task: str) -> Receipt:
        """Takes `task` into custody, again where the turn may have fetched it: then it is owed to
        the duty before `attend`, and so it is where the take may have landed: its answer was lost,
        or anything but a failure of the client's own ended the call, as in `leaving`. A task the
        turn gave back is its own again only by a take known to have landed."""
        try:
            receipt = self.client.take(self.seat, task)
        except BaseException as error:
            if isinstance(error, Unsure) or not isinstance(error, MunusError):
                if task in self.left:
                    self.doubted.add(task)
                self.holding(task)
            raise
        self.doubted.discard(task)
        self.holding(task)
        return receipt

    def holding(self, task: str) -> None:
        """Notes that the turn holds `task` again, by a take that landed or may have: owed to the
        duty where the turn may have fetched it."""
        self.left.discard(task)
        if task in self.fetched:
            joined(self.owed, [task])

    def leaving(self, task: str, act: Callable[[], Receipt]) -> Receipt:
        """Makes `act`, and notes that `task` has ended, or was given back, by it; or that it may
        have, where the act's answers were lost, or where anything but a failure of the client's own
        ended the call, an interrupt among them. Any other failure of the client's own says that the
        act was not recorded."""
        try:
            receipt = act()
        except BaseException as error:
            if isinstance(error, Unsure) or not isinstance(error, MunusError):
                self.doubted.add(task)
            raise
        self.left.add(task)
        return receipt

    def end(self) -> list[Shown]:
        """Ends the turn: answers the tasks its duty found that the caller was never shown, the
        turn left open, or nothing once it has attended, or found it was never opened. Raises
        `TurnEnded` for a turn past its line, and `Unsure` where the attend's answers were lost,
        whose retry the turn keeps: a further `end` sends that attend again, under its id, and
        none at all once it is settled."""
        if self.settled():
            return []
        attending = self.attending
        if attending is not None:
            return self.attended(lambda: self.client.again(attending))
        self.duty()
        unseen = [shown for shown in self.listed if shown["task"] not in self.shown]
        self.listed = []
        if unseen:
            joined(self.shown, [shown["task"] for shown in unseen])
            return unseen
        for task in self.shown:
            if task in self.left or task in self.doubted:
                continue
            try:
                self.client.cursor(self.seat, task)
            except Unreachable:
                break
        return self.attended(lambda: self.client.attend(self.seat, self.name))

    def attended(self, attend: Callable[[], Receipt]) -> list[Shown]:
        """Ends the turn by `attend`: the turn's attend, or its retry. One left unsure keeps its
        retry; a turn that no pull opened, which the plane does not know, ends with nothing to
        attend, and an opened one that the plane does not know raises."""
        try:
            attend()
        except Unsure as unsure:
            self.attending = unsure.retry
            self.client.watch(unsure.retry.id)
            raise
        except TurnEnded:
            self.over()
            raise
        except NoSuchTurn:
            if self.opened:
                raise
        self.over()
        return []

    def over(self) -> None:
        """Notes that the turn has ended, its client keeping nothing more of its attend."""
        self.ended = True
        if self.attending is not None:
            self.client.forget(self.attending.id)
            self.attending = None

    def settled(self) -> bool:
        """Whether the turn has ended: by its attend's receipt, at its line, or by an attend left
        unsure whose receipt its client has since had through `again`."""
        attending = self.attending
        if not self.ended and attending is not None and self.client.settled(attending.id) is not None:
            self.over()
        return self.ended

    def carried(self) -> list[str]:
        """The tasks that stay held once the turn has ended, for the next turn at the seat to take
        as its `carry`: each the turn showed or still owed, that it did not see end or give back,
        and that a read does not find closed, a task whose read comes to no answer, or is refused,
        staying. A turn that has not ended carries nothing; one whose attend was left unsure has
        ended once that attend is settled, through its client's `again` or a further `end`."""
        if not self.settled():
            return []
        staying: list[str] = []
        for task in [*self.shown, *self.owed]:
            if task in self.left or task in staying:
                continue
            try:
                seen = self.client.read_task(self.seat, task)
            except (Unreachable, Refused):
                staying.append(task)
                continue
            if not ("task" in seen and seen["task"]["position"] == "closed"):
                staying.append(task)
        return staying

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
                self.opened = True
            except NotHeld:
                if alone:
                    self.owed.remove(named[0])
                alone = True
                continue
            except TurnEnded:
                self.listed = []
                return
            self.owed = [task for task in self.owed if task not in named]
            for shown in list_of(kept, "shown", {"pull": kept}):
                if all(shown["task"] != seen["task"] for seen in self.listed):
                    self.listed.append(shown)


def joined(into: list[str], tasks: list[str]) -> None:
    """Adds each of `tasks` to `into` that it does not hold, in order."""
    for task in tasks:
        if task not in into:
            into.append(task)
