// SPDX-License-Identifier: Apache-2.0
//! The kit's driver made twice: each call of a journey is made in two spaces, once as the wire
//! carries it, through the machine's `act`, `heard` and `viewed`, and once as the in-process
//! driver makes it, as the kernel's; after each call the two answers, and the two ledgers with the
//! contents kept beside them, are compared, and every difference is kept in words. An act is made
//! in process with the wire's id, digest and content's bytes, which only the wire defines.
//!
//! A pull through the wire shows every task its turn has fetched that its runtime holds, each with
//! its message, so it is compared with what the in-process machine reads of the turn it kept, by
//! the kernel's own rule of what a registration holds, each task with its message said as its
//! sender's seat, of no kind, saying the text its sender sent. Every call is answered from the
//! space reached through the wire, so a journey judges what a client of the wire is told. The
//! words served to the owner's seat that a task was set aside are read as the owner, through the
//! wire made as `"owner"` and in process through the machine's read made as the owner.

mod each;
pub(super) mod heard;
pub mod said;

pub use each::each_beside;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::rc::Rc;

use kernel::acts::{Answering, Made, Releasing, Stated, Taking};
use kernel::saying::send::{Addressed, Send};
use kernel::seats::take::Take;
use kernel::shape::ledger::{Bookmark, Digest, Entry, Generation, Id, Name, Revision, Time};
use kernel::shape::parties::Credential;
use kernel::shape::seats::Seat;
use kit::journey::{Journey, Under};
use kit::scoreboard::{self, Tier};
use kit::{
    Address, Agent, Answer, Driver, Ending, Fault, Refusal, Remark, Remarks, Said, Sent, Shown,
    Task,
};
use machine::Acted;
use serde_json::{Value, json};
use store::{Feed, Followers};
use store_embedded::{Clock as _, Embedded, Memory};
use store_suite::Faults;

use super::apart::{apart, listed};
use super::unread::Unread;
use super::{
    Hands, InProcess, OWNER, Opened, Shared, answered, declare, failed, principal, seat, space,
};

/// What the paired drivers of a test found, shared with the test that reads it: every
/// difference, in words, and how many calls of each kind they compared.
#[derive(Debug, Default)]
pub struct Found {
    /// Every difference, in words.
    pub differences: Vec<String>,
    /// How many calls of each kind were made in both spaces and compared.
    pub calls: BTreeMap<&'static str, usize>,
    /// What each driver's calls answered through the wire that the kit does not read, in order,
    /// by the driver's name.
    pub unread: BTreeMap<String, Vec<Unread>>,
}

/// What the paired drivers of a test found, shared.
pub type Notes = Rc<RefCell<Found>>;

/// A driver that makes each call in two spaces, compares them, and answers from the one reached
/// through the wire.
pub struct Paired {
    /// Its name, which names its two stores and what it keeps in its notes.
    name: String,
    /// The space reached as the kernel's.
    kernel: InProcess,
    /// The space reached through the wire.
    wired: InProcess,
    /// The acts the driver made, which name the ids of those its journey gives none.
    acts: u64,
    /// The agent that sent each task, and what it said, by the task's id.
    senders: BTreeMap<String, (String, String)>,
    /// What it found.
    notes: Notes,
    /// How far each space's ledger has been read and compared: the kernel's, then the wired.
    read: RefCell<[Read; 2]>,
}

/// What a task a pull showed is seen as: its id, its message's author, its kind and its text.
type ShownAs = (String, String, Option<String>, Option<Value>);

impl Paired {
    /// A driver whose two stores in memory are named after `name`, keeping what it finds in
    /// `notes`.
    pub fn named(name: &str, notes: &Notes) -> Self {
        Self {
            name: name.to_owned(),
            kernel: InProcess::named(&format!("{name}-kernel")),
            wired: InProcess::named(&format!("{name}-wired")),
            acts: 0,
            senders: BTreeMap::new(),
            notes: Rc::clone(notes),
            read: RefCell::default(),
        }
    }

