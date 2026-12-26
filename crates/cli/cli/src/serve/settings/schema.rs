// SPDX-License-Identifier: Apache-2.0
//! The settings file's schema, the settings' reference page and each setting's entry, as
//! `describe setting <key>` gives it, each written from the one table, so that none can name a
//! setting the table lacks: `cargo xtask gen` writes the first two to
//! `crates/cli/cli/schemas/settings.v1.json` and `docs/settings.md`, and holds them to the table.

use std::fmt::Write as _;

use serde_json::{Map, Value, json};
use wire::{SettingEntry, Text};

use super::table::{Line, SETTINGS, Setting, tables};
use crate::Error;
use crate::describe::told;

/// Returns `schema` with the sentence of the setting at `path` as its description, read from the
/// settings' table where the schema is built, so that a key of a result that restates a setting
/// says what the setting says; unchanged where no setting is at `path`, which the tests of each
/// result find.
#[must_use]
pub fn restating(schema: Value, path: &str) -> Value {
    match SETTINGS.iter().find(|setting| setting.path == path) {
        Some(setting) => told::described(schema, setting.about),
        None => schema,
    }
}

/// Returns `schema` with each of its keys `keys` names restating the setting it names beside it.
#[must_use]
pub fn restating_each(mut schema: Value, keys: &[(&str, &str)]) -> Value {
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        for (key, path) in keys {
            if let Some(held) = properties.get_mut(*key) {
                *held = restating(held.take(), path);
            }
        }
    }
    schema
}

/// Returns the JSON Schema of the settings file: each setting at its path, with its kind, its
/// default and what it says, and no key that the table does not hold, at any depth.
///
/// # Examples
///
/// ```
/// let schema = munus_cli::serve::settings::schema::schema();
/// assert_eq!(schema["properties"]["listen"]["properties"]["port"]["default"], 7117);
/// assert_eq!(schema["additionalProperties"], false);
/// ```
#[must_use]
pub fn schema() -> Value {
    let mut top = Map::new();
    for setting in SETTINGS
        .iter()
        .filter(|setting| !setting.path.contains('.'))
    {
        top.insert(setting.path.to_owned(), property(setting));
    }
    for table in tables() {
        let mut inner = Map::new();
        for setting in &SETTINGS {
            if let Some((_, key)) = setting
                .path
                .split_once('.')
                .filter(|(within, _)| *within == table)
            {
                inner.insert(key.to_owned(), property(setting));
            }
        }
        top.insert(
            table.to_owned(),
            json!({ "type": "object", "properties": inner, "additionalProperties": false }),
        );
    }
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "munus settings",
        "description": "The settings file of `munus serve`, read strictly: a key that no setting names is refused. Generated from the settings' table; edit that, never this file.",
        "type": "object",
        "properties": top,
        "additionalProperties": false
    })
}

/// Returns the schema of one setting: its kind's, with what it says and its default.
fn property(setting: &Setting) -> Value {
    let mut property = setting.kind.schema();
    if let Value::Object(fields) = &mut property {
        fields.insert("description".to_owned(), Value::from(setting.about));
        if let Some(default) = setting.default.and_then(|text| setting.kind.text(text)) {
            fields.insert("default".to_owned(), default);
        }
    }
    property
}

/// Returns the settings' reference page, as Markdown.
///
/// # Examples
///
/// ```
/// assert!(munus_cli::serve::settings::schema::page().contains("| `listen.port` |"));
/// ```
#[must_use]
pub fn page() -> String {
    let mut page = String::from(INTRODUCTION);
    page.push_str(
        "| Setting | Takes | Default | Production's default | Variable | Option | What it says |\n",
    );
    page.push_str("|---|---|---|---|---|---|---|\n");
    for setting in &SETTINGS {
        let shown =
            |text: Option<&str>| text.map_or_else(|| "none".to_owned(), |text| format!("`{text}`"));
        let option = option(setting.line, "`").unwrap_or_else(|| "none".to_owned());
        let _ = writeln!(
            page,
            "| `{}` | {} | {} | {} | `{}` | {option} | {} |",
            setting.path,
            setting.kind.takes(),
            shown(setting.default),
            shown(setting.production),
            setting.variable,
            setting.about,
        );
    }
    page.push_str(CLOSING);
    page
}

