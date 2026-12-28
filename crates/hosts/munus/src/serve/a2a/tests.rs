// SPDX-License-Identifier: Apache-2.0
//! The run of the API and the edge under one stop, over scripted runs; and what the edge is told of
//! the start it serves.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::future::{Future, pending};
use std::sync::Mutex;
use std::time::Duration;

use api_a2a::{Cards, Declares, Hosts, Issuer, Others};
use cli::serve::settings::{Layers, Settings};
use cli::serve::{A2a, Serve, Token};
use cli::{Error, Unstarted};
use listen::Stop;
use serde_json::Map;
use tokio::sync::watch;
use wire::{Reason, Text};

use super::{both, facing, stopping, unseated, untaken};

/// How long a test waits for two runs to end.
const ENDED: Duration = Duration::from_secs(3);

/// How one of two runs ends of itself, where it does: with a failure, or with none.
type Alone = Option<Result<(), Error>>;

/// What each of two runs was told, in the order they ended, and what the two together ended with,
/// where the API, or the edge, ends of itself with `alone`, its first or its second, or else runs
/// until it is told; and `asked` says how they stop.
///
/// # Panics
///
/// Where the two have not ended within [`ENDED`], as where one was never told.
fn ran(
    alone: (Alone, Alone),
    asked: impl Future<Output = Stop>,
) -> (Vec<(&'static str, Stop)>, Result<(), Error>) {
    let (stop, told) = watch::channel(None);
    let ends = Mutex::new(Vec::new());
    let until = |name| {
        let (told, ends) = (told.clone(), &ends);
        async move {
            let how = stopping(told).await;
            ends.lock().unwrap().push((name, how));
            Ok(())
        }
    };
    let (api_alone, edge_alone) = alone;
    let api = async {
        match api_alone {
            Some(ended) => ended,
            None => until("api").await,
        }
    };
    let edge = async {
        match edge_alone {
            Some(ended) => ended,
            None => until("edge").await,
        }
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let both = both(api, edge, asked, &stop);
    let ended = runtime.block_on(async { tokio::time::timeout(ENDED, both).await });
    let ended = ended.expect("the two ended");
    (ends.into_inner().unwrap(), ended)
}

/// One stop reaches both: each is told how, once, and the two end with no failure.
///
/// Scenario: two runs that serve until they are told, asked to drain for five seconds.
///
/// Expected behavior:
/// - each is told to drain for five seconds, and both end well.
#[test]
fn one_stop_reaches_both() {
    let drain = Stop::Draining(Duration::from_secs(5));

    let (told, ended) = ran((None, None), async move { drain });

    assert_eq!(told, [("api", drain), ("edge", drain)]);
    assert_eq!(ended, Ok(()));
}

/// A server that ends of itself stops the other at once, and its failure is the two's.
///
/// Scenario: an API that ends with a failure, and one that ends with none, before any signal, which
/// never comes, beside an edge that serves until it is told; then an edge that ends with a failure,
/// and one that ends with none, beside an API that serves until it is told.
///
/// Expected behavior:
/// - the edge is told to stop now, each time, and then the API, each time;
/// - the two end with the failure where there was one, and with none.
#[test]
fn a_server_that_ends_alone_stops_the_other() {
    let failure = Err(Error::Unstarted(Unstarted::Unbound));

    let failed = ran((Some(failure.clone()), None), pending());
    let ended = ran((Some(Ok(())), None), pending());
    let edge_failed = ran((None, Some(failure.clone())), pending());
    let edge_ended = ran((None, Some(Ok(()))), pending());

    assert_eq!(failed, (vec![("edge", Stop::Now)], failure.clone()));
    assert_eq!(ended, (vec![("edge", Stop::Now)], Ok(())));
    assert_eq!(edge_failed, (vec![("api", Stop::Now)], failure));
    assert_eq!(edge_ended, (vec![("api", Stop::Now)], Ok(())));
}

/// What stands around the edge of `start` at port 7118, whose A2A is at `url` where it names one,
/// gives the root `root` where it names one, names `ana` as `client/ana`, and keeps its cards for
/// callers let in.
fn faced(start: &Serve, url: Option<&str>, root: Option<&str>) -> api_a2a::Facing {
    let a2a = A2a {
        port: 0,
        url: url.map(str::to_owned),
        callers: BTreeMap::from([("ana".to_owned(), "client/ana".to_owned())]),
        root: root.map(str::to_owned),
        public_cards: false,
        gives_way: false,
    };
    facing(start, &a2a, 7_118).unwrap()
}

/// In development a call names this machine, and a principal the settings do not name acts under
/// `a2a`, so that a newcomer's first call needs no setting.
///
/// Scenario: what stands around the edge of `munus serve`, at port 7118, whose A2A names `ana` as
/// `client/ana`, the root `agent/desk`, and cards for callers let in.
///
/// Expected behavior:
/// - its URLs begin `http://127.0.0.1:7118`, and a call names the loopback;
/// - `ana` is `client/ana`, and anyone else under `a2a`;
/// - its root and its cards are the settings', and its cards name no issuer.
#[test]
fn development_s_edge_names_this_machine_and_seats_everyone() {
    let token = Token::read("dev_0123456789abcdef0123456789abcdef").unwrap();
    let start = Serve::read(&Map::new(), |_| Ok(token)).unwrap();

    let facing = faced(&start, None, Some("agent/desk"));

    let text = |text: &str| Text::new(text).unwrap();
    assert_eq!(
        (facing.base.as_str(), facing.hosts, facing.cards),
        ("http://127.0.0.1:7118", Hosts::Loopback, Cards::LetIn)
    );
    assert_eq!(
        facing.callers.named,
        [(text("ana"), text("client/ana"))].into()
    );
    assert_eq!(facing.callers.others, Others::Under(text("a2a")));
    assert_eq!(
        (facing.root, facing.issuers),
        (Some(text("agent/desk")), Vec::new())
    );
}

/// In production a call may name any host, and only a principal the settings name has an address:
/// no setting seats another, so that a token alone lets nobody act.
///
/// Scenario: what stands around the edge of `munus serve` in production, whose tokens an issuer
/// signs, at port 7118, whose A2A is at `https://agents.example` and names `ana` as `client/ana`.
///
/// Expected behavior:
/// - a call may name any host, and its URLs begin with the public one;
/// - `ana` is `client/ana`, and nobody else has an address;
/// - its cards are for callers let in, and name the issuer with its audience.
#[test]
fn production_s_edge_names_any_host_and_seats_only_those_named() {
    let issuers = r#"[{"issuer":"platform","jwks":"https://platform.example/keys","audience":"munus","prefix":"app"}]"#;
    let variables = [
        ("MUNUS_MODE", "production"),
        ("MUNUS_IDENTITY_KIND", "oidc"),
        ("MUNUS_IDENTITY_ISSUERS", issuers),
    ];
    // jscpd:ignore-start: a start of production read from its variables, as the settings' own
    // tests of A2A read one; the program's tests reach no helper of the command line's tests
    let variable = |name: &str| {
        (variables.iter())
            .find(|(held, _)| *held == name)
            .map(|(_, value)| OsString::from(value))
    };
    let layers = Layers {
        options: &Map::new(),
        variables: &variable,
        directory: None,
    };
    // jscpd:ignore-end
    let start = Serve::of(&Settings::layered(&layers).unwrap(), |_| Err(Error::Json)).unwrap();

    let facing = faced(&start, Some("https://agents.example"), None);

    let text = |text: &str| Text::new(text).unwrap();
    assert_eq!(
        (facing.base.as_str(), facing.hosts, facing.cards),
        ("https://agents.example", Hosts::Any, Cards::LetIn)
    );
    assert_eq!(
        (facing.callers.named, facing.callers.others),
        ([(text("ana"), text("client/ana"))].into(), Others::Nobody)
    );
    let platform = Issuer {
        issuer: "platform".to_owned(),
        audience: "munus".to_owned(),
    };
    assert_eq!(facing.issuers, [platform]);
}

/// The log says who was refused for want of an address, and the line of the settings to write.
///
/// Scenario: `app:agent:7` refused in the space `dev`.
///
/// Expected behavior:
/// - the note names the principal, the setting, and the line that lets it in.
#[test]
fn a_caller_with_no_address_is_told_with_the_setting_to_write() {
    let said = unseated("dev", &Text::new("app:agent:7").unwrap());

    assert_eq!(
        (said.space.as_str(), said.note.as_str()),
        (
            "dev",
            "`app:agent:7` called an agent over A2A and has no address to act as: to let it in, name it in `a2a.callers`, `\"app:agent:7\" = \"<role>/<key>\"`"
        )
    );
}

/// The log says who could not take its seat, which seat, and what declares its role: the settings'
/// charter, and in development the line of `munus rule` too.
///
/// Scenario: `guest`, refused its seat `a2a/guest` in the space `dev` because the role is not
/// declared, as development tells it; and `app:agent:7`, refused `client/7` because the role does
/// not admit it, as production tells it.
///
/// Expected behavior:
/// - the first note names the principal, the seat, `charter.roles` and the line of `munus rule`;
/// - the second names `eligible` and `charter.roles`, and no `munus rule`.
#[test]
fn a_caller_that_could_not_take_its_seat_is_told_with_what_declares_its_role() {
    let text = |text: &str| Text::new(text).unwrap();
    let development = untaken(
        "dev",
        (&text("guest"), &text("a2a/guest")),
        Reason::Undeclared,
        Declares::CharterOrRule,
    );
    let production = untaken(
        "dev",
        (&text("app:agent:7"), &text("client/7")),
        Reason::NotEligible,
        Declares::Charter,
    );

    assert_eq!(
        development.note,
        "`guest` called an agent over A2A as `a2a/guest`, and the space does not declare the role `a2a`: declare it in `charter.roles`, or with `munus rule a2a --eligible any --scope key` (`--port`, `--data` or `--server`)"
    );
    assert_eq!(
        production.note,
        "`app:agent:7` called an agent over A2A as `client/7`, and the role `client` does not admit it: admit it in the role's `eligible` in `charter.roles`"
    );
}
