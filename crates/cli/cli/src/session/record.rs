// SPDX-License-Identifier: Apache-2.0
//! What a session's file holds, as a value and as the JSON the file writes.

use std::path::PathBuf;

use client::Retry;
use serde_json::{Value, json};
use wire::{Act, MadeAs, Natural, Text, Under};

use super::kept::Kept;

/// The format the file is written in, which a reader of another refuses.
const FORMAT: u64 = 1;

/// What a session's file holds: where its server is and what it serves, how it reaches it, which
/// says where its token comes from and who it states it is, the seat and hold it took, the worktree it was registered in
/// and the start's `MUNUS_SESSION`, its turn's nonce, count and open turn, whether its first pull of
/// new work is still to come, and the acts whose answer was lost, each with its literal retry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    /// The key the session is kept at.
    pub key: String,
    /// The server's URL: `http://127.0.0.1:<port>` for a development server, or the URL the
    /// profile named for a served one.
    pub server: String,
    /// The space the server serves.
    pub space: String,
    /// How it reaches the server.
    pub reach: Reach,
    /// The seat it took, `<role>/<key>`.
    pub seat: String,
    /// The hold its take of the seat began; none while that take's answer is lost.
    pub hold: Option<String>,
    /// The incarnation of that hold its take was answered with (§3.3); none where it said none, as
    /// a server written before it, or a retry answered once a newer start had come.
    pub incarnation: Option<u64>,
    /// The worktree it was registered in, where it was registered in one.
    pub worktree: Option<PathBuf>,
    /// The start's `MUNUS_SESSION`, where one was set.
    pub session: Option<String>,
    /// The nonce its turns are named by, 64 random bits as hexadecimal digits.
    pub nonce: String,
    /// How many turns it has named.
    pub count: u64,
    /// The turn that is open, by its name, `<nonce>-<count>`, which an act names unless it says
    /// `--turn none`; none where no turn is open.
    pub open: Option<String>,
    /// The tasks the open turn's pulls name, by their ids: each the session holds there and has
    /// not seen ended, written before a pull is sent.
    pub named: Vec<String>,
    /// The tasks of the open turn that a leaf printed to the agent, by their ids, in the order
    /// printed: what its attend may end through the cursor, and nothing else.
    pub shown: Vec<String>,
    /// Every task a pull of the open turn named, by its id, answered or not: what the duty before
    /// the turn's attend reads.
    pub pulled: Vec<String>,
    /// The tasks the session owes a pull in the open turn before it attends it, in the order first
    /// named: what a pull named until one answered it, and what it took again that a pull named.
    pub owed: Vec<String>,
    /// The tasks the session took, by their ids, which a pull of new work takes no more.
    pub taken: Vec<String>,
    /// Whether the session is still to be shown what its registration held when it started: from
    /// a start that took the registration anew, whose former runtimes are gone, until its first
    /// pull of new work is answered. A replica that joined shows nothing the others hold (§3.3).
    pub inherits: bool,
    /// Its acts whose answer was lost, each kept with its literal retry until an answer decides
    /// it.
    pub unsure: Vec<Kept>,
}

/// How a session reaches its server, which says where each call's token comes from and whether
/// the call states its principal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    /// A development server on this machine, started with `--data`: its data directory, whose
    /// `token` a leaf reads at each call, and the principal the session states, its key.
    Local {
        /// The server's data directory.
        data: PathBuf,
        /// The principal it calls as.
        principal: String,
    },
    /// A served munus, by its URL: each command gets the profile's credential, an issuer's, which
    /// names the principal, so the session states none.
    Served,
}

/// The word a served session's file writes as its `reach`.
const SERVED: &str = "served";

impl Session {
    /// Returns the principal the session states in each call: its key, for a development server;
    /// none for a served munus, whose credential names it.
    #[must_use]
    pub fn principal(&self) -> Option<&str> {
        match &self.reach {
            Reach::Local { principal, .. } => Some(principal),
            Reach::Served => None,
        }
    }

