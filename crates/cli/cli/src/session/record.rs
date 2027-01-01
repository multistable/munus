// SPDX-License-Identifier: Apache-2.0
//! What a session's file holds, as a value and as the JSON the file writes.

use std::path::PathBuf;

use client::{Retry, Server};
use serde_json::{Value, json};
use wire::{Act, MadeAs, Natural, Refusal, Text, Under};

use super::Stopped;
use super::kept::{Kept, Stranded};

/// The format the file is written in, which a reader of another refuses.
const FORMAT: u64 = 1;

/// What the results of `session`, `register` and `front` say alike of the keys they share, in
/// the words of the fields of [`Session`] that hold them, so that the three say each in one
/// sentence.
const SHARED: [(&str, &str); 5] = [
    ("key", "The key the session is kept at."),
    ("seat", "The seat it took, `<role>/<key>`."),
    (
        "server",
        "The server's URL: `http://127.0.0.1:<port>` for a development server, or the URL the profile named for a served one.",
    ),
    ("space", "The space the server serves."),
    (
        "hold",
        "The id of its hold of the seat: the record that its principal has the seat, which each act made as that seat is made under, until the hold is released or lapses (§3.2, §3.3).",
    ),
];

/// Returns the schema of a text at the key `key` that the results of `session`, `register` and
/// `front` share, with what they say of it; with none where they share no such key, which their
/// tests find.
pub(super) fn shared(key: &str) -> Value {
    let text = json!({ "type": "string" });
    match SHARED.iter().find(|(shared, _)| *shared == key) {
        Some((_, said)) => crate::describe::told::described(text, said),
        None => text,
    }
}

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
    /// The id of its hold of the seat: the record that its principal has the seat, which each act
    /// made as that seat is made under, until the hold is released or lapses (§3.2, §3.3); none while
    /// the answer of its take is lost.
    pub hold: Option<String>,
    /// The number of the start it acts under, one more at each new start at the seat, as its take
    /// was answered: the incarnation of that hold (§3.3). A server written before it says none, nor
    /// does a retry answered once a newer start, or the hold's end, had come: it is then the one the
    /// file kept of that hold before, and none where it kept none.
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
    /// printed, but for one the session answered, refused or gave back since: what its attend may
    /// end through the cursor, and nothing else.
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
    /// The acts whose answer was lost that an earlier release kept for a server whose host is not
    /// plain: read from the file, never written to it.
    pub stranded: Vec<Stranded>,
}

/// Whose seat an act of a session was made as.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AsSeat {
    /// The session's own seat.
    Own,
    /// Another seat, or the space's owner.
    Another,
}

/// How a session reaches its server, which says where each call's token comes from and whether
/// the call states its principal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    /// A development server on this machine: the directory that keeps its token, whose `token` a
    /// leaf reads at each call, and the principal the session states, its key.
    Local {
        /// The server's data directory, or, where it has none, the one of the user's state directory
        /// that keeps its token for its address.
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

    /// Returns whose seat the act that `kept` keeps was made as: the session's own, or another, as
    /// one it left unsure at a seat it has left since was.
    #[must_use]
    pub fn made(&self, kept: &Kept) -> AsSeat {
        match serde_json::from_str::<Act>(kept.retry.body()).map(|act| act.made_as) {
            Ok(MadeAs::Seat(seat)) if seat.as_str() == self.seat => AsSeat::Own,
            Ok(_) | Err(_) => AsSeat::Another,
        }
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
        let (mut unsure, mut stranded) = (Vec::new(), Vec::new());
        for kept in value.get("unsure")?.as_array()? {
            match Kept::read(kept) {
                Some(kept) => unsure.push(kept),
                None => stranded.push(Stranded::read(kept)?),
            }
        }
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
            unsure,
            stranded,
        })
    }

    /// Returns the server whose host is not plain that this session names, or that an act it keeps
    /// was sent to, as written; none where each is plain, so that the session can be called.
    #[must_use]
    pub fn unplain(&self) -> Option<&str> {
        if self.server.parse::<Server>().is_err() {
            return Some(&self.server);
        }
        self.stranded
            .first()
            .map(|stranded| stranded.server.as_str())
    }

    /// Returns nothing where the session can be called: its server, and each server an act it keeps
    /// was sent to, has a plain host.
    ///
    /// # Errors
    ///
    /// [`Stopped::Refused`] with `server_not_plain`, `key`, the key the command resolved, never the
    /// file's own field, and the server where it reads as a scheme, a host of at most 253 of the
    /// characters a plain host may have, and a port, and nothing else: no other text of the file.
    pub fn plain(&self, key: &str) -> Result<(), Stopped> {
        let Some(server) = self.unplain() else {
            return Ok(());
        };
        let server = Some(server).filter(|server| bare(server));
        let server = server.and_then(|server| Text::new(server).ok());
        let refusal = Refusal::server_not_plain(&Text::new(key)?, server.as_ref());
        Err(Stopped::Refused(Box::new(refusal)))
    }
}

/// The most characters a host may have, as a name in the DNS may.
const HOST: usize = 253;