    /// The next id of the driver's own acts.
    fn next(&mut self) -> String {
        self.acts += 1;
        format!("kit-{}", self.acts)
    }

    /// Keeps an answer the kit does not read, of a call made through the wire.
    fn unread(&self, unread: Unread) {
        let mut notes = self.notes.borrow_mut();
        notes
            .unread
            .entry(self.name.clone())
            .or_default()
            .push(unread);
    }

    /// Keeps a difference.
    fn differ(&self, what: String) {
        self.notes.borrow_mut().differences.push(what);
    }

    /// Compares the two answers to a call of the kind `kind`, made as `what` says, and the two
    /// ledgers after it.
    fn compare<T: PartialEq + Debug>(
        &self,
        (kind, what): (&'static str, &str),
        kernel: &T,
        wired: &T,
    ) {
        *self.notes.borrow_mut().calls.entry(kind).or_default() += 1;
        if kernel != wired {
            self.differ(format!(
                "{what}: in process {kernel:?}, through the wire {wired:?}"
            ));
        }
        let mut read = self.read.borrow_mut();
        let [kernel_read, wired_read] = &mut *read;
        let in_process = newer(&self.kernel, kernel_read);
        let through = newer(&self.wired, wired_read);
        if in_process != through || kernel_read.entries != wired_read.entries {
            self.differ(format!(
                "after {what}: the ledgers differ, {} entries in process and {} through the wire",
                kernel_read.entries, wired_read.entries
            ));
        }
    }

    /// Makes the act `line` in both spaces: through the wire, and as the kernel's act `who` makes
    /// as `seat` stating `stated`, with the line's id, digest and content; answers the wire's.
    fn both(&self, who: &str, seat: Option<Seat>, stated: Stated, line: &Value) -> Answer<Acted> {
        let act: wire::Act = serde_json::from_value(line.clone()).unwrap();
        let content = (act.content.as_ref())
            .map_or_else(Vec::new, |content| serde_json::to_vec(content).unwrap());
        let mut stated = stated;
        if let Stated::Send(send) = &mut stated {
            let digest = act.content.as_ref().unwrap().digest().unwrap();
            send.content = Digest(digest.as_str().to_owned());
        }
        let made = Made {
            credential: Credential(who.to_owned()),
            space: space(),
            seat,
            capacity: None,
            id: Id(act.id.as_str().to_owned()),
            digest: Digest(act.digest().unwrap().as_str().to_owned()),
            stated,
        };
        let kernel = answered(machine_of(&self.kernel).admit(&principal(who), &made, &content));
        let wired = answered(machine_of(&self.wired).act(&text(who), &BTreeMap::new(), &act));
        let in_process = match kernel {
            Ok(machine::Admission::Landed { .. } | machine::Admission::Retried { .. }) => {
                Answer::Done(())
            }
            Ok(machine::Admission::Refused { verdict, .. }) => super::refused(&verdict.act),
            Ok(machine::Admission::Chartered { role }) => super::chartered(&role),
            Err(error) => failed(error),
        };
        let through = match &wired {
            Ok(Acted::Receipt(_)) => Answer::Done(()),
            Ok(Acted::Refused { refusal, rule }) => {
                Answer::Refused(kit_refusal(refusal, rule.as_ref()))
            }
            Err(error) => failed(error.clone()),
        };
        self.compare(("act", &line.to_string()), &in_process, &through);
        if let Ok(Acted::Receipt(receipt)) = &wired {
            self.unread(Unread::outcome(receipt));
        }
        match wired {
            Ok(acted) => Answer::Done(acted),
            Err(error) => failed(error),
        }
    }

    /// Makes the act `line` in both spaces, as [`Paired::both`], and answers it with nothing.
    fn unit(&self, who: &str, seat: Option<Seat>, stated: Stated, line: &Value) -> Answer<()> {
        match self.both(who, seat, stated, line) {
            Answer::Done(Acted::Receipt(_)) => Answer::Done(()),
            Answer::Done(Acted::Refused { refusal, rule }) => {
                Answer::Refused(kit_refusal(&refusal, rule.as_ref()))
            }
            Answer::Refused(refusal) => Answer::Refused(refusal),
            Answer::Unsure => Answer::Unsure,
            Answer::Failed(what) => Answer::Failed(what),
            Answer::NotBuilt(what) => Answer::NotBuilt(what),
        }
    }

    /// Makes a call that is no act and that the wire does not carry, in both spaces; compares
    /// the answers, and answers the wired space's.
    fn twice<T: PartialEq + Debug>(
        &mut self,
        what: &'static str,
        call: impl Fn(&mut InProcess) -> Answer<T>,
    ) -> Answer<T> {
        let kernel = call(&mut self.kernel);
        let wired = call(&mut self.wired);
        self.compare((what, what), &kernel, &wired);
        wired
    }
}

impl Driver for Paired {
    fn open(&mut self) -> Answer<()> {
        for world in [&mut self.kernel, &mut self.wired] {
            let hands = Hands::default();
            let place = match Memory::new(&world.name, hands.clone()) {
                Ok(place) => place,
                Err(error) => return Answer::Failed(format!("the store: {error:?}")),
            };
            let anchor = Shared::default();
            let machine = match Opened::machine(&place, &anchor) {
                Ok(machine) => machine,
                Err(what) => return Answer::Failed(what),
            };
            if let Err(error) = answered(machine.make()) {
                return failed(error);
            }
            world.opened = Some(Opened {
                machine,
                place,
                anchor,
                hands,
            });
        }
        let id = self.next();
        let line = json!({"id": id, "act": "rule", "as": "owner",
            "declared": ["agent", ["eligible", "any"], ["scope", "key"]]});
        self.unit(OWNER, None, declare(), &line)
    }

