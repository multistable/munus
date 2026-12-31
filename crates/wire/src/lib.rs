// SPDX-License-Identifier: Apache-2.0
//! The published language: the shapes that the command line speaks, with their schemas.
//!
//! Every command prints one [`Output`], as one line of JSON. A command that
//! does not do what was asked carries a [`Refusal`] in it: a [`Code`], which
//! sets the [`ExitClass`], a [`Reason`] from the one registry, who can clear
//! it, as one of [`Answers`], a message, the details and a fix. `describe` and `--help` return a [`Description`]: a
//! [`Leaf`] of the command tree, the [`Tree`], a [`Word`], a
//! [`ReasonEntry`] or a [`CodeEntry`].
//!
//! A sum is closed in code and open on the wire where a client can meet a
//! member that a newer version added: such a member travels as an [`Open`],
//! which keeps the text it does not know. A text whose spelling the wire
//! binds is a type that holds no other: a [`Text`], a [`Path`], a [`Name`] or
//! a [`Section`], and a writer that gives one wrongly meets the crate's one
//! [`Error`]. Each published shape has a JSON Schema committed beside the
//! crate, such as [`OUTPUT_SCHEMA`] and [`DESCRIPTION_SCHEMA`], and examples
//! of it, valid and invalid, in `fixtures/<shape>/`.
//!
//! The kernel's words travel as an [`Act`], which a client sends, made as
//! what a closed [`MadeAs`] says, an [`Entry`] of the ledger and a
//! [`Receipt`], each with its schema; an HTTP answer carries a refusal as a
//! [`Problem`], RFC 9457's form; a typed field of a declared kind is declared
//! as a [`Field`], of a [`FieldType`] from a closed list. A number of 64 bits travels as a [`Natural`]. The
//! kernel compares four digests: an act's, to which its id is bound, its
//! [`Content`]'s, which the guard on repeats compares, the [`Selection`]'s
//! a send is to, which its entry records, and a [`Plan`]'s, which its author's
//! `apply` names; each is a [`Digest`] of a hashed form, RFC 8785, typed by
//! what it is the digest of. `munus restore` makes a fifth and compares it
//! itself: a [`RestorePlan`]'s, which its `--apply` names.
//!
//! Beside its acts, a client sends a [`Signal`], a pull, a cursor for a task or
//! one for what came back, its seat's [`News`], made as an [`AgentSeat`], or its registration's
//! [`Door`] or [`Card`], answered with what munus [`Signalled`]; and a [`Read`] of a [`Thing`],
//! which is answered with what it has [`Seen`]; a wait sends a read too, and is answered
//! [`Waited`], with what is seen. Each has its schema. munus rings a door with a [`Bell`] and takes
//! its [`Rung`], and calls a door to wake what runs there with a [`Call`] and takes its [`Called`],
//! HTTP's stopgap until the specification settles their transport. A client keeps an act whose
//! answer was lost as its [`Retry`], which any client reads.
//!
//! # Examples
//!
//! ```
//! use munus_wire::{Code, Open, Outcome, Output, Reason};
//!
//! let line = r#"{"ok":false,"command":"clam","error":{"code":"usage","reason":"unknown_command","answers":"caller","message":"No command of the tree has this path.","details":{"command":"clam"}},"fix":"Run a command that the next actions give: the nearest paths of the tree or, where none is near, the command that lists the tree.","next_actions":[]}"#;
//! let output: Output = serde_json::from_str(line)?;
//! let Outcome::Refusal { refusal, .. } = output.outcome() else {
//!     return Err("the line is a refusal".into());
//! };
//! assert_eq!(refusal.code(), Code::Usage);
//! assert_eq!(refusal.reason(), &Open::Known(Reason::UnknownCommand));
//! assert_eq!(output.exit_class().number(), 2);
//! assert_eq!(output.line()?, line);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod describe;
mod error;
mod exit;
mod expect;
mod ledger;
mod line;
mod open;
mod operator;
mod output;
mod pairing;
mod read;
mod reason;
mod refusal;
mod retry;
mod text;

