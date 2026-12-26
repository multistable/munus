// SPDX-License-Identifier: Apache-2.0
//! The command line's profile: read in layers, the file, the variable, then the line, and shown by
//! `config show` with where each value came from and never a credential; read strictly, a value
//! not understood refused `invalid_setting` at every line, naming its setting; and the reach it
//! gives `register` and `rule`: a server named or none, and a credential or none.

use std::ffi::OsString;
use std::path::Path;

use munus_cli::{Settings, SystemClock, SystemPlane, SystemRandom, Tree, World};
use serde_json::{Value, json};

use crate::config::{answered, fresh, tree};
use crate::planted::Failed;

/// A case of a profile not understood: its file's text, its variables, the setting its refusal
/// names, and the value.
type Strict<'a> = (&'a str, Vec<(&'a str, &'a str)>, String, String);

/// A line that reaches a served munus: its variables, its words, and the reason it is refused.
type Reaching<'a> = (Vec<(&'a str, &'a str)>, Vec<&'a str>, &'a str);

/// Writes `text` as the profile's file under `folder`, where `XDG_CONFIG_HOME` names `folder`.
fn profile(folder: &Path, text: &str) -> Result<(), Failed> {
    std::fs::create_dir_all(folder.join("munus"))?;
    std::fs::write(folder.join("munus").join("profile.toml"), text)?;
    Ok(())
}

/// Returns `setting` as a refusal's detail holds it: itself, or its first
/// [`munus_cli::bound::ECHO`] characters and a mark, as a long path of the test's own folder is.
fn shortened(setting: &str) -> String {
    if setting.chars().count() <= munus_cli::bound::ECHO {
        return setting.to_owned();
    }
    let kept: String = setting.chars().take(munus_cli::bound::ECHO).collect();
    format!("{kept}…")
}

/// Returns what `words` is answered with in a world of `variables` alone, the profile read for its
/// form too, as the program reads it.
fn read_as_the_program(
    directory: &Path,
    variables: &[(&str, &str)],
    words: &[&str],
) -> Result<Value, Failed> {
    let held: Vec<(String, OsString)> = (variables.iter())
        .map(|(name, value)| ((*name).to_owned(), OsString::from(*value)))
        .collect();
    let lookup = move |name: &str| {
        (held.iter())
            .find(|(given, _)| given == name)
            .map(|(_, value)| value.clone())
    };
    let settings = Settings::read(&lookup);
    let world = World::new(
        lookup,
        Some(directory.to_path_buf()),
        SystemRandom,
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    );
    let tree: Tree = munus_cli::tree_in(world)?;
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    let answered = munus_cli::answer(&tree, &words, &settings, &SystemClock)?;
    Ok(serde_json::to_value(answered.output())?)
}

/// `config show` gives each value of the profile with where it came from: the file, then the
/// variable over it, or the default; and never a credential.
///
/// Scenario: in a folder of its own, named by `XDG_CONFIG_HOME`, a profile naming the server
/// `http://127.0.0.1:7117`, the space `kit`, the credential command `signer token --audience munus`,
/// a wait of 5 seconds for it and the form `human`, and a program `signer` in a folder that `PATH`
/// names; `munus config show` with those two variables alone; then with `MUNUS_SERVER`,
/// `MUNUS_SPACE=eng`, `MUNUS_OUTPUT=json` and `MUNUS_TOKEN`, set to a text the run makes, beside
/// them; then with no variable at all.
///
/// Expected behavior:
/// - with the file alone, its path, read, from the default place; the server, `kit`, `signer`, 5 and
///   `human`, each from `file`;
/// - with the variables, the server `http://127.0.0.1:9`, `eng`, `MUNUS_TOKEN` and `json`, each from
///   `environment`, the wait still the file's, and the line holds nothing of what `MUNUS_TOKEN`
///   holds;
/// - with no variable, no file and no value but the wait, 30, and the form `json`, each from
///   `default`.
#[test]
fn config_show_gives_each_value_of_the_profile_with_where_it_came_from() -> Result<(), Failed> {
    let folder = fresh("profile-layers")?;
    profile(
        &folder,
        "server = \"http://127.0.0.1:7117\"\nspace = \"kit\"\ncredential = [\"signer\", \"token\", \"--audience\", \"munus\"]\ncredential_wait = 5\noutput = \"human\"\n",
    )?;
    let home = folder.to_string_lossy().into_owned();
    let planted = format!("planted-{}", std::process::id());
    let file = folder.join("munus").join("profile.toml");
    let programs = folder.join("programs");
    std::fs::create_dir_all(&programs)?;
    std::fs::write(programs.join("signer"), "")?;
    let programs = programs.to_string_lossy().into_owned();

    let filed = answered(
        &tree(&folder, &[("XDG_CONFIG_HOME", &home), ("PATH", &programs)])?,
        &["config", "show"],
    )?;
    let over = answered(
        &tree(
            &folder,
            &[
                ("XDG_CONFIG_HOME", &home),
                ("PATH", &programs),
                ("MUNUS_SERVER", "http://127.0.0.1:9"),
                ("MUNUS_SPACE", "eng"),
                ("MUNUS_OUTPUT", "json"),
                ("MUNUS_TOKEN", &planted),
            ],
        )?,
        &["config", "show"],
    )?;
    let none = answered(&tree(&folder, &[])?, &["config", "show"])?;

    assert_eq!(
        filed["result"]["profile"],
        json!({
            "file": { "value": file.to_string_lossy(), "source": "default", "read": true },
            "server": { "value": "http://127.0.0.1:7117", "source": "file" },
            "space": { "value": "kit", "source": "file" },
            "credential": { "value": "signer", "source": "file" },
            "credential_wait": { "value": 5, "source": "file" },
            "output": { "value": "human", "source": "file" }
        }),
        "{filed}"
    );
    assert_eq!(
        over["result"]["profile"],
        json!({
            "file": { "value": file.to_string_lossy(), "source": "default", "read": true },
            "server": { "value": "http://127.0.0.1:9", "source": "environment" },
            "space": { "value": "eng", "source": "environment" },
            "credential": { "value": "MUNUS_TOKEN", "source": "environment" },
            "credential_wait": { "value": 5, "source": "file" },
            "output": { "value": "json", "source": "environment" }
        }),
        "{over}"
    );
    assert!(!over.to_string().contains(&planted), "{over}");
    assert_eq!(
        none["result"]["profile"],
        json!({
            "file": { "value": null, "source": "default", "read": false },
            "server": { "value": null, "source": "default" },
            "space": { "value": null, "source": "default" },
            "credential": { "value": null, "source": "default" },
            "credential_wait": { "value": 30, "source": "default" },
            "output": { "value": "json", "source": "default" }
        }),
        "{none}"
    );
    std::fs::remove_dir_all(&folder)?;
    Ok(())
}

