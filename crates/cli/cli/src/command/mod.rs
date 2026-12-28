// SPDX-License-Identifier: Apache-2.0
//! The command tree: each leaf as its description declares it, with how its words become arguments and how it runs.

use serde_json::{Map, Value};
use wire::{Leaf, LeafError, NextAction, Outcome, Reason, Refusal, SettingEntry, SkillEntry, Text};

use crate::Error;

mod backing;
mod migrating;
mod random;
mod restoring;
mod state;
mod system;
mod world;

pub use backing::{Backed, Backing, Head, Stored};
pub use migrating::{Asked, Migrated, Migrating, Moved, PASSWORD, Password, Postgres};
pub use random::{Random, SystemRandom, act_id};
pub(crate) use random::{digits, drawn, nonce};
pub use restoring::{
    Composition, Lost, Planned, PutBack, Raise, Raised, Restore, Restored, Restoring, Standing,
};
pub use state::{STATE_DIR, state_directory};
pub use system::{Noting, SystemPlane, trying_again};
pub use world::{Call, Plane, Unanswered, World};

/// The reasons that every leaf lists and that no line of a leaf's own
/// provokes: a fault of the program, the time limit, and a setting the
/// program does not take. The census provokes each once, for every leaf.
///
/// # Examples
///
/// ```
/// assert!(munus_cli::SHARED_REASONS.contains(&wire::Reason::TimedOut));
/// ```
pub const SHARED_REASONS: [Reason; 3] = [
    Reason::InternalError,
    Reason::TimedOut,
    Reason::InvalidSetting,
];

/// What a leaf's run gives: whether it did what was asked, with the arguments
/// it ran with, and the commands that may follow; or the fault that stopped it.
pub type Ran = Result<(Outcome, Vec<NextAction>), Error>;

/// How a leaf reads the words that follow its path, its options aside, into
/// its arguments by name, or refuses them with a reason of usage made from its
/// declaration. The line's reader reads the options that the leaf's template
/// and `parameters` declare, and checks every argument against them.
pub type Resolve = fn(&Leaf, &[&str]) -> Result<Map<String, Value>, Box<Refusal>>;

/// How a leaf runs: on the tree it belongs to, with the arguments its words resolved to.
///
/// A run must be safe to cut at any point: a leaf that passes its time limit
/// is left unfinished while the program prints its refusal and exits.
pub type Run = fn(&Tree, Map<String, Value>) -> Ran;

/// A leaf of the tree: what it declares, the two functions that read its
/// words and run it, and a line that provokes each refusal it lists.
///
/// Its examples, in its declaration, are lines that succeed; its refusing
/// lines are lines that refuse, each with its reason, for every reason it
/// lists but [`SHARED_REASONS`] and those it names unprovoked
/// ([`Command::unprovoked`]). The census runs both.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
/// assert_eq!(describe.leaf().path.as_str(), "describe");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct Command {
    leaf: Leaf,
    resolve: Resolve,
    run: Run,
    refusing: Vec<(Reason, Text)>,
    unprovoked: Vec<Reason>,
}

