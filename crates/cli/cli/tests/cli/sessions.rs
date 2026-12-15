// SPDX-License-Identifier: Apache-2.0
//! A session's world in a test: a directory of its own holding a data directory with a token and a
//! state directory, `MUNUS_KEY` set, and a plane that answers a take of a seat with a receipt and no
//! server, never the machine's own. And what a session holds: a start and a second start at its key
//! (`register`); its file's modes, its draft and its lock under two writers at once (`file`); and
//! the guards of its leaves (`guards`).

mod acts;
mod attends;
mod cards;
mod file;
mod guards;
mod pulls;
mod regions;
mod register;
mod rules;
mod said;
mod seen;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use client::Retry;
use munus_cli::session::{Change, Kept, Reach, STATE_DIR, Session, Sessions, Stopped, says};
use munus_cli::{Call, Plane, SystemRandom, Tree, Unanswered, World, tree_in};
use serde_json::Value;
use wire::{
    Act, ActName, CardKept, CursorKept, FactKind, HeadSeen, MadeAs, MessageSeen, Natural, Position,
    PullKept, Read, Receipt, SeatSeen, Seen, Shown, Signal, Signalled, TaskSeen, Text, Thing,
    Waited,
};

/// The token kept in a test world's data directory, which no line may ever carry.
pub const TOKEN: &str = "dev_c0ffeec0ffeec0ffeec0ffeec0ffee00";

/// What a test world's plane answers a read of a hold: a live registration of `review/cases` and
/// every seat under it, at its first incarnation.
pub const HOLD: &str =
    r#"{"hold":{"seat":"review/cases","prefix":true,"live":true,"incarnation":"1"}}"#;

/// What a test world's plane answers a read of a message: an answer that says `4`.
const SAID: &str = r#"{"message":{"author":"agent/bo","kind":"answer","text":"4"}}"#;

/// What a test world's plane answers a read of an address's card.
pub const CARD: &str = r#"{"card":{"name":"Sums","summary":"Answers sums."}}"#;

/// The key a test world's `MUNUS_KEY` names.
pub const KEY: &str = "ana";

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
    })
}

/// What a test or a helper of it gives back when a step fails.
pub type Failed = Box<dyn std::error::Error>;

/// A place's directory, removed once nothing holds it: neither its place nor a world made of it.
#[derive(Debug)]
struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A plane with no server, at `http://127.0.0.1:7117` alone, unreached at any other address. It
/// loses the answer of every act on `agent/lost` or `task-lost`, and of an act naming `once` the
/// first time it hears its id; refuses a pull of `task-late` into a session's first turn as ended; is unreached for every act on `agent/gone` or `task-gone`; and
/// answers every other with a receipt of the next hold, `hold-1` first. An act sent again is
/// answered as it would be first. It holds its place's
/// directory, so that a tree made in the place keeps it.
#[derive(Debug)]
pub struct Answering {
    /// How many acts it answered.
    answered: AtomicUsize,
    /// Each act it was given as never sent, as the wire writes it.
    given: Mutex<Vec<String>>,
    /// Each act it was given again, as its retry's bytes.
    again: Mutex<Vec<String>>,
    /// The ids of the acts whose answer it lost, and the signals it lost once.
    lost: Mutex<Vec<String>>,
    /// Each call it was given, in order: `act <word>`, `again <word>`, `pull`, `cursor`, or a card
    /// as the wire writes it.
    order: Mutex<Vec<String>>,
    /// The place's directory.
    root: Root,
}