    /// Returns the hold that an act made as `made_as` says it is made under, by which munus refuses
    /// the session's acts once a newer start has replaced it (§3.3, rule 3): the session's, for an
    /// act made as its seat or as one under it, which a registration of a prefix covers too; none
    /// for an act made as any other, and while the answer of a start anew is lost, which may have
    /// replaced it. A start that presents an incarnation changes neither hold nor incarnation.
    #[must_use]
    pub fn under(&self, made_as: &MadeAs) -> Option<Under> {
        let MadeAs::Seat(seat) = made_as else {
            return None;
        };
        let rest = seat.as_str().strip_prefix(&self.seat)?;
        let anew = |kept: &Kept| (kept.start.as_ref()).and_then(Self::read);
        let starting =
            (self.unsure.iter()).any(|kept| anew(kept).is_some_and(|begun| begun.inherits));
        if starting || !(rest.is_empty() || rest.starts_with('/')) {
            return None;
        }
        let mut under = Under::new(Text::new(self.hold.as_ref()?).ok()?);
        under.incarnation = self.incarnation.map(Natural::from);
        Some(under)
    }

    /// Returns `kept` as this session sends it again, which a start anew at its key began: an act
    /// that says a hold it is made under says this start's, which goes on with what the one before
    /// it left unsure. Its id, its digest and what it says stay, since none holds the hold.
    #[must_use]
    pub fn goes_on(&self, mut kept: Kept) -> Kept {
        if let Ok(mut act) = serde_json::from_str::<Act>(kept.retry.body())
            && act.under.is_some()
            && let Some(under) = self.under(&act.made_as)
        {
            act.under = Some(under);
            let (server, principal) = (kept.retry.server(), kept.retry.principal());
            if let Ok(retry) = Retry::of(server, principal, kept.retry.space(), &act) {
                kept.retry = retry;
            }
        }
        kept
    }

    /// Returns the file's JSON value.
    #[must_use]
    pub fn value(&self) -> Value {
        let mut value = json!({
            "format": FORMAT,
            "key": self.key,
            "server": self.server,
            "space": self.space,
            "seat": self.seat,
            "hold": self.hold,
            "incarnation": self.incarnation,
            "worktree": self.worktree.as_ref().map(|path| path.to_string_lossy()),
            "session": self.session,
            "turn": {
                "nonce": self.nonce,
                "count": self.count,
                "open": self.open,
                "named": self.named,
                "shown": self.shown,
                "pulled": self.pulled,
                "owed": self.owed,
            },
            "taken": self.taken,
            "inherits": self.inherits,
            "unsure": self.unsure.iter().map(Kept::value).collect::<Vec<Value>>(),
        });
        if let Some(object) = value.as_object_mut() {
            match &self.reach {
                Reach::Local { data, principal } => {
                    object.insert("data".to_owned(), json!(data.to_string_lossy()));
                    object.insert("principal".to_owned(), json!(principal));
                }
                Reach::Served => {
                    object.insert("reach".to_owned(), json!(SERVED));
                }
            }
        }
        value
    }

    /// Returns the session the JSON value `value` holds, or none where it holds none of this
    /// format: a file with no `reach` reaches a development server, as every file did before a
    /// session reached a served munus; and one that does not say whether its session `inherits`
    /// what its registration held says no, as every session's pulls did before.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let path = |key: &str| value.get(key).and_then(Value::as_str).map(PathBuf::from);
        if value.get("format").and_then(Value::as_u64) != Some(FORMAT) {
            return None;
        }
        let turn = value.get("turn")?;
        let reach = match value.get("reach").map(Value::as_str) {
            None => Reach::Local {
                data: path("data")?,
                principal: text("principal")?,
            },
            Some(Some(SERVED)) => Reach::Served,
            Some(_) => return None,
        };
        Some(Self {
            key: text("key")?,
            server: text("server")?,
            space: text("space")?,
            reach,
            seat: text("seat")?,
            hold: text("hold"),
            incarnation: value.get("incarnation").and_then(Value::as_u64),
            worktree: path("worktree"),
            session: text("session"),
            nonce: turn.get("nonce").and_then(Value::as_str)?.to_owned(),
            count: turn.get("count").and_then(Value::as_u64)?,
            open: turn.get("open").and_then(Value::as_str).map(str::to_owned),
            named: texts(turn.get("named")),
            shown: texts(turn.get("shown")),
            pulled: texts(turn.get("pulled")),
            owed: texts(turn.get("owed")),
            taken: texts(value.get("taken")),
            inherits: value.get("inherits").and_then(Value::as_bool) == Some(true),
            unsure: (value.get("unsure")?.as_array()?.iter())
                .map(Kept::read)
                .collect::<Option<_>>()?,
        })
    }
}

/// Returns the texts of the list `list`, none where it is missing or holds no text.
fn texts(list: Option<&Value>) -> Vec<String> {
    (list.and_then(Value::as_array).into_iter().flatten())
        .filter_map(|text| text.as_str().map(str::to_owned))
        .collect()
}