pub use describe::{
    Argument, CodeEntry, Description, Effect, EventEntry, Leaf, LeafError, Level, OutputEntry,
    OutputPlace, Placed, ReasonEntry, SettingEntry, SkillEntry, Tree, TreeEntry, TreeSkill, Word,
};
pub use error::Error;
pub use exit::{Code, ExitClass};
pub use ledger::{
    Act, ActName, ActOutcome, Advance, Advanced, AgentSeat, Answer, Author, Bell, Call, Called,
    Capacity, Card, CardKept, CardSeen, Content, Cursor, CursorKept, CustodyEnd, CustodySeen,
    Detail, Digest, Door, DoorKept, DoorSeen, DoorState, Ended, Ending, Entry, Fact, FactKind,
    Field, FieldType, First, GatedSeen, GatedState, HeadSeen, HoldSeen, Item, MadeAs, MessageSeen,
    News, NewsItem, NewsKept, NewsSeen, NothingSeen, Plan, PlanSeen, Position, Problem, Pull,
    PullKept, Purpose, Read, Receipt, Reply, Rung, SeatSeen, Seen, Selection, SelectionSeen,
    SentSeen, Served, Shown, Signal, Signalled, Skill, Strength, TaskSeen, Thing, Under, Until,
    Waited, Wake, WakeDecision, Waking,
};
pub use ledger::{
    LARGEST, LINE_DEFAULTS, LINES, LineForm, LineValue, UNENFORCED, UNENFORCED_LINES, line_form,
};
pub use line::NextAction;
pub use open::{Open, Unknown};
pub use operator::{
    Health, HealthAside, HealthCourier, HealthDoor, HealthDoors, RestoreHead, RestorePlace,
    RestorePlan, SHOWN, UNTRUSTED,
};
pub use output::{Outcome, Output};
pub use reason::{Answers, Reason, Unusable};
pub use refusal::Refusal;
pub use retry::Retry;
pub use text::{Name, Natural, Path, Section, Text};

/// The committed JSON Schema of an output, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::OUTPUT_SCHEMA)?;
/// assert_eq!(schema["title"], "Output");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const OUTPUT_SCHEMA: &str = include_str!("../schemas/output.v1.json");

/// The committed JSON Schema of what `describe` returns, version 2, as its file holds it.
///
/// It is the schema of the result of `describe`'s own leaf.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::DESCRIPTION_SCHEMA)?;
/// assert_eq!(schema["title"], "Description");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const DESCRIPTION_SCHEMA: &str = include_str!("../schemas/description.v2.json");

/// The committed JSON Schema of an act, version 2, as its file holds it.
///
/// Version 2 replaced the seat an act was made as with `as`, the closed
/// choice of [`MadeAs`], which an older reader cannot read.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::ACT_SCHEMA)?;
/// assert_eq!(schema["title"], "Act");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const ACT_SCHEMA: &str = include_str!("../schemas/act.v2.json");

/// The forms of what an act states that the plane reads, as the text of the file that every language reads.
///
/// A list of one object for each act the plane reads: `act`, its word;
/// `form`, the form of its `declared` in words; `valid`, examples of it; and
/// `invalid`, examples of forms the plane does not read, each with `because`.
/// Every example is an act the wire reads, since `declared` is free. The
/// description of `declared` in [`ACT_SCHEMA`] says the same forms in words.
///
/// A client may rely on three things: the text is a JSON list of objects with
/// these four keys; each act the plane reads has one object; and the plane
/// reads an act written in the form of any of its `valid` examples. A later
/// version may add an act, a form, an example or a key, and may word `form`
/// and `because` otherwise, which are for a person to read.
///
/// The `invalid` examples are examples only: they are not every form the plane
/// does not read, and a later version may read one of them. So a client never
/// refuses an act for its likeness to one; the plane answers an act of a form
/// it does not read as not built.
///
/// # Examples
///
/// ```
/// let forms: serde_json::Value = serde_json::from_str(munus_wire::ACT_FORMS)?;
/// assert_eq!(forms[0]["act"], "rule");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const ACT_FORMS: &str = include_str!("../fixtures/act/forms.json");

/// The most bytes of a call's body that a server of the API takes, 1 MiB: past it, the server refuses the call `too_large`, and a client sends nothing.
///
/// An act's content is a message to an agent, a prompt, a question or a
/// result, and the ledger keeps every byte of it for good; a long content is
/// sent as where its reader can fetch it. It is the default limit of common
/// HTTP servers, nginx's among them. A server reads a body past it off, up to
/// twice it, before it answers; a longer body may reach its caller as a reset
/// in place of the refusal. So a client withholds a call past the bound before
/// it sends a byte, and an act withheld so is known not to be recorded.
///
/// # Examples
///
/// ```
/// let act = r#"{"id":"a1","act":"attend","as":"owner","declared":[]}"#;
/// assert!(act.len() <= munus_wire::BODY_BOUND);
/// assert_eq!(munus_wire::BODY_BOUND, 1_048_576);
/// ```
pub const BODY_BOUND: usize = 1_048_576;

/// How the id of a `rule` that a server's charter makes begins: the wire reads no act whose id
/// begins so, so that only the server's start makes one, and the plane can trust the mark.
///
/// # Examples
///
/// ```
/// let line = r#"{"id":"charter:a","act":"attend","as":"owner","declared":[]}"#;
/// assert!(serde_json::from_str::<munus_wire::Act>(line).is_err());
/// assert_eq!(munus_wire::CHARTER, "charter:");
/// ```
pub const CHARTER: &str = "charter:";