/// A profile or a variable of it that is not understood refuses every line `invalid_setting`,
/// naming the setting, as it was set, and what it takes; the profile's form is the line's.
///
/// Scenario: in a folder of its own, named by `XDG_CONFIG_HOME`, `munus describe grant` under
/// each of: a profile with a key no profile has; one whose `server` is no URL a client calls; one
/// whose `output` is `loud`; one whose `credential` is one text, not a list; one whose
/// `credential_wait` is 0, and one whose is 601; a file that is no TOML; `MUNUS_PROFILE` naming a
/// file that is not there; and `MUNUS_SERVER` that is no URL. Then a profile whose `output` is
/// `human`.
///
/// Expected behavior:
/// - each is refused `invalid_setting`, naming the file's path and its key, the file's path,
///   `MUNUS_PROFILE` or `MUNUS_SERVER`, and what was set: a number as it is, a URL's scheme and
///   host, and any other text in words alone, as `a text of 4 characters`;
/// - the last answers in the readable form.
#[test]
fn a_profile_not_understood_refuses_every_line_naming_its_setting() -> Result<(), Failed> {
    let folder = fresh("profile-strict")?;
    let home = folder.to_string_lossy().into_owned();
    let file = folder.join("munus").join("profile.toml");
    let shown = file.to_string_lossy().into_owned();
    let missing = folder.join("nowhere.toml").to_string_lossy().into_owned();
    let cases: [Strict<'_>; 9] = [
        (
            "region = \"eu\"\n",
            vec![],
            format!("{shown}: region"),
            "region".to_owned(),
        ),
        (
            "server = \"ftp://munus.example\"\n",
            vec![],
            format!("{shown}: server"),
            "ftp://munus.example".to_owned(),
        ),
        (
            "output = \"loud\"\n",
            vec![],
            format!("{shown}: output"),
            "a text of 4 characters".to_owned(),
        ),
        (
            "credential = \"signer token\"\n",
            vec![],
            format!("{shown}: credential"),
            "a text".to_owned(),
        ),
        (
            "credential_wait = 0\n",
            vec![],
            format!("{shown}: credential_wait"),
            "0".to_owned(),
        ),
        (
            "credential_wait = 601\n",
            vec![],
            format!("{shown}: credential_wait"),
            "601".to_owned(),
        ),
        ("server = \n", vec![], shown.clone(), String::new()),
        (
            "",
            vec![("MUNUS_PROFILE", &missing)],
            "MUNUS_PROFILE".to_owned(),
            "a path to no file that this user can read".to_owned(),
        ),
        (
            "",
            vec![("MUNUS_SERVER", "127.0.0.1:7117")],
            "MUNUS_SERVER".to_owned(),
            "a text that is no URL".to_owned(),
        ),
    ];

    for (text, more, setting, value) in cases {
        profile(&folder, text)?;
        let mut variables = vec![("XDG_CONFIG_HOME", home.as_str())];
        variables.extend(more);
        let refused = read_as_the_program(&folder, &variables, &["describe", "grant"])?;
        assert_eq!(refused["error"]["reason"], "invalid_setting", "{refused}");
        assert_eq!(
            refused["error"]["details"]["setting"],
            shortened(&setting),
            "{refused}"
        );
        if !value.is_empty() {
            assert_eq!(refused["error"]["details"]["value"], value, "{refused}");
        }
    }
    profile(&folder, "output = \"human\"\n")?;
    let words: Vec<String> = ["describe", "grant"].map(str::to_owned).to_vec();
    let lookup = |name: &str| (name == "XDG_CONFIG_HOME").then(|| OsString::from(&home));
    let settings = Settings::read(lookup);
    let answered = munus_cli::answer(&munus_cli::tree()?, &words, &settings, &SystemClock)?;
    assert_eq!(answered.form(), munus_cli::Form::Human);
    std::fs::remove_dir_all(&folder)?;
    Ok(())
}

