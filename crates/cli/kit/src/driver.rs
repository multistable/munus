// SPDX-License-Identifier: Apache-2.0
//! The driver: what a journey asks of an implementation, in the kit's own words, and what each
//! call may answer.
//!
//! A driver holds one space from [`Driver::open`] to its drop, and a journey makes one driver for
//! each run. It answers each call from the implementation it reaches, never from what it was told
//! before, so that a journey judges the implementation and not the driver. A call it cannot make,
//! or a fault it cannot inject, it answers [`Answer::NotBuilt`] in its own words.

/// What one call of a driver came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer<T> {
    /// It was done, and this is what it gave.
    Done(T),
    /// The implementation refused it.
    Refused(Refusal),
    /// The answer was lost: it may or may not have been done.
    Unsure,
    /// The implementation took it to no answer, for a reason of its own: a store's error, a fault.
    Failed(String),
    /// The driver cannot make the call, or cannot inject the fault, in its own words.
    NotBuilt(String),
}

/// A refusal, as the implementation gave it: its code, and the rule that refused, where one did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The refusal's code.
    pub code: String,
    /// The rule that refused, by its name, where one did.
    pub rule: Option<String>,
}

/// An agent of the fleet, by its name: it registers at its own address and acts from there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Agent(pub String);

impl Agent {
    /// Returns the agent named `name`.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self(name.to_owned())
    }
}

/// An address the implementation serves word of a task to: an agent's own, or the space owner's.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Address {
    /// The address of the agent it names, where its sessions register.
    Agent(Agent),
    /// The address of the space's owner, which no agent holds.
    Owner,
}

/// A task, by the id the implementation gave it when its send was answered.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Task(pub String);

/// What a send says: to whom, its text, how long it may stay open, and the id its sender's
/// client made for it before sending.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// The agent it is sent to.
    pub to: Agent,
    /// Its text.
    pub text: String,
    /// How many seconds from now its task may stay open before it expires.
    pub within: u64,
    /// The id its sender's client made, which a retry repeats.
    pub id: String,
}

/// What an agent says on a task after it was sent: its text, whether it is a question, which waits
/// for a reply, and the id its author's client made for it before sending.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remark {
    /// Its text.
    pub text: String,
    /// Within how many seconds from now a reply is wanted, where it is a question; none where it is
    /// not.
    pub within: Option<u64>,
    /// The id its author's client made, which a retry repeats.
    pub id: String,
}

/// What an agent reads of what was said on a task after it was sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remarks {
    /// Whether the task waits for a reply to its recipient's question.
    pub waits: bool,
    /// The text of each remark, in the order they were made.
    pub said: Vec<String>,
}

/// What a send that was done opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// The task it opened.
    pub task: Task,
}

/// A task a pull shows, with what was said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The task.
    pub task: Task,
    /// What its sender said, as the implementation gave it; none where it gave the task alone.
    pub text: Option<String>,
}

impl Shown {
    /// Returns `task` shown with `text`.
    #[must_use]
    pub fn saying(task: &Task, text: &str) -> Self {
        Self {
            task: task.clone(),
            text: Some(text.to_owned()),
        }
    }
}

/// How a task ended: one of four ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ending {
    /// Its recipient saw to it, in the way this names.
    Completed(Completion),
    /// Its recipient declined it.
    Refused,
    /// Its sender, or a party with the power, withdrew it.
    Canceled,
    /// Its time ran out.
    Expired,
}

/// How a recipient saw to a task it completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Completion {
    /// By an answer.
    Answer,
    /// By attention: a turn that showed it to its agent ran to its end, and nothing was said back.
    Attention,
    /// By a report that it is complete.
    Report,
}

/// A fault a driver injects into the next write the implementation makes durable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Fault {
    /// The write lands, and its answer is lost on the way back.
    LoseTheNextAnswer,
    /// The write fails before it lands: nothing of it is kept.
    FailTheNextCommit,
}

impl Fault {
    /// Returns the fault's name, as the scoreboard writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::LoseTheNextAnswer => "lose-the-next-answer",
            Self::FailTheNextCommit => "fail-the-next-commit",
        }
    }
}

/// What a journey asks of an implementation, in the kit's own words.
pub trait Driver {
    /// Opens a fresh space whose owner is the driver's, with the default lines standing.
    fn open(&mut self) -> Answer<()>;