/// Whether `server` reads as a URL's scheme, `http` or `https`, a host and a port of one to five
/// digits and nothing else, so that a refusal may show it, as it shows no other text of a
/// session's file: a host of at most 253 characters, each one a plain host may have, an ASCII
/// letter or digit or one of `-._~!$&'()*+,;=`, or inside brackets a hexadecimal digit, `:` or `.`.
/// So no user, path, query, fragment or `%` escape, no white space, control or format character,
/// and nothing outside ASCII.
fn bare(server: &str) -> bool {
    let Some((host, port)) = (server.strip_prefix("http://"))
        .or_else(|| server.strip_prefix("https://"))
        .and_then(|rest| rest.rsplit_once(':'))
    else {
        return false;
    };
    let inner = (host.strip_prefix('[')).and_then(|host| host.strip_suffix(']'));
    let made =
        |host: &str, of: fn(char) -> bool| (1..=HOST).contains(&host.len()) && host.chars().all(of);
    (1..=5).contains(&port.len())
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && inner.map_or_else(
            || {
                made(host, |letter| {
                    letter.is_ascii_alphanumeric() || "-._~!$&'()*+,;=".contains(letter)
                })
            },
            |inner| {
                made(inner, |letter| {
                    letter.is_ascii_hexdigit() || ":.".contains(letter)
                })
            },
        )
}

/// Returns the texts of the list `list`, none where it is missing or holds no text.
fn texts(list: Option<&Value>) -> Vec<String> {
    (list.and_then(Value::as_array).into_iter().flatten())
        .filter_map(|text| text.as_str().map(str::to_owned))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::{Reach, Session, Stopped};

    /// The session at `key`, its file's own `key` field `field`, kept for `server`.
    fn session(field: &str, server: &str) -> Session {
        Session {
            key: field.to_owned(),
            server: server.to_owned(),
            space: "dev".to_owned(),
            reach: Reach::Local {
                data: "data".into(),
                principal: "ana".to_owned(),
            },
            seat: "agent/ana".to_owned(),
            hold: None,
            incarnation: None,
            worktree: None,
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

    /// Returns the details of the refusal of `session` called at `key`.
    fn details(session: &Session, key: &str) -> Result<Value, String> {
        match session.plain(key) {
            Err(Stopped::Refused(refusal)) => Ok(Value::Object(refusal.details().clone())),
            other => Err(format!("{other:?}")),
        }
    }

    /// A refusal shows the key the command resolved, and a server only where its host is made of
    /// the characters a plain host may have, at most 253 of them.
    ///
    /// Scenario: sessions kept for servers whose host is not plain, each called at `ana`: one whose
    /// file names the key `bo`, one whose file names no key; and servers whose host is `127.1`,
    /// `[::1%25en0]`, a name of 300 letters, one holding U+202E or U+200B, one holding a `%` escape,
    /// and one with a user part.
    ///
    /// Expected behavior:
    /// - the key is `ana` in each, whatever the file names;
    /// - `http://127.1:7117` is shown; every other server is left out.
    #[test]
    fn a_refusal_shows_the_resolved_key_and_only_a_server_of_a_plain_host_s_characters()
    -> Result<(), String> {
        let long = format!("http://{}.1:7117", "a".repeat(300));
        let hidden = [
            "http://[::1%25en0]:7117",
            long.as_str(),
            "http://exa\u{202E}mple.1:7117",
            "http://exa\u{200B}mple.1:7117",
            "http://user%40secret%3Atoken.1:7117",
            "http://user@127.1:7117",
        ];

        let shown = details(&session("bo", "http://127.1:7117"), "ana")?;
        let unkeyed = details(&session("", "http://127.1:7117"), "ana")?;
        let left = (hidden.iter())
            .map(|server| details(&session("ana", server), "ana"))
            .collect::<Result<Vec<_>, String>>()?;

        let plain = serde_json::json!({ "key": "ana", "server": "http://127.1:7117" });
        assert_eq!((&shown, &unkeyed), (&plain, &plain));
        for (server, details) in hidden.iter().zip(&left) {
            assert_eq!(details, &serde_json::json!({ "key": "ana" }), "{server}");
        }
        Ok(())
    }

    /// The results of `session`, `register` and `front` say each key they share in one sentence,
    /// the one the session's file gives it.
    ///
    /// Scenario: `key`, `seat`, `server` and `space` in the three results, and `hold` in
    /// `register`'s and `front`'s, by their pointers.
    ///
    /// Expected behavior:
    /// - each place's text is the sentence `SHARED` gives its key.
    #[test]
    fn session_register_and_front_say_each_key_they_share_in_one_sentence() {
        let all = ["session", "register", "front"];
        let shared: [(&str, &[&str]); 5] = [
            ("key", &all),
            ("seat", &all),
            ("server", &all),
            ("space", &all),
            ("hold", &["register", "front"]),
        ];

        for (key, leaves) in shared {
            let said = (super::SHARED.iter()).find(|(shared, _)| *shared == key);
            let said = said.map(|(_, said)| *said);
            for leaf in leaves {
                let result = crate::describe::told::tests::result(leaf);
                let at = format!("/properties/{leaf}/properties/{key}/description");
                let text = result.pointer(&at).and_then(Value::as_str);
                assert_eq!(text, said, "`{key}` in {leaf}");
            }
        }
    }
}