/// A credential written in the profile by mistake, as `credential`, is never shown in the refusal
/// of it, whatever its kind: the refusal names the key, and says the value's kind alone.
///
/// Scenario: in a folder of its own, named by `XDG_CONFIG_HOME`, `munus describe grant` under a
/// profile whose `credential` is a text the run makes, as a credential would be written; then one
/// whose `credential` is a list of that text and an empty word.
///
/// Expected behavior:
/// - each is refused `invalid_setting`, naming the file's path and `credential`, its value `a text`
///   and `a list`;
/// - the text the run made is nowhere in either line.
#[test]
fn a_credential_written_in_the_profile_is_never_shown() -> Result<(), Failed> {
    let folder = fresh("profile-unshown")?;
    let home = folder.to_string_lossy().into_owned();
    let shown = folder.join("munus").join("profile.toml");
    let planted = format!("planted.{}.credential", std::process::id());
    let written = [
        (format!("credential = \"{planted}\"\n"), "a text"),
        (format!("credential = [\"{planted}\", \"\"]\n"), "a list"),
    ];

    for (text, kind) in written {
        profile(&folder, &text)?;
        let refused = read_as_the_program(
            &folder,
            &[("XDG_CONFIG_HOME", home.as_str())],
            &["describe", "grant"],
        )?;

        assert_eq!(refused["error"]["reason"], "invalid_setting", "{refused}");
        let setting = format!("{}: credential", shown.to_string_lossy());
        assert_eq!(
            refused["error"]["details"]["setting"],
            shortened(&setting),
            "{refused}"
        );
        assert_eq!(refused["error"]["details"]["value"], kind, "{refused}");
        assert!(!refused.to_string().contains(&planted), "{refused}");
    }
    std::fs::remove_dir_all(&folder)?;
    Ok(())
}

/// `register` and `rule` reach a served munus by `--server`, `MUNUS_SERVER` or the profile's
/// `server`, never with `--data` or `--port` beside `--server`, and need a credential for it.
///
/// Scenario: in a folder of its own, with a state directory and no profile, `munus register --role
/// agent --server <url>` and `munus rule agent --server <url>` with no credential; `munus register
/// --role agent` with `MUNUS_SERVER` and no credential; `munus register --role agent --server`
/// beside `--port`; and `munus register --role agent --server 127.0.0.1:7117`.
///
/// Expected behavior:
/// - the first three are refused `no_credential`, before any call;
/// - `--server` beside `--port` is refused `invalid_usage`;
/// - a `--server` that is no URL is refused `invalid_setting`, naming `--server`.
#[test]
fn register_and_rule_reach_a_served_munus_with_a_credential_alone() -> Result<(), Failed> {
    let folder = fresh("profile-reach")?;
    let state = folder.join("state").to_string_lossy().into_owned();
    let base = [("MUNUS_STATE_DIR", state.as_str()), ("MUNUS_KEY", "ana")];
    let with = |more: &[(&'static str, &'static str)]| {
        let mut variables = base.to_vec();
        variables.extend_from_slice(more);
        variables
    };
    let url = "http://127.0.0.1:1";

    let lines: [Reaching<'_>; 5] = [
        (
            with(&[]),
            vec!["register", "--role", "agent", "--server", url],
            "no_credential",
        ),
        (
            with(&[]),
            vec!["rule", "agent", "--server", url],
            "no_credential",
        ),
        (
            with(&[("MUNUS_SERVER", "http://127.0.0.1:1")]),
            vec!["register", "--role", "agent"],
            "no_credential",
        ),
        (
            with(&[]),
            vec![
                "register", "--role", "agent", "--server", url, "--port", "7117",
            ],
            "invalid_usage",
        ),
        (
            with(&[]),
            vec!["register", "--role", "agent", "--server", "127.0.0.1:7117"],
            "invalid_setting",
        ),
    ];
    for (variables, words, reason) in lines {
        let refused = answered(&tree(&folder, &variables)?, &words)?;
        assert_eq!(refused["error"]["reason"], reason, "{words:?}: {refused}");
        if reason == "invalid_setting" {
            assert_eq!(
                refused["error"]["details"]["setting"], "--server",
                "{refused}"
            );
        }
    }
    std::fs::remove_dir_all(&folder)?;
    Ok(())
}
