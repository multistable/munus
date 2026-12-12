// SPDX-License-Identifier: Apache-2.0
//! What a session's file holds, as a value and as the JSON the file writes.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::kept::Kept;

/// The format the file is written in, which a reader of another refuses.
const FORMAT: u64 = 1;

/// What a session's file holds: where its server is and what it serves, the data directory its
/// token is read from, who it is and the seat and hold it took, the worktree it was registered in
/// and the start's `MUNUS_SESSION`, its turn's nonce, count and open turn, and the acts whose
/// answer was lost, each with its literal retry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    /// The key the session is kept at.
    pub key: String,
    /// The server's URL, `http://127.0.0.1:<port>`.
    pub server: String,
    /// The space the server serves.
    pub space: String,
    /// The server's data directory, whose `token` a leaf reads at each call.
    pub data: PathBuf,
    /// The principal it calls as: its key.
    pub principal: String,
    /// The seat it took, `<role>/<key>`.
    pub seat: String,
    /// The hold its take of the seat began; none while that take's answer is lost.
    pub hold: Option<String>,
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
    /// Its acts whose answer was lost, each kept with its literal retry until an answer decides
    /// it.
    pub unsure: Vec<Kept>,
}

impl Session {
    /// Returns the file's JSON value.
    #[must_use]
    pub fn value(&self) -> Value {
        json!({
            "format": FORMAT,
            "key": self.key,
            "server": self.server,
            "space": self.space,
            "data": self.data.to_string_lossy(),
            "principal": self.principal,
            "seat": self.seat,
            "hold": self.hold,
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
            "unsure": self.unsure.iter().map(Kept::value).collect::<Vec<Value>>(),
        })
    }

    /// Returns the session the JSON value `value` holds, or none where it holds none of this
    /// format.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let path = |key: &str| value.get(key).and_then(Value::as_str).map(PathBuf::from);
        if value.get("format").and_then(Value::as_u64) != Some(FORMAT) {
            return None;
        }
        let turn = value.get("turn")?;
        Some(Self {
            key: text("key")?,
            server: text("server")?,
            space: text("space")?,
            data: path("data")?,
            principal: text("principal")?,
            seat: text("seat")?,
            hold: text("hold"),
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
