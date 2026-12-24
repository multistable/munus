// SPDX-License-Identifier: Apache-2.0
//! How a server serves A2A: the port it listens on, the address its clients call, the seat each
//! principal acts as, and who reads a card; made from the settings, written into the start's value,
//! and read back from it.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::settings::schema::restating;
use super::settings::{Kind, LOOPBACK, Mode, Settings, Source};
use crate::describe::told::described;

/// How a server serves A2A.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Serve, Token};
///
/// let token = Token::read("dev_0123456789abcdef0123456789abcdef").ok_or("a token")?;
/// let serve = Serve::read(&serde_json::Map::new(), |_| Ok(token.clone()))?;
/// let a2a = serve.a2a().ok_or("development serves A2A")?;
/// assert_eq!((a2a.port, a2a.base(a2a.port).as_str()), (7118, "http://127.0.0.1:7118"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct A2a {
    /// The port it listens on, at the server's own address; `0` for one the system chooses.
    pub port: u16,
    /// The address its clients call, where the settings name one, with no `/` at its end.
    pub url: Option<String>,
    /// The address each principal named here acts as.
    pub callers: BTreeMap<String, String>,
    /// The address whose card the host's own root gives, where it gives one.
    pub root: Option<String>,
    /// Whether anyone reads a card, with no credential.
    pub public_cards: bool,
    /// Whether its port gives way where it is taken, to one the system chooses: in development,
    /// where no setting named it, since a port nobody asked for is no reason to stop a server.
    pub gives_way: bool,
}

impl A2a {
    /// Returns how `settings` serve A2A, none where they do not.
    pub(super) fn of(settings: &Settings) -> Option<Self> {
        settings.serves_a2a().then(|| Self {
            port: (settings.value("a2a.port").and_then(Value::as_u64))
                .and_then(|port| u16::try_from(port).ok())
                .unwrap_or_default(),
            url: (settings.text("a2a.public_url")).map(|url| url.trim_end_matches('/').to_owned()),
            callers: named(settings.value("a2a.callers")),
            root: settings.text("a2a.root").map(str::to_owned),
            public_cards: settings.value("a2a.public_cards") == Some(&Value::Bool(true)),
            gives_way: settings.mode() == Mode::Development
                && matches!(
                    settings.source("a2a.port"),
                    Some(Source::Default | Source::Mode) | None
                ),
        })
    }

    /// Returns what every agent's URL begins with where it listens at `port`: the address the
    /// settings name; else, in development, this machine's own.
    #[must_use]
    pub fn base(&self, port: u16) -> String {
        (self.url.clone()).unwrap_or_else(|| format!("http://{LOOPBACK}:{port}"))
    }

    /// Whether its clients call it over plain HTTP.
    pub(super) fn plain(&self) -> bool {
        (self.url.as_ref()).is_none_or(|url| url.starts_with("http://"))
    }

    /// Returns it as the start's value writes it.
    pub(super) fn value(&self) -> Value {
        let mut value = Map::new();
        value.insert("port".to_owned(), json!(self.port));
        if let Some(url) = &self.url {
            value.insert("url".to_owned(), json!(url));
        }
        value.insert("callers".to_owned(), json!(self.callers));
        if let Some(root) = &self.root {
            value.insert("root".to_owned(), json!(root));
        }
        value.insert("public_cards".to_owned(), json!(self.public_cards));
        if self.gives_way {
            value.insert("port_gives_way".to_owned(), json!(true));
        }
        Value::Object(value)
    }

    /// Returns how `value`, as the start's value writes it, serves A2A.
    pub(super) fn read(value: &Value) -> Option<Self> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Self {
            port: u16::try_from(value.get("port")?.as_u64()?).ok()?,
            url: text("url"),
            callers: named(value.get("callers")),
            root: text("root"),
            public_cards: value.get("public_cards")?.as_bool()?,
            gives_way: match value.get("port_gives_way") {
                None => false,
                Some(gives_way) => gives_way.as_bool()?,
            },
        })
    }

    /// Returns the schema of the form [`A2a::value`] writes.
    pub(super) fn schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "port": restating(Kind::Port.schema(), "a2a.port"),
                "url": restating(Kind::Url.schema(), "a2a.public_url"),
                "callers": restating(Kind::Callers.schema(), "a2a.callers"),
                "root": restating(Kind::Seat.schema(), "a2a.root"),
                "public_cards": restating(Kind::Truth.schema(), "a2a.public_cards"),
                "port_gives_way": described(Kind::Truth.schema(), "Whether its port gives way where it is taken, to one the system chooses: in development, where no setting named it, since a port nobody asked for is no reason to stop a server.")
            },
            "required": ["port", "callers", "public_cards"]
        })
    }
}

