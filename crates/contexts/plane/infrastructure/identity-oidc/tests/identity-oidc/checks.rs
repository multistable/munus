// SPDX-License-Identifier: Apache-2.0
//! Each check a token is held to, against the fixture issuers of both shapes: the token each
//! issues names its principal under the issuer's prefix, and each token that fails a check is
//! refused naming that check, with nothing of the token kept.

use std::fmt::Write as _;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use identity::{Check, Unidentified};
use munus_identity_oidc::{LEEWAY, Oidc};
use serde_json::json;

use crate::fixture::{Adapter, CLUSTER, Fixture, START, Signer, principal, signed};

/// Returns the refusal naming `check`.
const fn refused(check: Check) -> Result<identity::Identified, Unidentified> {
    Err(Unidentified::Refused(check))
}

/// The token each issuer issues names its subject under the issuer's own prefix, whether the call
/// states that principal or none.
///
/// Scenario: an adapter over the platform's issuer and an EKS cluster's, asked with the platform's
/// token for `operator:7`, the cluster's for `system:serviceaccount:runtime:registrar`, and each
/// again stating its own principal in `munus-principal`.
///
/// Expected behavior:
/// - the first is `pl:operator:7`, the second `eks:system:serviceaccount:runtime:registrar`;
/// - each is the same where the call states it.
#[test]
fn each_issuer_s_token_names_its_subject_under_the_issuer_s_prefix() {
    let (platform, cluster) = (Fixture::platform(), Fixture::cluster());
    let adapter = Adapter::over(&[&platform, &cluster]);
    let operator = platform.token("operator:7");
    let workload = cluster.token("system:serviceaccount:runtime:registrar");

    assert_eq!(adapter.identify(&operator), Ok(principal("pl:operator:7")));
    assert_eq!(
        adapter.identify(&workload),
        Ok(principal("eks:system:serviceaccount:runtime:registrar"))
    );
    assert_eq!(
        adapter.presented(&[&format!("Bearer {operator}")], &["pl:operator:7"]),
        Ok(principal("pl:operator:7"))
    );
    assert_eq!(
        adapter.presented(
            &[&format!("bearer {workload}")],
            &["eks:system:serviceaccount:runtime:registrar"]
        ),
        Ok(principal("eks:system:serviceaccount:runtime:registrar"))
    );
}

/// Two issuers' subjects never name one principal, even where the two write the same `sub`.
///
/// Scenario: the platform's issuer and the cluster's each issue a token for `operator:7`.
///
/// Expected behavior:
/// - the first is `pl:operator:7`, the second `eks:operator:7`.
#[test]
fn two_issuers_subjects_never_name_one_principal() {
    let (platform, cluster) = (Fixture::platform(), Fixture::cluster());
    let adapter = Adapter::over(&[&platform, &cluster]);

    let named = [
        adapter.identify(&platform.token("operator:7")),
        adapter.identify(&cluster.token("operator:7")),
    ];

    assert_eq!(
        named,
        [
            Ok(principal("pl:operator:7")),
            Ok(principal("eks:operator:7"))
        ]
    );
}

/// A token whose header names another algorithm than RS256 and ES256 is refused `algorithm`
/// before any key is read: `none`, unsigned; HS256, keyed with the issuer's public key; RS384;
/// and none named.
///
/// Scenario: the platform's issuer; tokens of its claims whose headers name `none` with an empty
/// signature, `HS256` signed by HMAC under the bytes of its published key, `RS384` signed by the
/// cluster's key, and no `alg`; then a token of ES256's header signed by an RSA key the set
/// publishes under the same `kid`'s kind of slot.
///
/// Expected behavior:
/// - each of the first four is refused `algorithm`, and the key set is never read;
/// - a token whose `kid` names an RSA key while its header names ES256 is refused `algorithm`.
#[test]
fn a_token_of_another_algorithm_is_refused_before_any_key_is_read() {
    let (platform, cluster) = (Fixture::platform(), Fixture::cluster());
    let adapter = Adapter::over(&[&platform]);
    let part = |value: &serde_json::Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let claims = platform.claims("operator:7");
    let unsigned = format!(
        "{}.{}.",
        part(&json!({ "alg": "none", "kid": platform.kid })),
        part(&claims)
    );
    let hmac = {
        let key = aws_lc_rs::hmac::Key::new(
            aws_lc_rs::hmac::HMAC_SHA256,
            platform.signer.jwk(&platform.kid).to_string().as_bytes(),
        );
        let message = format!(
            "{}.{}",
            part(&json!({ "alg": "HS256", "kid": platform.kid })),
            part(&claims)
        );
        let tag = aws_lc_rs::hmac::sign(&key, message.as_bytes());
        format!("{message}.{}", URL_SAFE_NO_PAD.encode(tag.as_ref()))
    };
    let other = |header: serde_json::Value| signed(&cluster.signer, &header, &claims);

    for token in [
        unsigned,
        hmac,
        other(json!({ "alg": "RS384", "kid": platform.kid })),
        other(json!({ "kid": platform.kid })),
    ] {
        assert_eq!(adapter.identify(&token), refused(Check::Algorithm));
    }
    assert_eq!(platform.keys.reads(), 0);

    platform.keys.publish(&[
        cluster.signer.jwk("rsa-beside"),
        platform.signer.jwk(&platform.kid),
    ]);
    let crossed = signed(
        &cluster.signer,
        &json!({ "alg": "ES256", "kid": "rsa-beside" }),
        &claims,
    );
    assert_eq!(adapter.identify(&crossed), refused(Check::Algorithm));
}

