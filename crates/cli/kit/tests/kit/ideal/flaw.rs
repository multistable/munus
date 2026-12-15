// SPDX-License-Identifier: Apache-2.0
//! The one way the driver in memory fails, or none: each flaw a journey is written to catch.

/// The one way the driver fails, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flaw {
    /// It fails in no way.
    None,
    /// It serves each ending twice.
    ServesTwice,
    /// It ends an expired task as completed.
    EndsCompleted,
    /// It answers an ending from the deadline it was told, not from what has ended.
    Remembers,
    /// It accepts a fault and never injects it.
    DropsTheFault,
    /// It cannot make the courier's pass.
    NoCourier,
    /// Its courier ends every open task at any pass, before its deadline too.
    ExpiresEarly,
    /// It takes a retry under an id for a new act.
    RetriesAsNew,
    /// It keeps a recipient's question as any remark, and the task waits for no reply.
    TakesNoQuestion,
    /// It answers an id sent again with other content as a retry.
    NoIdConflict,
    /// It names another line where the limit for a pair refuses.
    MisnamesTheLine,
    /// It stands no limit for a pair.
    NoLine,
    /// It cannot be started again.
    NoRestart,
    /// It forgets, when started again, the ids of the acts it holds.
    ForgetsOnRestart,
    /// Nothing ever falls due: its courier writes nothing.
    NeverDue,
    /// It answers how many tasks wait from the sends it answered, not from what it holds.
    WaitingFromMemory,
    /// It answers a send under an id it answered before from that answer, whatever it holds.
    RetryFromMemory,
    /// Its limit for a pair refuses only the agent registered first.
    OneSideOnly,
    /// It answers a retry with the act as recorded, and also opens a second task.
    HiddenSecondTask,
    /// It starts its count of made task ids again from nothing when it is started again.
    ResetsCountsOnRestart,
    /// It refuses an id sent again with other content as a repeat, not `id_conflict`.
    RefusesAsRepeat,
    /// It answers a new send to a recipient that holds an open task of the same sender with that
    /// task, and opens none; so its limit for a pair, which counts tasks, never cuts a loop off.
    MergesSends,
    /// It answers a retry with the message the act said, not the task it opened.
    NamesTheMessage,
    /// It reads every task it holds as one that waits, ended or not.
    EverythingWaits,
    /// It answers a pull with the tasks the pull names, whatever its turn has fetched, and refuses
    /// none.
    PullFromMemory,
    /// A pull made again in its turn fetches again a task the turn fetched before.
    PullCountedTwice,
    /// A pull ends each task it fetches, completed by attention.
    ShownIsDone,
    /// A take ends its task, completed by attention.
    TakenIsDone,
    /// It keeps no cursor.
    CursorKeepsNothing,
    /// Its attend completes each task its turn fetched, whether or not a cursor showed it.
    AttendWithoutCursor,
    /// It refuses an answer made again under its id whose first landed, as on a task that has
    /// ended.
    RefusesAnAnswerMadeAgain,
    /// It serves the ending an answer made, and tells the sender nothing of what the answer says.
    TellsNoAnswer,
    /// Its answer never meets a fault armed for it: the write lands and is answered as done, and
    /// the fault falls on nothing.
    AnswersOverTheFault,
    /// A cursor ends its task, completed by attention, before any attend.
    CursorIsDone,
    /// A pull leaves out of what it shows each task a cursor has passed, whichever session of its
    /// agent reported the cursor.
    PullLeavesOutWhatACursorPassed,
    /// A session that starts where another was loses what that one had in hand: it waits nowhere,
    /// and no one is told.
    StartLosesWhatWasInHand,
    /// Its attend ends each task in its agent's hands that a cursor has passed, whether or not the
    /// turn it ends showed it.
    AttendEndsWhatACursorPassed,
    /// A turn outlives the session that opened it: the next session's turn of the same name is
    /// the same turn.
    TurnsOutliveTheirSession,
    /// A pull gives what was said of a task at its first showing alone.
    SaysItOnce,
    /// A pull that names several tasks fetches the first alone.
    PullFetchesTheFirstAlone,
    /// A pull that names a task at its line of showings stops whole, as not built.
    PullStopsWholeAtTheLine,
    /// It keeps no line of showings: a task is shown a fourth time, and never set aside.
    ShownAFourthTime,
    /// It tells the owner alone that a task was set aside, and not its sender.
    SenderNotTold,
    /// It tells the sender alone that a task was set aside, and not the owner.
    OwnerNotTold,
    /// It tells the agent too that a task was set aside.
    AgentToldToo,
    /// It forgets a task it sets aside, which then waits nowhere.
    ForgetsWhatItSetsAside,
    /// It reads the owner's words at the last sender's address, and that sender's at the owner's.
    OwnerReadAtTheLastSender,
    /// It counts a turn that finished towards the line of showings.
    CountsFinishedTurns,
    /// A pull sets aside the first of its tasks at the line, and shows the rest a fourth time.
    SetsAsideOneAPull,
    /// A pull whose tasks are all at the line is refused `not_held`.
    RefusesAPullAllAtTheLine,
    /// A turn that finished keeps the count of showings as it stood, where it starts it again.
    FinishedTurnKeepsTheCount,
    /// Its line of releases is met one release early.
    ReleasesOneEarly,
    /// It counts the showings in the order their turns ended, as far as each turn says: at its
    /// attend, or, not attended, when its hour ran out or now, whichever is sooner; where it
    /// counts them in the order of the pulls that made them.
    CountsByWhenTurnsEnded,
}
