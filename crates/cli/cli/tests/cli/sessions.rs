// SPDX-License-Identifier: Apache-2.0
//! A session's world in a test: a directory of its own holding a data directory with a token and a
//! state directory, `MUNUS_KEY` set, and a plane that answers a take of a seat with a receipt and no
//! server, never the machine's own. And what a session holds: a start and a second start at its key
//! (`register`); its file's modes, its draft and its lock under two writers at once (`file`); a
//! session an earlier release kept for a server whose host is not plain (`stranded`); and the
//! guards of its leaves (`guards`).

mod acts;
mod attends;
mod cards;
mod doctor;
mod file;
mod guards;
mod plane;
mod pulls;
mod redrives;
mod regions;
mod register;
mod rules;
mod said;
mod seen;
mod stranded;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use client::Retry;
use munus_cli::session::{Change, Kept, Reach, STATE_DIR, Session, Sessions, Stopped, says};
use munus_cli::{SystemRandom, Tree, World, tree_in};
use serde_json::Value;
use wire::{Act, ActName, MadeAs, Text};

use plane::Shared;
pub use plane::{Answering, CARD, DOOR, HOLD, RELEASE};

/// The token kept in a test world's data directory, which no line may ever carry.
pub const TOKEN: &str = "dev_c0ffeec0ffeec0ffeec0ffeec0ffee00";

/// The key a test world's `MUNUS_KEY` names.
pub const KEY: &str = "ana";

/// Why the help of `register` is offered where the session's own seat is `nothing` to it.
pub const START: &str = "The session does not hold its seat, as after a restore of the space: show how a session starts, then start this one again at its key and role";

/// The keys whose sessions a test world's state directory keeps.
const KEPT_AT: [&str; 2] = [KEY, "bo"];

/// The acts the session `ana` keeps at the start of each run of the census, each a send whose
/// answer was lost, by its id and the seat it is to: one that lands when it is sent again, as
/// `munus again`'s example has it; one whose answer is lost again; and one at no server.
pub const KEPT: [(&str, &str); 3] = [
    ("0123456789abcdef0123456789abcdef", "agent/bo"),
    ("11111111111111111111111111111111", "agent/lost"),
    ("22222222222222222222222222222222", "agent/gone"),
];

/// Returns what `ana`'s session keeps of the send under `id` to `to`, as `munus send <to> --text
/// status` would have kept it.
pub fn kept(id: &str, to: &str) -> Result<Kept, Failed> {
    let mut act = Act::new(
        Text::new(id)?,
        ActName::Send,
        MadeAs::Seat(Text::new("agent/ana")?),
    );
    act.declared = vec![Value::from(to)];
    act.content = Some(wire::Content::new(Value::from("status")));
    let retry = Retry::of(
        &"http://127.0.0.1:7117".parse()?,
        Some(&Text::new(KEY)?),
        &Text::new("dev")?,
        &act,
    )?;
    let args: serde_json::Map<String, Value> =
        serde_json::from_value(serde_json::json!({ "to": to, "text": "status" }))?;
    Ok(Kept {
        id: id.to_owned(),
        says: says("send", &args),
        retry,
        start: None,
        again: false,
    })
}

/// What a test or a helper of it gives back when a step fails.
pub type Failed = Box<dyn std::error::Error>;

/// A test world's directory and its plane, which holds the directory.
pub struct Place {
    /// The plane its leaves call.
    pub plane: Arc<Answering>,
}

impl Place {
    /// Returns a new place named `name` and a random suffix, apart from every other test's: its
    /// data directory holds [`TOKEN`] with the mode `0600`, its state directory the sessions of
    /// `ana` and `bo`, and beside them are three cards, one its plane keeps, one whose answer it
    /// loses and one it is unreached for, `seats.txt`, the addresses `agent/bo` and `agent/cy`,
    /// `none.txt`, which holds a blank line and no address, `kept.copy`, a copy that
    /// `restore`'s examples put back, and `agent.token`, an agent's credential, which `front`'s
    /// lines name.
    pub fn new(name: &str) -> Result<Self, Failed> {
        let place = Self::sessionless(name)?;
        let sessions = Sessions::at(&place.state())?;
        for key in KEPT_AT {
            sessions.write(&place.session(key), &SystemRandom)?;
        }
        Ok(place)
    }

