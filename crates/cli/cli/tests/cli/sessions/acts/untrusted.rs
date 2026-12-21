// SPDX-License-Identifier: Apache-2.0
//! What an act at a server the client cannot trust with the token answers, through the client of
//! munus: `server_untrusted`, with its cause, exit class 1, and nothing sent: a server over `https`
//! whose certificate this machine does not trust, and one written `http` at a public address.

use std::sync::Arc;

use munus_cli::session::Sessions;
use munus_cli::{Settings, SystemClock, SystemPlane, SystemRandom};
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::Value;

use super::{scripted, world_of};
use crate::sessions::{Failed, KEY, Place, answered};

/// What a TLS server on 127.0.0.1 presents: a certificate for `127.0.0.1`, signed by an authority
/// made for this run alone, which no machine's trust holds.
fn presenting() -> Result<Arc<ServerConfig>, Failed> {
    let mut params = CertificateParams::new(Vec::<String>::new())?;
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let authority = CertifiedIssuer::self_signed(params, KeyPair::generate()?)?;
    let key = KeyPair::generate()?;
    let certificate =
        CertificateParams::new(vec!["127.0.0.1".to_owned()])?.signed_by(&key, &authority)?;
    let chain: Vec<CertificateDer<'static>> = vec![certificate.der().clone()];
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = (ServerConfig::builder_with_provider(provider))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(chain, key)?;
    Ok(Arc::new(config))
}

/// Returns what `munus send agent/bo --text status` answers through the session `ana` kept at
/// `server`, the client making one attempt of each call: its output and its exit class.
fn sent_to(place: &Place, server: &str) -> Result<(Value, u8), Failed> {
    let mut session = place.session(KEY);
    server.clone_into(&mut session.server);
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let once = SystemPlane::trying(std::num::NonZeroU32::MIN);
    let tree = munus_cli::tree_in(world_of(place, once))?;
    let line = ["send", "agent/bo", "--text", "status"].map(str::to_owned);
    let answered = munus_cli::answer(&tree, &line, &Settings::default(), &SystemClock)?;
    let output: Value = serde_json::from_str(&answered.output().line()?)?;
    Ok((output, answered.output().exit_class().number()))
}

/// An act at a server the client cannot trust with the token is refused `server_untrusted`, with
/// its cause and exit class 1, and the session keeps nothing of it, as nothing was sent.
///
/// Scenario: a session `ana` at `https://127.0.0.1:<port>`, a scripted TLS server whose
/// certificate an authority of the test's own signed, which would answer the act's receipt; then
/// a session `ana` at `http://192.0.2.1:7117`, an address of IPv4's documentation range, public
/// and routed nowhere. Each sends `munus send agent/bo --text status`.
///
/// Expected behavior:
/// - the first is refused `server_untrusted`, its cause `certificate`, exit class 1; the server
///   took one connection and heard no request;
/// - the second is refused so, its cause `in_clear`, exit class 1;
/// - each offers `munus describe server_untrusted` as what may follow, which says each cause's
///   move;
/// - neither session keeps an act.
#[test]
fn an_act_at_a_server_not_trusted_with_the_token_is_refused_server_untrusted() -> Result<(), Failed>
{
    let secured = Place::new("untrusted-certificate")?;
    let server = scripted::Scripted::secured(presenting()?, vec![scripted::Step::Receipt]);
    let in_clear = Place::new("untrusted-in-clear")?;

    let certificate = sent_to(&secured, &format!("https://{}", server.address()))?;
    let public = sent_to(&in_clear, "http://192.0.2.1:7117")?;

    for ((output, exit), cause) in [(&certificate, "certificate"), (&public, "in_clear")] {
        assert_eq!(output["error"]["reason"], "server_untrusted", "{output}");
        assert_eq!(output["error"]["details"]["cause"], cause, "{output}");
        assert_eq!(*exit, 1, "{output}");
        let next = &output["next_actions"][0]["command"];
        assert_eq!(next, "munus describe server_untrusted", "{output}");
    }
    assert_eq!((server.taken(), server.rest().len()), (1, 0));
    for place in [&secured, &in_clear] {
        let kept = place.kept(KEY)?.map(|session| session.unsure.len());
        assert!(matches!(kept, None | Some(0)), "{kept:?}");
    }
    Ok(())
}

/// `munus describe server_untrusted` gives the reason's entry: its words, its code, its one
/// detail and its page.
///
/// Scenario: in a place of its own, `munus describe server_untrusted`.
///
/// Expected behavior:
/// - it answers the reason `server_untrusted`, of the code `generic`, whose one detail is `cause`,
///   and whose page is at `https://w3id.org/munus/reasons/server_untrusted`.
#[test]
fn describe_gives_the_entry_of_server_untrusted() -> Result<(), Failed> {
    let place = Place::new("untrusted-describe")?;
    let tree = place.tree(&[])?;

    let described = answered(&tree, &["describe", "server_untrusted"])?;

    let reason = &described["result"]["reason"];
    assert_eq!(reason["name"], "server_untrusted", "{described}");
    assert_eq!(reason["code"], "generic", "{described}");
    let keys: Vec<&String> = (reason["details"].as_object().into_iter())
        .flat_map(serde_json::Map::keys)
        .collect();
    assert_eq!(keys, ["cause"], "{described}");
    assert_eq!(
        reason["page"], "https://w3id.org/munus/reasons/server_untrusted",
        "{described}"
    );
    Ok(())
}