/// Returns the address each principal of `callers`, a table of them, acts as; none where it is none.
fn named(callers: Option<&Value>) -> BTreeMap<String, String> {
    (callers.and_then(Value::as_object).into_iter().flatten())
        .filter_map(|(principal, seat)| Some((principal.clone(), seat.as_str()?.to_owned())))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use serde_json::{Map, Value, json};

    use crate::Error;
    use crate::serve::settings::{Layers, Settings};
    use crate::serve::{Event, Ready, Serve};

    /// Returns the start of production whose variables are `variables`, its issuer one of the
    /// test's, at a port the system chooses.
    fn production(variables: &[(&str, &str)]) -> Serve {
        let issuers = r#"[{"issuer":"platform","jwks":"https://platform.example/keys","audience":"munus","prefix":"app"}]"#;
        let standing = [
            ("MUNUS_MODE", "production"),
            ("MUNUS_IDENTITY_KIND", "oidc"),
            ("MUNUS_IDENTITY_ISSUERS", issuers),
        ];
        let variable = |name: &str| {
            (standing.iter().chain(variables))
                .find(|(held, _)| *held == name)
                .map(|(_, value)| OsString::from(value))
        };
        let layers = Layers {
            options: &Map::new(),
            variables: &variable,
            directory: None,
        };
        let settings = Settings::layered(&layers).unwrap();
        Serve::of(&settings, |_| Err(Error::Json)).unwrap()
    }

    /// `server.ready` says the address A2A's clients call, and warns where that is plain HTTP; and
    /// a start that names none says nothing of A2A.
    ///
    /// Scenario: production's starts that name no address, one over HTTPS with a path and a `/` at
    /// its end, and one over HTTP, each ready at port 7117 with A2A at 7118.
    ///
    /// Expected behavior:
    /// - the first has no `a2a` and no warning;
    /// - the second has its address with no `/` at its end, and no warning;
    /// - the third has its address, and a warning that names `a2a.public_url`.
    #[test]
    fn a_ready_server_says_where_a2a_is_called_and_warns_of_plain_http() {
        let ready = |variables: &[(&str, &str)]| {
            let ready = Ready::new(&production(variables), 7117, Some(7118));
            let value = Value::Object(Event::Ready(ready).value());
            (value["a2a"].clone(), value["warning"].clone())
        };

        let closed = ready(&[]);
        let secure = ready(&[("MUNUS_A2A_PUBLIC_URL", "https://agents.example/munus/")]);
        let plain = ready(&[("MUNUS_A2A_PUBLIC_URL", "http://agents.example")]);

        assert_eq!(closed, (Value::Null, Value::Null));
        assert_eq!(secure, (json!("https://agents.example/munus"), Value::Null));
        assert_eq!(plain.0, "http://agents.example");
        let warning = plain.1.as_str().unwrap();
        assert!(warning.contains("`a2a.public_url`"), "{warning}");
    }

    /// How a start serves A2A is read back from its value as it was written.
    ///
    /// Scenario: production's starts that name no address, the address alone, and every setting of
    /// A2A.
    ///
    /// Expected behavior:
    /// - each is read back as it was;
    /// - the last's value is asserted whole.
    #[test]
    fn a_start_s_a2a_is_read_back_from_its_value() {
        let url = ("MUNUS_A2A_PUBLIC_URL", "https://agents.example");
        let every = [
            url,
            ("MUNUS_A2A_PORT", "9000"),
            ("MUNUS_A2A_CALLERS", r#"{"app:agent:7":"client/7"}"#),
            ("MUNUS_A2A_ROOT", "agent/desk"),
            ("MUNUS_A2A_PUBLIC_CARDS", "true"),
        ];

        for variables in [&[][..], &[url], &every] {
            let start = production(variables);
            assert_eq!(Serve::shown(&start.value(), None), Ok(start));
        }
        assert_eq!(
            production(&every).value()["a2a"],
            json!({
                "port": 9000, "url": "https://agents.example",
                "callers": { "app:agent:7": "client/7" },
                "root": "agent/desk", "public_cards": true
            })
        );
    }
}