/// Returns each setting's entry, in the table's order, as `describe setting <key>` gives it: a
/// field for each column of the page, the default, production's and the option left out where
/// the page says none.
///
/// # Errors
///
/// [`Error`] when a text of the table is one that the wire refuses, a fault of the program.
///
/// # Examples
///
/// ```
/// let entries = munus_cli::serve::settings::schema::described()?;
/// let port = entries.iter().find(|entry| entry.name() == "listen.port").ok_or("listen.port")?;
/// assert_eq!((port.variable(), port.option().map(|option| option.as_str())), ("MUNUS_LISTEN_PORT", Some("--port")));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn described() -> Result<Vec<SettingEntry>, Error> {
    let text = |text: Option<&str>| text.map(Text::new).transpose();
    let mut entries = Vec::new();
    for setting in &SETTINGS {
        let option = option(setting.line, "");
        let entry = SettingEntry::new(
            Text::new(setting.path)?,
            Text::new(&setting.kind.takes())?,
            Text::new(setting.about)?,
            Text::new(setting.variable)?,
        )
        .defaulting(text(setting.default)?, text(setting.production)?)
        .on_the_line(text(option.as_deref())?);
        entries.push(entry);
    }
    Ok(entries)
}

/// Returns the option of the line that sets a setting, its flag written between two `mark`s, and,
/// where it gives the setting a value of its own, that value, as the page's `` `--data` gives
/// `directory` ``; none where no option sets it. The page and each setting's entry say it in these
/// words alone, the entry with no mark round the flag.
fn option(line: Line, mark: &str) -> Option<String> {
    match line {
        Line::None => None,
        Line::Takes(option) => Some(format!("{mark}--{option}{mark}")),
        Line::Implied(option, value) => Some(format!("{mark}--{option}{mark} gives `{value}`")),
    }
}

/// What the page says before its table.
const INTRODUCTION: &str = "# Settings

Settings say how `munus serve` runs: its mode, where it listens, what it serves and where it keeps it. What a space holds is kept in its store, never in a setting, but for `charter.roles`: roles the server declares, or amends where they differ, as the space's owner at each start before it listens, each a `rule` in the ledger like the owner's own. A role the settings leave out stays as it stands. This page is written from the settings' own table by `cargo xtask gen`, as is the settings file's schema, `crates/cli/cli/schemas/settings.v1.json`, and each row is the entry `munus describe setting <key>` gives: edit the table, never the page.

A start reads each setting in layers, each over the one before:

1. its default;
2. its mode's own, where production's differs;
3. the TOML file that `--config` names;
4. its variable;
5. its option on the line.

The file is read strictly: a key that no setting names, or a value of another kind than its setting takes, is refused. The whole is then checked against its mode:

- development listens on `127.0.0.1` alone;
- a store in a directory names it, and a store in memory names none;
- production takes no held clock, no store in memory, and no development identity: its identity is `oidc`;
- `oidc` names its issuers, and development's identity names none; no two issuers share a prefix or an `iss`; each issuer's keys are read over `https`, or `http` on `127.0.0.1` or `localhost`; and with `oidc` the owner is a principal an issuer's token names, `<prefix>:<sub>`;
- production serves A2A only where `a2a.public_url` names the address clients call, and takes no other setting of A2A without it; and `a2a.port` is never `listen.port`;
- a file that `doors.token` names is one the server can read, and holds a token; `munus migrate`, which rings no door, does not read it.

With `oidc`, a call carries `authorization: Bearer <token>`, a JWS in RS256 or ES256 that an issuer signed: its `iss` names the issuer exactly, its `kid` one of the keys at the issuer's `jwks`, its `aud` the issuer's `audience`; its `exp`, `nbf` and `iat` hold within 30 seconds; and its principal is `<prefix>:<sub>`. A call that states another principal in `munus-principal` is refused. The keys are read through no proxy, whatever the environment says. A token refused is `token_refused`, naming the check it failed; one whose issuer's keys cannot be read, `keys_unavailable`. The keys are read at the first token, again after five minutes or for a `kid` they lack, never twice in a minute, and the last read are used for an hour while a read fails. A token whose key is held is checked at once, and the keys are read beside it: only a token whose `kid` they lack, or whose issuer has no keys in use, waits for a read, and a server of keys that answers slowly holds up no other.