/// A token for another audience is refused `audience`: `aud` names the audience exactly, as a
/// text or among a list; a token naming none is refused `claims`.
///
/// Scenario: the platform's issuer, which requires `munus-dev`, and its tokens whose `aud` is
/// `munus-prod`, `munus`, `munus-dev ` with a space, a list of `another-api` and `munus-prod`, a
/// list holding `munus-dev`, and none; then the cluster's, which requires `munus`, with a list of
/// `munus-dev`.
///
/// Expected behavior:
/// - `munus-prod`, `munus`, `munus-dev ` and the list without it are refused `audience`;
/// - the list holding `munus-dev` is taken;
/// - a token with no `aud` is refused `claims`;
/// - the cluster's token for `munus-dev` is refused `audience`.
#[test]
fn a_token_for_another_audience_is_refused() {
    let (platform, cluster) = (Fixture::platform(), Fixture::cluster());
    let adapter = Adapter::over(&[&platform, &cluster]);
    let aud = |aud: serde_json::Value| platform.changed("operator:7", |claims| claims["aud"] = aud);

    for other in [
        json!("munus-prod"),
        json!("munus"),
        json!("munus-dev "),
        json!(["another-api", "munus-prod"]),
    ] {
        assert_eq!(adapter.identify(&aud(other)), refused(Check::Audience));
    }
    assert_eq!(
        adapter.identify(&aud(json!(["another-api", "munus-dev"]))),
        Ok(principal("pl:operator:7"))
    );
    let unnamed = platform.changed("operator:7", |claims| {
        claims.as_object_mut().unwrap().remove("aud");
    });
    assert_eq!(adapter.identify(&unnamed), refused(Check::Claims));
    let elsewhere = cluster.changed("system:serviceaccount:runtime:registrar", |claims| {
        claims["aud"] = json!(["munus-dev"]);
    });
    assert_eq!(adapter.identify(&elsewhere), refused(Check::Audience));
}

/// A token out of its time is refused past the leeway: expired, not yet valid, or issued ahead of
/// the server's clock.
///
/// Scenario: the cluster's token, issued at the start for an hour and valid from it, read an hour
/// and the leeway on, and a second before; then the platform's token valid from five minutes on,
/// and one issued five minutes on, each read at the start.
///
/// Expected behavior:
/// - an hour and the leeway on, it is refused `expired`; a second before, it is taken;
/// - the token not yet valid is refused `early`;
/// - the token issued ahead is refused `issued`.
#[test]
fn a_token_out_of_its_time_is_refused_past_the_leeway() {
    let (platform, cluster) = (Fixture::platform(), Fixture::cluster());
    let adapter = Adapter::over(&[&platform, &cluster]);
    let workload = cluster.token("system:serviceaccount:runtime:registrar");

    adapter.at(3_600 + LEEWAY - 1);
    assert_eq!(
        adapter.identify(&workload),
        Ok(principal("eks:system:serviceaccount:runtime:registrar"))
    );
    adapter.at(3_600 + LEEWAY);
    assert_eq!(adapter.identify(&workload), refused(Check::Expired));

    adapter.at(0);
    let early = platform.changed("operator:7", |claims| claims["nbf"] = json!(START + 300));
    assert_eq!(adapter.identify(&early), refused(Check::Early));
    let ahead = platform.changed("operator:7", |claims| claims["iat"] = json!(START + 300));
    assert_eq!(adapter.identify(&ahead), refused(Check::Issued));
}