    /// Returns a new place that holds what [`Place::new`]'s does, file for file, its sessions'
    /// files and their locks written with no flush to the disk, which takes most of the time a
    /// place takes to make: for the census, which runs in one, and makes one more for each line it
    /// runs under another key.
    pub fn unflushed(name: &str) -> Result<Self, Failed> {
        let place = Self::sessionless(name)?;
        let sessions = Sessions::at(&place.state())?;
        for key in KEPT_AT {
            let file = sessions.file(key);
            let text = format!("{}\n", place.session(key).value());
            for (path, text) in [(file.with_extension("lock"), ""), (file, text.as_str())] {
                std::fs::write(&path, text)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt as _;
                    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
                }
            }
        }
        Ok(place)
    }

    /// Returns a new place as [`Place::new`] says, but that its state directory is not made.
    fn sessionless(name: &str) -> Result<Self, Failed> {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "munus-sessions-{name}-{}",
            munus_cli::act_id(&SystemRandom)?.as_str()
        ));
        std::fs::create_dir_all(root.join("data"))?;
        std::fs::write(root.join("data/token"), TOKEN)?;
        for (file, name) in [
            ("card", "Sums"),
            ("card-lost", "lost"),
            ("card-gone", "gone"),
        ] {
            let card = serde_json::json!({ "name": name, "summary": "Answers sums." });
            std::fs::write(root.join(format!("{file}.json")), card.to_string())?;
        }
        std::fs::write(root.join("seats.txt"), "agent/bo\nagent/cy\n")?;
        std::fs::write(root.join("none.txt"), "\n")?;
        std::fs::write(root.join("kept.copy"), "a copy kept before\n")?;
        std::fs::write(root.join("agent.token"), "an-agent-s-credential\n")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(root.join("data"), std::fs::Permissions::from_mode(0o700))?;
            std::fs::set_permissions(
                root.join("data/token"),
                std::fs::Permissions::from_mode(0o600),
            )?;
        }
        Ok(Self {
            plane: Arc::new(Answering::at(root)),
        })
    }

    /// Returns the directory: the working directory, holding `data` and `state`.
    pub fn root(&self) -> &Path {
        self.plane.root()
    }

    /// Returns the state directory.
    pub fn state(&self) -> PathBuf {
        self.root().join("state")
    }

    /// Returns the session a start at `key` in this place would keep.
    pub fn session(&self, key: &str) -> Session {
        Session {
            key: key.to_owned(),
            server: "http://127.0.0.1:7117".to_owned(),
            space: "dev".to_owned(),
            reach: Reach::Local {
                data: self.root().join("data"),
                principal: key.to_owned(),
            },
            seat: format!("agent/{key}"),
            hold: Some("hold-0".to_owned()),
            incarnation: Some(1),
            worktree: Some(self.root().to_path_buf()),
            session: None,
            nonce: "0123456789abcdef".to_owned(),
            count: 0,
            open: None,
            named: Vec::new(),
            shown: Vec::new(),
            pulled: Vec::new(),
            owed: Vec::new(),
            taken: Vec::new(),
            inherits: false,
            unsure: Vec::new(),
            stranded: Vec::new(),
        }
    }

    /// Returns the world of this place, of [`RELEASE`], `MUNUS_STATE_DIR` and `MUNUS_KEY` set, and `MUNUS_TOKEN`
    /// to a text the run makes, so that a line reaching a served munus has a credential, which
    /// calls `reading` with the name of each variable it reads.
    pub fn world_with(&self, reading: impl Fn(&str) + Send + Sync + 'static) -> World {
        let (state, root) = (self.state(), self.root().to_path_buf());
        let credential = format!("census-{}", std::process::id());
        World::new(
            move |name| {
                reading(name);
                match name {
                    STATE_DIR => Some(state.clone().into_os_string()),
                    "MUNUS_KEY" => Some(KEY.into()),
                    "MUNUS_TOKEN" => Some(credential.clone().into()),
                    _ => None,
                }
            },
            Some(root),
            SystemRandom,
            Shared(Arc::clone(&self.plane)),
        )
        .releasing(RELEASE)
    }

    /// Returns the world of this place, of [`RELEASE`], with `variables` set beside `MUNUS_STATE_DIR` and
    /// `MUNUS_KEY`, which a variable of `variables` given `None` leaves unset.
    pub fn world(&self, variables: &[(&str, Option<&str>)]) -> World {
        self.world_from(self.root(), variables)
    }

    /// Returns the world of this place as [`Place::world`] does, its working directory `directory`.
    pub fn world_from(&self, directory: &Path, variables: &[(&str, Option<&str>)]) -> World {
        let mut set: Vec<(String, Option<OsString>)> = vec![
            (STATE_DIR.to_owned(), Some(self.state().into_os_string())),
            ("MUNUS_KEY".to_owned(), Some(KEY.into())),
        ];
        for (name, value) in variables {
            set.retain(|(held, _)| held != name);
            set.push(((*name).to_owned(), value.map(OsString::from)));
        }
        World::new(
            move |name| {
                set.iter()
                    .find(|(held, _)| held == name)
                    .and_then(|(_, value)| value.clone())
            },
            Some(directory.to_path_buf()),
            SystemRandom,
            Shared(Arc::clone(&self.plane)),
        )
        .releasing(RELEASE)
    }

    /// Returns the program's tree in this place's world, with `variables` set.
    pub fn tree(&self, variables: &[(&str, Option<&str>)]) -> Result<Tree, Failed> {
        Ok(tree_in(self.world(variables))?)
    }

    /// Returns the program's tree in this place's world, with `variables` set, run from
    /// `directory`.
    pub fn tree_from(
        &self,
        directory: &Path,
        variables: &[(&str, Option<&str>)],
    ) -> Result<Tree, Failed> {
        Ok(tree_in(self.world_from(directory, variables))?)
    }

    /// Returns the session kept at `key`, as its file holds it.
    pub fn kept(&self, key: &str) -> Result<Option<Session>, Failed> {
        Ok(Sessions::of(&self.state()).read(key)?)
    }
}