With `charter.roles`, the start reads the roles the store holds once its space is made, and makes the owner's `rule` of each role the charter names that the store lacks, or holds with another `scope`, `eligible` or `match`: each under the id `charter:<digest>:<role>:<revision>`, the charter's digest's 64 digits and the revision it read, so that the ledger keeps which charter made each change. The log says each change, `charter.applied`, and each role the store holds that the charter leaves out, `charter.extra`, which it keeps as it stands. A role that cannot be made to stand as the charter says refuses the start, `charter_refused`, before it listens, naming the role and the cause: one whose seats are its keys, `scope = \"key\"`, which keeps that scope whatever a `rule` says, before any `rule` is made; one whose `rule` the plane refuses, or the server cannot make, after the `rule`s of the roles before it; and one that does not stand as the settings say once every `rule` is answered. While it serves, the server refuses each `rule` that names a role of its charter that the plane would admit, `chartered`, a retry of one recorded before answered as it was. While the charter declares any role, the space is closed: a start at a role that does not stand is refused `undeclared`, whoever owns the space, and a runtime takes a role the charter names, or another that stands, which the log names `charter.extra` where the store held it at the start. With no role in the settings, it is closed while today's owner is the principal that declared one of its roles, so naming another owner, or taking the roles out of them, can open it, with no word from the server. An owner's `rule` of a role that another principal declared does not close it; one of a role that did not stand does. A server started on the same store without the roles is closed or open by its own settings.

Each refusal is `settings_refused`, which names the setting, where its value came from (`default`, `mode`, `file`, `environment` or `flag`), and the change it needs. `munus config check` runs the same reading and check with no server, and `munus config show` gives each setting's value and where it came from. It hides the value of `store.password`, as `(hidden)`; the user, the password, the query and the fragment of a URL, each as `(hidden)`, and all of it but its scheme where an `@` follows a `/`, a `\\`, a `?` or a `#` after the scheme, any of which may then be a password's, or where the rest is no URL; an issuer's `jwks` that is no URL, and its `issuer` that is none but holds an `@`, as `(hidden: no URL)`; a database's address as it was set where it reads, holding no password then, but by its scheme alone where a `:` before its first `?` and an `@` after it leave its user's part in doubt; and one that does not read with its password hidden, in its user's part, or as `password` or `sslpassword` with all of its query after that, and all of it but its scheme where an `@` follows a `/`, a `\\`, a `?` or a `#` after the scheme, as of a URL; and the value of `doors.token` or `store.password_file` where no file is there, as `(hidden: no such file here)`, which a path that is misspelt shows too, or one of another machine. Any other value is shown as it was set. The start's line, `server.ready`, and the refusals of an issuer give the issuers' addresses as `config show` does, and each refusal of an issuer names its prefix beside it. What `config check` passes may carry `warnings`, each the `setting` it is of, what it `says` and its `fix`, of settings that may not do what was meant, such as an issuer named with no `org` ([tokens](tokens.md)); a warning changes nothing that is admitted.

";

/// What the page says after its table.
const CLOSING: &str = "
A file that sets every setting at its default in development:

```toml
mode = \"development\"
space = \"dev\"
owner = \"owner\"
clock = \"system\"

[listen]
address = \"127.0.0.1\"
port = 7117

[store]
kind = \"memory\"

[identity]
kind = \"development\"
```

A file of production, trusting two issuers, one whose `iss` is no address, its owner a principal that the first's tokens name:

```toml
mode = \"production\"
owner = \"app:operator:7\"

[store]
kind = \"directory\"
data = \"/var/lib/munus\"

[identity]
kind = \"oidc\"

[[identity.issuers]]
issuer = \"platform\"
jwks = \"https://platform.example/auth/jwks.json\"
audience = \"munus-prod\"
prefix = \"app\"

[[identity.issuers]]
issuer = \"https://oidc.eks.eu-west-1.amazonaws.com/id/EXAMPLED539D4633E53DE1B71EXAMPLE\"
jwks = \"https://oidc.eks.eu-west-1.amazonaws.com/id/EXAMPLED539D4633E53DE1B71EXAMPLE/keys\"
audience = \"munus\"
prefix = \"eks\"

[a2a]
public_url = \"https://agents.example\"
root = \"agent/desk\"
public_cards = true

[a2a.callers]
\"app:agent:7\" = \"client/7\"

[[charter.roles]]
name = \"agent\"
match = \"exact\"
lease = \"none\"
scope = \"key\"
eligible = \"any\"

[[charter.roles]]
name = \"runner\"
match = \"prefix\"
lease = \"none\"
scope = \"none\"
eligible = [\"app:runner:1\", \"app:runner:2\"]
```
";

#[cfg(test)]
mod tests;