/// A token's identity says how long it still holds: to its expiry and the leeway, from the
/// server's clock, so that a call held open ends when a new one would be refused.
///
/// Scenario: the cluster's token, issued at the start for an hour, read at the start, ten minutes
/// on, and a second before it is refused.
///
/// Expected behavior:
/// - it holds an hour and the leeway, then fifty minutes and the leeway, then one second.
#[test]
fn a_token_s_identity_says_how_long_it_still_holds() {
    let cluster = Fixture::cluster();
    let adapter = Adapter::over(&[&cluster]);
    let workload = cluster.token("system:serviceaccount:runtime:registrar");

    let lasting = [0, 600, 3_600 + LEEWAY - 1].map(|at| {
        adapter.at(at);
        adapter.lasting(&workload)
    });

    let seconds = [3_600 + LEEWAY, 3_000 + LEEWAY, 1].map(|left| Some(Duration::from_secs(left)));
    assert_eq!(lasting, seconds);
}

/// A token whose claims lack what a token holds, or hold it in another type, is refused `claims`.
///
/// Scenario: the platform's tokens with no `exp`, no `iat`, an `exp` of 1.5 seconds past it, an
/// `exp` written as a text, an empty `sub`, no `sub`, an `aud` list holding a number, and an
/// `iss` that is a number.
///
/// Expected behavior:
/// - each is refused `claims`.
#[test]
fn a_token_whose_claims_are_not_a_token_s_is_refused() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let without = |claim: &'static str| {
        platform.changed("operator:7", move |claims| {
            claims.as_object_mut().unwrap().remove(claim);
        })
    };
    let with = |claim: &'static str, value: serde_json::Value| {
        platform.changed("operator:7", move |claims| claims[claim] = value)
    };

    for token in [
        without("exp"),
        without("iat"),
        with("exp", json!(1_800_003_600.5)),
        with("exp", json!("1800003600")),
        with("sub", json!("")),
        without("sub"),
        with("aud", json!(["munus-dev", 7])),
        with("iss", json!(7)),
    ] {
        assert_eq!(adapter.identify(&token), refused(Check::Claims));
    }
}

/// A token that names another issuer, no key or an unknown key, or carries another key's
/// signature, is refused naming that check.
///
/// Scenario: an adapter over the platform's issuer alone; the platform's token rewritten for the
/// cluster's `iss`, for `https://platform.example/auth ` with a space, and for `https://Platform.example/auth`; one with no
/// `kid`; one signed by another EC key under the issuer's `kid`; and the issuer's token with one
/// claim changed after it was signed.
///
/// Expected behavior:
/// - the three of other issuers are refused `issuer`;
/// - the one with no `kid` is refused `key`;
/// - the two whose signature is not the key's are refused `signature`.
#[test]
fn a_token_of_another_issuer_key_or_signature_is_refused() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let iss = |iss: &'static str| {
        platform.changed("operator:7", move |claims| claims["iss"] = json!(iss))
    };

    for other in [
        CLUSTER,
        "https://platform.example/auth ",
        "https://Platform.example/auth",
    ] {
        assert_eq!(
            adapter.identify(&iss(other)),
            refused(Check::Issuer),
            "{other}"
        );
    }
    let keyless = signed(
        &platform.signer,
        &json!({ "alg": "ES256", "typ": "JWT" }),
        &platform.claims("operator:7"),
    );
    assert_eq!(adapter.identify(&keyless), refused(Check::Key));
    let forged = signed(
        &Signer::ec(),
        &platform.header(),
        &platform.claims("operator:7"),
    );
    assert_eq!(adapter.identify(&forged), refused(Check::Signature));
    let token = platform.token("operator:7");
    let (signed_part, signature) = token.rsplit_once('.').unwrap();
    let (header, _) = signed_part.split_once('.').unwrap();
    let altered = format!(
        "{header}.{}.{signature}",
        URL_SAFE_NO_PAD.encode(platform.claims("operator:8").to_string())
    );
    assert_eq!(adapter.identify(&altered), refused(Check::Signature));
}

/// A call that carries no token of a JWS's form is refused `form`.
///
/// Scenario: the platform's issuer; calls that carry no `authorization`, a development token,
/// `Basic` with a token, a token of two parts, of four, one whose header is no JSON, one whose
/// claims are a list, one padded with `=`, one whose header names `crit`, and the issuer's token
/// twice in two headers.
///
/// Expected behavior:
/// - each is refused `form`.
#[test]
fn a_call_with_no_token_of_a_jws_s_form_is_refused() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let token = platform.token("operator:7");
    let part = |text: &str| URL_SAFE_NO_PAD.encode(text);
    let (header, rest) = token.split_once('.').unwrap();
    let bearer = |token: &str| format!("Bearer {token}");
    let critical = signed(
        &platform.signer,
        &json!({ "alg": "ES256", "kid": platform.kid, "crit": ["exp"] }),
        &platform.claims("operator:7"),
    );

    for authorization in [
        vec![],
        vec![bearer("dev_00112233445566778899aabbccddee")],
        vec![format!("Basic {token}")],
        vec![bearer(rest)],
        vec![bearer(&format!("{token}.{header}"))],
        vec![bearer(&format!("{}.{rest}", part("{")))],
        vec![bearer(&format!("{header}.{}.e30", part("[]")))],
        vec![bearer(&format!("{header}=.{rest}"))],
        vec![bearer(&critical)],
        vec![bearer(&token), bearer(&token)],
    ] {
        let given: Vec<&str> = authorization.iter().map(String::as_str).collect();
        assert_eq!(
            adapter.presented(&given, &[]),
            refused(Check::Form),
            "{given:?}"
        );
    }
}