    fn register(&mut self, agent: &Agent) -> Answer<()> {
        let id = self.next();
        let line = json!({"id": id, "act": "take", "as": {"seat": at(&agent.0)},
            "declared": [at(&agent.0)]});
        let take = Stated::Take(Taking::Seat(Take {
            seat: seat(&agent.0),
            incarnation: None,
        }));
        self.unit(&agent.0, None, take, &line)
    }

    fn send(&mut self, from: &Agent, said: &Said) -> Answer<Sent> {
        let now = self
            .wired
            .opened
            .as_ref()
            .map_or(0, |opened| opened.hands.now().0);
        let deadline = now.saturating_add(said.within);
        let line = json!({"id": said.id, "act": "send", "as": {"seat": at(&from.0)},
            "declared": [at(&said.to.0), ["deadline", deadline.to_string()]],
            "content": said.text});
        let send = Stated::Send(Send {
            to: Addressed::Seat(seat(&said.to.0)),
            content: Digest(String::new()),
            deadline: Some(Time(deadline)),
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
        });
        match self.both(&from.0, Some(seat(&from.0)), send, &line) {
            Answer::Done(Acted::Receipt(receipt)) => match receipt.opened.as_slice() {
                [one] => {
                    let task = one.fact.as_str().to_owned();
                    self.senders
                        .insert(task.clone(), (from.0.clone(), said.text.clone()));
                    Answer::Done(Sent { task: Task(task) })
                }
                other => {
                    Answer::Failed(format!("a send to one seat whose receipt names {other:?}"))
                }
            },
            Answer::Done(Acted::Refused { refusal, rule }) => {
                Answer::Refused(kit_refusal(&refusal, rule.as_ref()))
            }
            Answer::Refused(refusal) => Answer::Refused(refusal),
            Answer::Unsure => Answer::Unsure,
            Answer::Failed(what) => Answer::Failed(what),
            Answer::NotBuilt(what) => Answer::NotBuilt(what),
        }
    }