impl Answering {
    /// Returns each act it was given as never sent, as the wire writes it.
    pub fn given(&self) -> Vec<String> {
        self.given
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Returns each act it was given again, as its retry's bytes.
    pub fn again(&self) -> Vec<String> {
        self.again
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Returns each call it was given, in order: `act <word>`, `again <word>`, `pull`, `cursor`,
    /// or a card as the wire writes it.
    pub fn order(&self) -> Vec<String> {
        self.order
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Keeps that it was given the call `call`.
    fn heard(&self, call: String) {
        (self.order.lock().unwrap_or_else(PoisonError::into_inner)).push(call);
    }

    /// Answers a call that is no act, at `server`, which names `on`: unreached where it names
    /// `gone` or the address is another, its answer lost where it names `lost` or `dropped`, or
    /// names `once` or `flaky` and was not heard before, else `answer`. An act naming `flaky` or
    /// `dropped` lands, so a session can take what its pulls then lose.
    fn called<T>(
        &self,
        server: &str,
        on: &str,
        answer: impl FnOnce() -> T,
    ) -> Result<T, Unanswered> {
        if server != "http://127.0.0.1:7117" || on.contains("gone") {
            return Err(Unanswered::Unreached);
        }
        let mut lost = self.lost.lock().unwrap_or_else(PoisonError::into_inner);
        let first = !lost.contains(&on.to_owned());
        let once = on.contains("once") || on.contains("flaky");
        if on.contains("lost") || on.contains("dropped") || (once && first) {
            lost.push(on.to_owned());
            return Err(Unanswered::Unsure);
        }
        Ok(answer())
    }

    /// Answers `act`, at `server`, as the plane says it does.
    fn answered(&self, server: &str, act: &Act) -> Result<Receipt, Unanswered> {
        let on = serde_json::to_string(&act.declared).unwrap_or_default();
        if server != "http://127.0.0.1:7117" || on.contains("gone") {
            return Err(Unanswered::Unreached);
        }
        let first = !self
            .lost
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&act.id.as_str().to_owned());
        if on.contains("lost") || (on.contains("once") && first) {
            self.lost
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(act.id.as_str().to_owned());
            return Err(Unanswered::Unsure);
        }
        let number = self.answered.fetch_add(1, Ordering::SeqCst) + 1;
        let mut receipt = Receipt::new(act).map_err(|said| Unanswered::Fault(said.to_string()))?;
        let hold = Text::new(&format!("hold-{number}"))
            .map_err(|said| Unanswered::Fault(said.to_string()))?;
        receipt.opened.push(wire::Fact::new(FactKind::Hold, hold));
        Ok(receipt)
    }
}

/// Returns the word of `act`, as the wire writes it.
fn word(act: &Act) -> String {
    (serde_json::to_value(&act.act).ok())
        .and_then(|word| word.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A place's plane, as its world holds it.
struct Shared(Arc<Answering>);

impl Plane for Shared {
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        self.0.heard(format!("act {}", word(act)));
        self.0
            .given
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(serde_json::to_string(act).unwrap_or_default());
        self.0.answered(&call.server.to_string(), act)
    }

    fn again(&self, call: &Call<'_>, retry: &Retry) -> Result<Receipt, Unanswered> {
        self.0
            .again
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(retry.body().to_owned());
        let act: Act = serde_json::from_str(retry.body())
            .map_err(|said| Unanswered::Fault(said.to_string()))?;
        self.0.heard(format!("again {}", word(&act)));
        self.0.answered(&call.server.to_string(), &act)
    }

    fn signal(&self, call: &Call<'_>, signal: &Signal) -> Result<Signalled, Unanswered> {
        let line = serde_json::to_string(signal).unwrap_or_default();
        if let Signal::Pull(pull) = signal {
            let late = pull.tasks.iter().any(|task| task.as_str() == "task-late");
            if late && pull.turn.as_str().ends_with("-1") {
                self.0.heard("pull".to_owned());
                return Err(Unanswered::Refused {
                    refusal: Box::new(wire::Refusal::turn_ended()),
                    kept: false,
                });
            }
        }
        self.0.heard(match signal {
            Signal::Pull(_) => "pull".to_owned(),
            Signal::Card(_) => line.clone(),
            Signal::Cursor(_) | Signal::Unknown(..) | _ => "cursor".to_owned(),
        });
        self.0
            .called(&call.server.to_string(), &line, || match signal {
                Signal::Pull(pull) => Signalled::Pull(PullKept::new(
                    pull.turn.clone(),
                    (pull.tasks.iter())
                        .map(|task| {
                            Shown::new(task.clone(), MessageSeen::new(pull.made_as.seat.clone()))
                        })
                        .collect(),
                )),
                Signal::Card(card) => Signalled::Card(CardKept::new(card.registration.clone())),
                Signal::Cursor(_) | Signal::Unknown(..) | _ => {
                    Signalled::Cursor(CursorKept::new(Some(Natural::from(1))))
                }
            })
    }

    fn read(&self, call: &Call<'_>, read: &Read) -> Result<Seen, Unanswered> {
        let line = serde_json::to_string(read).unwrap_or_default();
        self.0
            .called(&call.server.to_string(), &line, || match &read.of {
                Thing::Seat(_) => Seen::Seat(SeatSeen::new(Natural::from(0), Natural::from(0))),
                Thing::Head(_) => Seen::Head(HeadSeen::new(Vec::new())),
                Thing::Hold(_) => serde_json::from_str(HOLD)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Card(_) => serde_json::from_str(CARD)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Message(_) => serde_json::from_str(SAID)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Task(_) | Thing::Set(_) | Thing::Unknown(..) | _ => {
                    Seen::Task(TaskSeen::new(Position::Waiting))
                }
            })
    }

    fn wait(&self, call: &Call<'_>, read: &Read, _: u16) -> Result<Waited, Unanswered> {
        let line = serde_json::to_string(read).unwrap_or_default();
        self.0.called(&call.server.to_string(), &line, || {
            Waited::NotEnded(Vec::new())
        })
    }
}

/// A test world's directory and its plane, which holds the directory.
pub struct Place {
    /// The plane its leaves call.
    pub plane: Arc<Answering>,
}

impl Place {
    /// Returns a new place named `name` and a random suffix, apart from every other test's: its
    /// data directory holds [`TOKEN`] with the mode `0600`, its state directory the sessions of
    /// `ana` and `bo`, and beside them are three cards: one its plane keeps, one whose answer it
    /// loses and one it is unreached for.
    pub fn new(name: &str) -> Result<Self, Failed> {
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
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(root.join("data"), std::fs::Permissions::from_mode(0o700))?;
            std::fs::set_permissions(
                root.join("data/token"),
                std::fs::Permissions::from_mode(0o600),
            )?;
        }
        let place = Self {
            plane: Arc::new(Answering {
                answered: AtomicUsize::new(0),
                given: Mutex::new(Vec::new()),
                again: Mutex::new(Vec::new()),
                lost: Mutex::new(Vec::new()),
                order: Mutex::new(Vec::new()),
                root: Root(root),
            }),
        };
        let sessions = Sessions::at(&place.state())?;
        for key in [KEY, "bo"] {
            sessions.write(&place.session(key), &SystemRandom)?;
        }
        Ok(place)
    }

    /// Returns the directory: the working directory, holding `data` and `state`.
    pub fn root(&self) -> &Path {
        &self.plane.root.0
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
            unsure: Vec::new(),
        }
    }

    /// Returns the world of this place, `MUNUS_STATE_DIR` and `MUNUS_KEY` set, and `MUNUS_TOKEN`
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
    }