/// A call that states another principal than its token's is refused `principal`: the token names
/// who calls, and a call never names another.
///
/// Scenario: the platform's token for `operator:7`, in calls stating `operator:7` without the
/// prefix, `pl:operator:8`, and `pl:operator:7` twice.
///
/// Expected behavior:
/// - each is refused `principal`.
#[test]
fn a_call_that_states_another_principal_than_its_token_s_is_refused() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let bearer = format!("Bearer {}", platform.token("operator:7"));

    for stated in [
        &["operator:7"][..],
        &["pl:operator:8"],
        &["pl:operator:7", "pl:operator:7"],
    ] {
        assert_eq!(
            adapter.presented(&[&bearer], stated),
            refused(Check::Principal),
            "{stated:?}"
        );
    }
}

/// No refusal and no `Debug` of the adapter holds a token or any part of one.
///
/// Scenario: the platform's issuer; its token refused for its audience, its time and its stated
/// principal, and a forged one; each refusal and the adapter written with `Debug`.
///
/// Expected behavior:
/// - none holds the token's header, claims or signature.
#[test]
fn no_refusal_and_no_debug_holds_a_token() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let tokens = [
        platform.changed("operator:7", |claims| claims["aud"] = json!("munus-prod")),
        platform.changed("operator:7", |claims| claims["exp"] = json!(START - 3_600)),
        signed(
            &Signer::ec(),
            &platform.header(),
            &platform.claims("operator:7"),
        ),
        platform.token("operator:7"),
    ];

    let mut said = format!("{:?}", adapter.oidc);
    for token in &tokens {
        let answered = adapter.presented(&[&format!("Bearer {token}")], &["pl:someone"]);
        let _written = write!(said, "{answered:?}");
    }

    for token in &tokens {
        for part in token.split('.') {
            assert!(!said.contains(part), "{said}");
        }
    }
}

/// A key counts for its own issuer alone: a token naming one issuer is never checked by another's
/// key, even one the adapter holds.
///
/// Scenario: an adapter over the platform's issuer and the cluster's; the cluster's token taken,
/// so its keys are held; then a token of the platform's claims whose header names the cluster's
/// key and RS256, signed by that key.
///
/// Expected behavior:
/// - the cluster's token names its principal;
/// - the crossed token is refused `key`: the platform's keys hold no such key.
#[test]
fn a_key_counts_for_its_own_issuer_alone() {
    let (platform, cluster) = (Fixture::platform(), Fixture::cluster());
    let adapter = Adapter::over(&[&platform, &cluster]);
    let crossed = signed(
        &cluster.signer,
        &json!({ "alg": "RS256", "kid": cluster.kid }),
        &platform.claims("operator:7"),
    );

    assert_eq!(
        adapter.identify(&cluster.token("system:serviceaccount:runtime:registrar")),
        Ok(principal("eks:system:serviceaccount:runtime:registrar"))
    );
    assert_eq!(adapter.identify(&crossed), refused(Check::Key));
}

/// The adapter refuses a prefix that the settings would, naming the issuer, so that no prefix
/// reads `<prefix>:<sub>` two ways.
///
/// Scenario: the platform's issuer given to a new adapter with each prefix: `PL`, `p:l`, none,
/// `-pl`, and 33 letters; then with `pl-2`.
///
/// Expected behavior:
/// - each of the first five is refused, the words naming `https://platform.example/auth` and its prefix;
/// - `pl-2` is taken.
#[test]
fn the_adapter_refuses_a_prefix_the_settings_refuse() {
    let platform = Fixture::platform();
    let made = |prefix: &str| {
        let mut issuer = platform.issuer.clone();
        issuer.prefix = prefix.to_owned();
        Oidc::new(vec![issuer], Box::new(|| START))
    };
    let long = "c".repeat(33);

    for prefix in ["PL", "p:l", "", "-pl", long.as_str()] {
        let Err(said) = made(prefix) else {
            panic!("{prefix}");
        };
        assert!(
            said.contains("`https://platform.example/auth`")
                && said.contains(&format!("`{prefix}`")),
            "{said}"
        );
    }
    assert!(made("pl-2").is_ok());
}