    fn say(&mut self, from: &Agent, task: &Task, to: &Agent, remark: &Remark) -> Answer<()> {
        self.say_both(from, task, to, remark)
    }

    fn remarks(&mut self, agent: &Agent, task: &Task) -> Answer<Remarks> {
        self.remarks_both(agent, task)
    }

    fn take(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let id = self.next();
        let line = json!({"id": id, "act": "take", "as": {"seat": at(&agent.0)},
            "declared": [["task", task.0]]});
        let take = Stated::Take(Taking::Task(Id(task.0.clone())));
        self.unit(&agent.0, Some(seat(&agent.0)), take, &line)
    }

    fn pull(&mut self, agent: &Agent, name: &str, tasks: &[Task]) -> Answer<Vec<Shown>> {
        self.pulled(agent, name, tasks)
    }

    fn cursor(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        self.shown_through(agent, task)
    }

    fn attend(&mut self, agent: &Agent, name: &str) -> Answer<()> {
        let id = self.next();
        let line = json!({"id": id, "act": "attend", "as": {"seat": at(&agent.0)},
            "declared": [name]});
        let attend = Stated::Attend(Name(name.to_owned()));
        self.unit(&agent.0, Some(seat(&agent.0)), attend, &line)
    }

    fn answer(&mut self, agent: &Agent, task: &Task, id: &str, text: &str) -> Answer<()> {
        let line = json!({"id": id, "act": "answer", "as": {"seat": at(&agent.0)},
            "declared": [["task", task.0]], "content": text});
        let answer = Stated::Answer(Answering::Task(Id(task.0.clone())));
        self.unit(&agent.0, Some(seat(&agent.0)), answer, &line)
    }

    fn release(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let id = self.next();
        let line = json!({"id": id, "act": "release", "as": {"seat": at(&agent.0)},
            "declared": [["task", task.0]]});
        let release = Stated::Release(Releasing::Task(Id(task.0.clone())));
        self.unit(&agent.0, Some(seat(&agent.0)), release, &line)
    }

    fn advance(&mut self, seconds: u64) -> Answer<()> {
        self.twice("advance", |world| world.advance(seconds))
    }

    fn courier(&mut self) -> Answer<()> {
        self.twice("courier", InProcess::courier)
    }

    fn endings(&mut self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        self.endings_both(agent, task)
    }

    fn answer_read(&mut self, sender: &Agent, task: &Task) -> Answer<Option<String>> {
        self.answer_both(sender, task)
    }

    fn asides(&mut self, to: &Address, task: &Task) -> Answer<usize> {
        self.asides_both(to, task)
    }

    fn waiting(&mut self, agent: &Agent) -> Answer<usize> {
        self.waiting_both(agent)
    }

    fn waits(&mut self, sender: &Agent, task: &Task) -> Answer<bool> {
        self.waits_both(sender, task)
    }

    fn arm(&mut self, fault: Fault) -> Answer<()> {
        self.twice("arm", |world| world.arm(fault))
    }