/// Returns the program's tree in a place of its own, with no server: what the census runs, its
/// composition the test's own, which copies a store as [`crate::serve::backup::COPIES`] does. The tree
/// keeps the place's directory until it is dropped.
pub fn census_tree() -> Result<Tree, Failed> {
    census_tree_of(munus_cli::tree()?.commands().to_vec())
}

/// Returns a tree of `commands`, describing the program's settings, in a place of its own, with no
/// server and the test's composition,
/// whose `ana` keeps [`KEPT`]
/// and an open turn that owes nothing at the start of each run: a run that sends one of them
/// again, or attends, finds them, as each line that the census runs is a run of its own.
pub fn census_tree_of(commands: Vec<munus_cli::Command>) -> Result<Tree, Failed> {
    let place = Place::unflushed("census")?;
    let state = place.state();
    let world = place
        .world_with(move |name| {
            if name == STATE_DIR {
                reseed(&state);
            }
        })
        .serving(&crate::serve::backup::COPIES);
    let settings = munus_cli::serve::settings::schema::described()?;
    Ok(Tree::in_world(commands, world).describing(settings))
}

/// Keeps [`KEPT`] in the session `ana` of the state directory `state`, each where it is gone.
fn reseed(state: &Path) {
    let Ok(sessions) = Sessions::at(state) else {
        return;
    };
    let _ = sessions.change(KEY, &SystemRandom, |found| {
        let Some(mut session) = found else {
            return Ok((Change::Keep, ()));
        };
        let gone: Vec<(&str, &str)> = (KEPT.iter().copied())
            .filter(|(id, _)| !session.unsure.iter().any(|kept| kept.id == *id))
            .collect();
        if gone.is_empty() && session.open.is_some() && session.named.is_empty() {
            return Ok((Change::Keep, ()));
        }
        session.named.clear();
        session.shown.clear();
        session.owed.clear();
        session.pulled.clear();
        if session.open.is_none() {
            session.open = Some(format!("{}-{}", session.nonce, session.count + 1));
            session.count += 1;
        }
        for (id, to) in gone {
            let kept = kept(id, to).map_err(|_| Stopped::Fault(munus_cli::Error::Session))?;
            session.unsure.push(kept);
        }
        Ok((Change::Write(Box::new(session)), ()))
    });
}

/// Returns the output of `words` run by the program in `tree`, as JSON.
pub fn answered(tree: &Tree, words: &[&str]) -> Result<Value, Failed> {
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    let answered = munus_cli::answer(
        tree,
        &words,
        &munus_cli::Settings::default(),
        &munus_cli::SystemClock,
    )?;
    Ok(serde_json::from_str(&answered.output().line()?)?)
}

/// Returns the mode of what is at `path`, its permission bits alone.
#[cfg(unix)]
pub fn mode(path: &Path) -> Result<u32, Failed> {
    use std::os::unix::fs::PermissionsExt as _;
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o777)
}