impl Command {
    /// Returns the leaf that `leaf` declares, whose words `resolve` reads and
    /// which `run` runs, with no refusing line yet.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let again = munus_cli::Command::new(describe.leaf().clone(), describe.resolver(), describe.runner());
    /// assert_eq!(again.leaf(), describe.leaf());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn new(leaf: Leaf, resolve: Resolve, run: Run) -> Self {
        Self {
            leaf,
            resolve,
            run,
            refusing: Vec::new(),
            unprovoked: Vec::new(),
        }
    }

    /// Returns the leaf that `leaf` declares, whose words `resolve` reads and
    /// which `run` runs, listing the reason of each of `refusing` and then
    /// [`SHARED_REASONS`] as its errors, with each line of `refusing` as the
    /// line that provokes its reason.
    ///
    /// # Errors
    ///
    /// [`Error`] when a line is one that the wire refuses, a fault of the program.
    ///
    /// # Examples
    ///
    /// ```
    /// use wire::Reason;
    ///
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let refusing = [(Reason::UnknownName, "munus describe refsued".to_owned())];
    /// let again = munus_cli::Command::listing(describe.leaf().clone(), describe.resolver(), describe.runner(), &refusing)?;
    /// assert_eq!((again.leaf().errors.len(), again.refusing_lines().len()), (4, 1));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn listing(
        leaf: Leaf,
        resolve: Resolve,
        run: Run,
        refusing: &[(Reason, String)],
    ) -> Result<Self, Error> {
        Self::listing_unprovoked(leaf, resolve, run, refusing, &[])
    }

    /// Returns the leaf as [`Command::listing`] does, listing the reasons of `unprovoked` after
    /// those of `refusing` and naming them unprovoked ([`Command::unprovoked`]).
    ///
    /// # Errors
    ///
    /// [`Error`] when a line is one that the wire refuses, a fault of the program.
    ///
    /// # Examples
    ///
    /// ```
    /// use wire::Reason;
    ///
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let refusing = [(Reason::UnknownName, "munus describe refsued")];
    /// let again = munus_cli::Command::listing_unprovoked(
    ///     describe.leaf().clone(),
    ///     describe.resolver(),
    ///     describe.runner(),
    ///     &refusing,
    ///     &[Reason::Unsure],
    /// )?;
    /// assert_eq!(again.leaf().errors.len(), 5);
    /// assert_eq!(again.unprovoked_reasons(), [Reason::Unsure]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn listing_unprovoked(
        mut leaf: Leaf,
        resolve: Resolve,
        run: Run,
        refusing: &[(Reason, impl AsRef<str>)],
        unprovoked: &[Reason],
    ) -> Result<Self, Error> {
        leaf.errors = refusing
            .iter()
            .map(|(reason, _)| *reason)
            .chain(unprovoked.iter().copied())
            .chain(SHARED_REASONS)
            .map(LeafError::from)
            .collect();
        let mut command = Self::new(leaf, resolve, run).unprovoked(unprovoked);
        for (reason, line) in refusing {
            command = command.refusing(*reason, Text::new(line.as_ref())?);
        }
        Ok(command)
    }

    /// Returns the leaf with `line`, a literal command, as the line that provokes `reason`.
    ///
    /// # Examples
    ///
    /// ```
    /// use wire::{Reason, Text};
    ///
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let again = munus_cli::Command::new(describe.leaf().clone(), describe.resolver(), describe.runner())
    ///     .refusing(Reason::UnknownName, Text::new("munus describe refsued")?);
    /// assert_eq!(again.refusing_lines().len(), 1);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn refusing(mut self, reason: Reason, line: Text) -> Self {
        self.refusing.push((reason, line));
        self
    }

    /// Returns the leaf naming `reasons` unprovoked: refusals that no line [`crate::run`] runs can
    /// be made to give, so that the leaf states no line for them; the reason why is each leaf's
    /// to say where it names them. The leaf lists each already.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let serve = tree.command("serve").ok_or("the tree has `serve`")?;
    /// assert!(serve.unprovoked_reasons().contains(&wire::Reason::PortTaken));
    /// assert!(tree.command("describe").ok_or("the tree has `describe`")?.unprovoked_reasons().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn unprovoked(mut self, reasons: &[Reason]) -> Self {
        self.unprovoked.extend_from_slice(reasons);
        self
    }

    /// Returns the reasons that the leaf names unprovoked, which it states no line for.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let serve = tree.command("serve").ok_or("the tree has `serve`")?;
    /// assert!(!serve.unprovoked_reasons().contains(&wire::Reason::DataUnusable));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn unprovoked_reasons(&self) -> &[Reason] {
        &self.unprovoked
    }

    /// Returns each line that the leaf states will refuse, with its reason.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// assert!(describe.refusing_lines().iter().any(|(reason, _)| *reason == wire::Reason::UnknownName));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn refusing_lines(&self) -> &[(Reason, Text)] {
        &self.refusing
    }

    /// Returns what the leaf declares: what `describe <path> --full` prints, and `describe <path>`
    /// and `<path> --help` print short.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// assert!(describe.leaf().timeout_seconds.is_some());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn leaf(&self) -> &Leaf {
        &self.leaf
    }

    /// Returns how the leaf reads its words into its arguments.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let args = (describe.resolver())(describe.leaf(), &["grant"]).map_err(|_| "refused")?;
    /// assert_eq!(args["name"], "grant");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn resolver(&self) -> Resolve {
        self.resolve
    }

    /// Returns how the leaf runs.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let (outcome, _) = (describe.runner())(&tree, serde_json::Map::new())?;
    /// assert!(matches!(outcome, wire::Outcome::Result { .. }));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn runner(&self) -> Run {
        self.run
    }
}

/// The command tree: every leaf that a line can name, by its path, and the world its leaves run in.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let paths: Vec<&str> = tree.commands().iter().map(|command| command.leaf().path.as_str()).collect();
/// assert_eq!(&paths[..11], ["describe", "serve", "config check", "config show", "migrate", "backup", "restore", "doctor", "register", "session", "rule"]);
/// assert_eq!(&paths[11..21], ["send", "apply", "answer", "report", "refuse", "release", "cancel", "take", "redrive", "again"]);
/// assert_eq!(&paths[21..], ["pull", "attend", "cursor", "card", "read", "wait", "front"]);
/// # Ok::<(), munus_cli::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct Tree {
    commands: Vec<Command>,
    world: World,
    settings: Vec<SettingEntry>,
    skills: Vec<SkillEntry>,
}