    fn restart(&mut self) -> Answer<()> {
        self.twice("restart", InProcess::restart)
    }
}

/// The machine of a driver's space, which the driver opened before any call that reaches it.
fn machine_of(world: &InProcess) -> &machine::Machine<Faults<Embedded<Hands>>, Shared> {
    &world.opened.as_ref().unwrap().machine
}

/// How far a space's ledger has been read and compared: a handle on its store, the bookmark of the
/// last entry read, and how many entries were read. A ledger only grows, so the entries read and
/// found the same in both spaces stay the same, and each comparison reads only the entries after.
#[derive(Default)]
struct Read {
    /// A handle on the store the ledger is read from, once one is open.
    follower: Option<Embedded<Hands>>,
    /// The bookmark of the last entry read; none before the first.
    after: Option<Bookmark>,
    /// How many entries were read.
    entries: usize,
}

/// The space's entries after the last that `read` read, each with the content kept beside it.
fn newer(world: &InProcess, read: &mut Read) -> Vec<(Entry, Vec<u8>)> {
    let Some(opened) = world.opened.as_ref() else {
        return Vec::new();
    };
    let follower = read
        .follower
        .get_or_insert_with(|| opened.place.open().unwrap());
    let after = read.after.unwrap_or(Bookmark {
        generation: Generation(0),
        revision: Revision(0),
    });
    let Feed::Entries(fed) = answered(follower.feed(&space(), after, 10_000)).unwrap() else {
        panic!("an entry a ledger holds is never too old to read after");
    };
    if let Some(last) = fed.last() {
        read.after = Some(last.at);
    }
    read.entries += fed.len();
    (fed.into_iter())
        .map(|fed| {
            (
                machine::spell::read_entry(&fed.written).unwrap(),
                fed.content,
            )
        })
        .collect()
}

/// The kit's refusal of the wire's `refusal`, with its rule.
fn kit_refusal(refusal: &wire::Refusal, rule: Option<&wire::Text>) -> Refusal {
    let code = serde_json::to_value(refusal.reason()).unwrap();
    Refusal {
        code: code
            .as_str()
            .map_or_else(|| code.to_string(), str::to_owned),
        rule: rule.map(|rule| rule.as_str().to_owned()),
    }
}

/// The wire's seat of the agent named `agent`.
fn at(agent: &str) -> String {
    format!("agent/{agent}")
}

/// `value` as the wire's text.
fn text(value: &str) -> wire::Text {
    wire::Text::new(value).unwrap()
}

/// Every call of every journey, under every fault it runs under, answers through the wire as it
/// does in process, and each journey comes to what it comes to in process alone.
///
/// Scenario: each journey of the kit run once through the paired driver, which makes each act,
/// pull, cursor and read in two spaces, through the wire and as the kit's in-process driver makes
/// it, comparing the answers and the ledgers with their contents after each call; and once
/// through the in-process driver alone. Every run, of either kind, is made on a thread of its own,
/// all at once.
///
/// Expected behavior:
/// - no answer, refusal, failure, ledger or kept content differs between the two spaces, a pull
///   showing through the wire what its turn in process has fetched and its runtime holds, each task
///   with its message said as its sender's seat and the text its sender sent;
/// - acts, pulls, cursors and the reads of endings, of what an answer says, of the words that a task
///   was set aside, of a seat's waiting tasks and of whether a task waits were each made both ways;
/// - each run comes to what it comes to through the in-process driver alone, and every run holds,
///   the question journey's pull made again after its answer was lost among them.
#[test]
fn every_call_of_every_journey_answers_through_the_wire_as_in_process() {
    let alone = |journey: &'static Journey, under: Under| {
        let name = format!("alone-{}-{}", journey.word, under.word());
        ((journey.run)(&mut InProcess::named(&name), under), ())
    };
    let (alone, (paired, found)) = each_beside("paired", || {
        let ((), alone) = apart(&listed(), Tier::InProcess, alone, || ());
        alone.into_iter().map(|(run, ())| run).collect::<Vec<_>>()
    });
    let came = |runs: &[scoreboard::Run]| -> Vec<(String, String, String)> {
        (runs.iter())
            .map(|run| {
                (
                    run.journey.word.to_owned(),
                    run.under.word().to_owned(),
                    format!("{:?}", run.came),
                )
            })
            .collect()
    };

    assert_eq!(found.differences, Vec::<String>::new());
    let kinds: Vec<&str> = found.calls.keys().copied().collect();
    for kind in [
        "act", "answer", "asides", "cursor", "endings", "pull", "waiting", "waits",
    ] {
        assert!(
            kinds.contains(&kind),
            "no call of the kind {kind} was compared: {kinds:?}"
        );
    }
    assert_eq!(came(&paired), came(&alone));
    assert!(
        paired
            .iter()
            .all(|run| run.came == kit::journey::Came::Held),
        "{:#?}",
        came(&paired)
    );
}