    /// Returns the world of this place, with `variables` set beside `MUNUS_STATE_DIR` and
    /// `MUNUS_KEY`, which a variable of `variables` given `None` leaves unset.
    pub fn world(&self, variables: &[(&str, Option<&str>)]) -> World {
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
            Some(self.root().to_path_buf()),
            SystemRandom,
            Shared(Arc::clone(&self.plane)),
        )
    }

    /// Returns the program's tree in this place's world, with `variables` set.
    pub fn tree(&self, variables: &[(&str, Option<&str>)]) -> Result<Tree, Failed> {
        Ok(tree_in(self.world(variables))?)
    }

    /// Returns the session kept at `key`, as its file holds it.
    pub fn kept(&self, key: &str) -> Result<Option<Session>, Failed> {
        Ok(Sessions::of(&self.state()).read(key)?)
    }
}

/// Returns the program's tree in a place of its own, with no server: what the census runs. The
/// tree keeps the place's directory until it is dropped.
pub fn census_tree() -> Result<Tree, Failed> {
    census_tree_of(munus_cli::tree()?.commands().to_vec())
}

/// Returns a tree of `commands` in a place of its own, with no server, whose `ana` keeps [`KEPT`]
/// and an open turn that owes nothing at the start of each run: a run that sends one of them
/// again, or attends, finds them, as each line that the census runs is a run of its own.
pub fn census_tree_of(commands: Vec<munus_cli::Command>) -> Result<Tree, Failed> {
    let place = Place::new("census")?;
    let state = place.state();
    let world = place.world_with(move |name| {
        if name == STATE_DIR {
            reseed(&state);
        }
    });
    Ok(Tree::in_world(commands, world))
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