impl Tree {
    /// Returns the tree of `commands`, in the order `describe` lists them. It describes no
    /// setting and carries no skill: [`Tree::describing`] and [`Tree::carrying`] add them.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let again = munus_cli::Tree::new(tree.commands().to_vec())
    ///     .describing(tree.settings().to_vec());
    /// assert_eq!(again.commands().len(), 28);
    /// assert_eq!(again.settings(), tree.settings());
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn new(commands: Vec<Command>) -> Self {
        Self::in_world(commands, World::none())
    }

    /// Returns the tree of `commands` whose leaves run in `world`. It describes no setting and
    /// carries no skill: [`Tree::describing`] and [`Tree::carrying`] add them.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_cli::World;
    ///
    /// let tree = munus_cli::Tree::in_world(munus_cli::tree()?.commands().to_vec(), World::none());
    /// assert!(tree.world().directory().is_none());
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub const fn in_world(commands: Vec<Command>, world: World) -> Self {
        Self {
            commands,
            world,
            settings: Vec::new(),
            skills: Vec::new(),
        }
    }

    /// Returns the tree that describes `settings`, each a setting its leaves read, beside its
    /// leaves: what `describe setting <key>` answers.
    ///
    /// # Examples
    ///
    /// ```
    /// use wire::{SettingEntry, Text};
    ///
    /// let port = SettingEntry::new(Text::new("listen.port")?, Text::new("an integer")?, Text::new("The port.")?, Text::new("MUNUS_LISTEN_PORT")?);
    /// let tree = munus_cli::Tree::new(Vec::new()).describing(vec![port]);
    /// assert_eq!(tree.settings()[0].name(), "listen.port");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn describing(self, settings: Vec<SettingEntry>) -> Self {
        Self { settings, ..self }
    }

    /// Returns each setting the tree describes, in its table's order: none for a tree that
    /// describes none.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_cli::tree()?.settings().iter().any(|setting| setting.name() == "listen.port"));
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn settings(&self) -> &[SettingEntry] {
        &self.settings
    }

    /// Returns the tree that carries `skills`, each a skill for agents that operate its leaves:
    /// what `describe skill <name>` answers, and what `describe` lists beside the leaves.
    ///
    /// # Examples
    ///
    /// ```
    /// use wire::{SkillEntry, Text};
    ///
    /// let skill = SkillEntry::new(Text::new("a-skill")?, Text::new("Does a thing.")?, Text::new("text")?);
    /// let tree = munus_cli::Tree::new(Vec::new()).carrying(vec![skill]);
    /// assert_eq!(tree.skills()[0].name(), "a-skill");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn carrying(self, skills: Vec<SkillEntry>) -> Self {
        Self { skills, ..self }
    }

    /// Returns each skill the tree carries, in its folders' order: none for a tree that carries
    /// none.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_cli::tree()?.skills().iter().any(|skill| skill.name() == "operating-munus"));
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn skills(&self) -> &[SkillEntry] {
        &self.skills
    }

    /// Returns the world the tree's leaves run in.
    #[must_use]
    pub const fn world(&self) -> &World {
        &self.world
    }

    /// Returns every leaf, in order.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(!munus_cli::tree()?.commands().is_empty());
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Returns how many words the tree's longest path holds: as far as a search for a path reads a line.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_cli::tree()?.longest(), 2);
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn longest(&self) -> usize {
        self.commands
            .iter()
            .map(|command| command.leaf.path.as_str().split(' ').count())
            .max()
            .unwrap_or(1)
    }

    /// Returns the leaf at `path`, if the tree has one.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// assert!(tree.command("describe").is_some());
    /// assert!(tree.command("clam").is_none());
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn command(&self, path: &str) -> Option<&Command> {
        self.commands
            .iter()
            .find(|command| command.leaf.path.as_str() == path)
    }
}

/// Reads a leaf's words where it takes no word but its options: any word is a form the leaf does
/// not take, refused `invalid_usage`.
pub(crate) fn options_alone(
    leaf: &Leaf,
    words: &[&str],
) -> Result<Map<String, Value>, Box<Refusal>> {
    if words.is_empty() {
        Ok(Map::new())
    } else {
        Err(Box::new(Refusal::invalid_usage(&leaf.template)))
    }
}