    /// Registers `agent` at its own address: a session of it starts there. Made again, it is a new
    /// session at the same address, which takes over from the one before, whatever that one left
    /// unfinished; a session that dies only makes no more calls, so no call says it.
    fn register(&mut self, agent: &Agent) -> Answer<()>;

    /// Sends what `said` says, from `from`'s address.
    fn send(&mut self, from: &Agent, said: &Said) -> Answer<Sent>;

    /// Says `remark` on `task` as `from`, one of the task's two parties, to `to`, the other: it opens
    /// no task. From the recipient, one that waits for a reply is a question, which stops the task's
    /// clock until the sender's next remark, or until its time to reply is over.
    fn say(&mut self, from: &Agent, task: &Task, to: &Agent, remark: &Remark) -> Answer<()>;

    /// Returns what `agent`, one of the task's two parties, reads of what was said on `task` after
    /// it was sent.
    fn remarks(&mut self, agent: &Agent, task: &Task) -> Answer<Remarks>;

    /// Takes `task` into the custody of `agent`'s runtime, as a runtime takes a task handed to it:
    /// custody moves, and no duty.
    fn take(&mut self, agent: &Agent, task: &Task) -> Answer<()>;

    /// Gives `task` back from the custody of `agent`'s runtime to its address, as no fault of the
    /// task's: a release, which counts towards the task's line of releases and never its line of
    /// showings. The runtime may take it again.
    fn release(&mut self, agent: &Agent, task: &Task) -> Answer<()>;

    /// Pulls `tasks`, which `agent`'s runtime holds, into its turn named `turn`, opening the turn
    /// where it is not open, and returns every task the turn has fetched, each with what was said,
    /// as the implementation keeps them. A turn's name is its session's: under a name an earlier
    /// session used, a session opens a turn of its own.
    fn pull(&mut self, agent: &Agent, turn: &str, tasks: &[Task]) -> Answer<Vec<Shown>>;

    /// Reports that `agent`'s runtime has shown `task` to its agent: a cursor for that task, which
    /// counts for it alone, until its custody ends.
    fn cursor(&mut self, agent: &Agent, task: &Task) -> Answer<()>;

    /// Ends `agent`'s turn named `turn` by attention.
    fn attend(&mut self, agent: &Agent, turn: &str) -> Answer<()>;

    /// Answers `task` as `agent`, saying `text`, under the id `id` its client made, which a retry
    /// repeats.
    fn answer(&mut self, agent: &Agent, task: &Task, id: &str, text: &str) -> Answer<()>;

    /// Moves the implementation's clock on by `seconds`, and nothing else.
    fn advance(&mut self, seconds: u64) -> Answer<()>;

    /// Makes one pass of what acts on the clock: what has fallen due is done.
    fn courier(&mut self) -> Answer<()>;

    /// Returns each ending of `task` that `agent` has been served, in the order served.
    fn endings(&mut self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>>;

    /// Returns what the answer that ended `task` says, as `sender` reads it; none where no answer
    /// ended it, or the implementation tells the sender of none.
    fn answer_read(&mut self, sender: &Agent, task: &Task) -> Answer<Option<String>>;

    /// Returns how many times `at` has been served word that `task` was set aside: taken back from
    /// its recipient's runtime at one of its two lines, and kept by the implementation until
    /// someone offers it again or it ends. The line of showings is met when the turns that showed
    /// it kept ending unfinished, three in a row by default; the line of releases when its runtimes
    /// kept giving it back by `release`, twelve times by default.
    fn asides(&mut self, at: &Address, task: &Task) -> Answer<usize>;

    /// Returns how many tasks wait at `agent`'s address that no one has seen to: open, neither
    /// shown by a turn that ran to its end nor taken on; a task its runtime only took still waits.
    fn waiting(&mut self, agent: &Agent) -> Answer<usize>;

    /// Returns whether `task`, read by `sender`, is a task that waits at its recipient's address,
    /// open and not yet seen to, as [`Driver::waiting`] counts.
    fn waits(&mut self, sender: &Agent, task: &Task) -> Answer<bool>;

    /// Arms `fault` for the next write the implementation makes durable, and for it alone.
    fn arm(&mut self, fault: Fault) -> Answer<()>;

    /// Ends what serves the space and starts it again over the same store, as after a kill: what
    /// was durable stays, and nothing held only in the process does.
    fn restart(&mut self) -> Answer<()>;
}