/// The committed JSON Schema of an entry of the ledger, version 2, as its file holds it.
///
/// Version 2 put a principal's author under the one key `party`, beside the
/// scope's owner's under `owner`, which an older reader cannot read.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::ENTRY_SCHEMA)?;
/// assert_eq!(schema["title"], "Entry");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const ENTRY_SCHEMA: &str = include_str!("../schemas/entry.v2.json");

/// The committed JSON Schema of a receipt, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::RECEIPT_SCHEMA)?;
/// assert_eq!(schema["title"], "Receipt");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const RECEIPT_SCHEMA: &str = include_str!("../schemas/receipt.v1.json");

/// The committed JSON Schema of a typed field of a declared kind, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::FIELD_SCHEMA)?;
/// assert_eq!(schema["title"], "Field");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const FIELD_SCHEMA: &str = include_str!("../schemas/field.v1.json");

/// The committed JSON Schema of a problem, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::PROBLEM_SCHEMA)?;
/// assert_eq!(schema["title"], "Problem");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const PROBLEM_SCHEMA: &str = include_str!("../schemas/problem.v1.json");

/// The committed JSON Schema of a signal, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::SIGNAL_SCHEMA)?;
/// assert_eq!(schema["title"], "Signal");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const SIGNAL_SCHEMA: &str = include_str!("../schemas/signal.v1.json");

/// The committed JSON Schema of what a signal is answered with, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::SIGNALLED_SCHEMA)?;
/// assert_eq!(schema["title"], "Signalled");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const SIGNALLED_SCHEMA: &str = include_str!("../schemas/signalled.v1.json");

/// The committed JSON Schema of a read, version 1, as its file holds it.
///
/// A wait sends one too.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::READ_SCHEMA)?;
/// assert_eq!(schema["title"], "Read");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const READ_SCHEMA: &str = include_str!("../schemas/read.v1.json");

/// The committed JSON Schema of what a reader sees, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::SEEN_SCHEMA)?;
/// assert_eq!(schema["title"], "Seen");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const SEEN_SCHEMA: &str = include_str!("../schemas/seen.v1.json");

/// The committed JSON Schema of what a wait answers, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::WAITED_SCHEMA)?;
/// assert_eq!(schema["title"], "Waited");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const WAITED_SCHEMA: &str = include_str!("../schemas/waited.v1.json");

/// The committed JSON Schema of a move of a held clock, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::ADVANCE_SCHEMA)?;
/// assert_eq!(schema["title"], "Advance");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const ADVANCE_SCHEMA: &str = include_str!("../schemas/advance.v1.json");

/// The committed JSON Schema of what a held clock answers a move, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::ADVANCED_SCHEMA)?;
/// assert_eq!(schema["title"], "Advanced");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const ADVANCED_SCHEMA: &str = include_str!("../schemas/advanced.v1.json");

/// The committed JSON Schema of a bell, version 1, as its file holds it: what munus rings a door
/// with over HTTP, outside what the specification's conformance covers.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::BELL_SCHEMA)?;
/// assert_eq!(schema["title"], "Bell");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const BELL_SCHEMA: &str = include_str!("../schemas/bell.v1.json");

/// The committed JSON Schema of a door's reply to a bell, version 1, as its file holds it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::RUNG_SCHEMA)?;
/// assert_eq!(schema["title"], "Rung");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const RUNG_SCHEMA: &str = include_str!("../schemas/rung.v1.json");

/// The committed JSON Schema of a space's health, version 1, as its file holds it: what a server
/// answers its operator's read of a space's health.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::HEALTH_SCHEMA)?;
/// assert_eq!(schema["title"], "Health");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const HEALTH_SCHEMA: &str = include_str!("../schemas/health.v1.json");

/// The committed JSON Schema of a wake's call, version 1, as its file holds it: what munus calls
/// a door with over HTTP to wake what runs there, outside what the specification's conformance
/// covers.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::CALL_SCHEMA)?;
/// assert_eq!(schema["title"], "Call");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const CALL_SCHEMA: &str = include_str!("../schemas/call.v1.json");

/// The committed JSON Schema of a door's answer to a wake's call, version 1, as its file holds
/// it.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::CALLED_SCHEMA)?;
/// assert_eq!(schema["title"], "Called");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const CALLED_SCHEMA: &str = include_str!("../schemas/called.v1.json");

/// The committed JSON Schema of an act's literal retry, version 1, as its file holds it: what a
/// client keeps of an act whose answer was lost, which any client reads and sends again.
///
/// # Examples
///
/// ```
/// let schema: serde_json::Value = serde_json::from_str(munus_wire::RETRY_SCHEMA)?;
/// assert_eq!(schema["title"], "Retry");
/// # Ok::<(), serde_json::Error>(())
/// ```
pub const RETRY_SCHEMA: &str = include_str!("../schemas/retry.v1.json");
