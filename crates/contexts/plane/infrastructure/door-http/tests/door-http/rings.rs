// SPDX-License-Identifier: Apache-2.0
//! Each reply and each failure of a door, the calls refused, and what a bell carries.

use std::path::PathBuf;
use std::time::Duration;

use door::{Door as _, Rang, Unrung};
use munus_door_http::{Caps, DoorHttp, Policy, digest};

use crate::door::{Authority, Scripted};
use crate::nobody::nobody;

/// A bell's bytes, as the wire spells one.
const BELL: &str =
    r#"{"hand":"h1","task":"t1","address":"review/c7","attempt":"1","counts_until":"1800000030"}"#;

/// A second, enough for a bell to a door on this machine.
const SECOND: Duration = Duration::from_secs(1);

/// Returns what `door` says to the bell at `url`, given `within`.
fn rung(door: &DoorHttp, url: &str, within: Duration) -> Rang {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(door.ring(url, BELL, within))
}

/// Returns the adapter that may call this machine's loopback address, its answers capped at
/// 1 KiB, each bell carrying the token in `token` where it names a file.
fn adapter(token: Option<PathBuf>) -> DoorHttp {
    let caps = Caps {
        largest: 1_024,
        ..Caps::STANDARD
    };
    let policy = Policy::read(&["127.0.0.1"]).unwrap();
    DoorHttp::new(policy, caps, token, &Authority::new().trust()).unwrap()
}

/// Returns a file in the tests' folder holding `token`, named for the test.
fn token_file(name: &str, token: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("door-http-{}-{name}", std::process::id()));
    std::fs::write(&path, token).unwrap();
    path
}

/// Each reply is the door's answer, and the bell carries its bytes, their digest, and the
/// workload's token as its file holds it.
///
/// Scenario: a token's file holding `tok-1` and a new line; doors that answer `200` with
/// `{"reply":"taken"}`, `{"reply":"refused"}` and `{"reply":"gone"}`, each rung once.
///
/// Expected behavior:
/// - each answer is the body the door gave;
/// - each door read a `POST` of its path, `content-type: application/json`, the bell's bytes,
///   a `content-digest` that is the SHA-256 of what it read, and `authorization: Bearer tok-1`.
#[test]
fn each_reply_is_the_door_s_answer_and_the_bell_carries_its_digest_and_the_token() {
    let token = token_file("token", "tok-1\n");
    let door = adapter(Some(token.clone()));
    let replies = ["taken", "refused", "gone"].map(|reply| format!(r#"{{"reply":"{reply}"}}"#));

    let heard: Vec<(Rang, Vec<crate::door::Bell>)> = (replies.iter())
        .map(|reply| {
            let scripted = Scripted::answering(Some(200), "", reply);
            (rung(&door, &scripted.url, SECOND), scripted.bells())
        })
        .collect();

    let _removed = std::fs::remove_file(token);
    for ((rang, bells), reply) in heard.iter().zip(&replies) {
        assert_eq!(rang, &Rang::Answered(reply.as_bytes().to_vec()));
        assert_eq!(bells.len(), 1);
        let bell = &bells[0];
        assert_eq!(bell.line, "POST /bell HTTP/1.1");
        assert_eq!(bell.body, BELL);
        assert_eq!(bell.headers["content-type"], "application/json");
        assert_eq!(bell.headers["content-digest"], digest(&bell.body));
        assert_eq!(bell.headers["authorization"], "Bearer tok-1");
    }
}

/// A bell carries the token its file holds when it rings, so a token the kubelet rotated reaches
/// the next bell, with no restart: the kubelet writes a projected token into a new folder and
/// swaps the folder's link, `..data`, which the token's file goes through, in one rename.
///
/// Scenario: a folder laid out as the kubelet lays out a projected token, `token` linked through
/// `..data` to a folder holding `tok-1`; one adapter rings a door that answers `taken`; then a new
/// folder holding `tok-2` is linked in by renaming a new `..data` over the old one, and the old
/// folder is removed; the same adapter rings again.
///
/// Expected behavior:
/// - the first bell carried `authorization: Bearer tok-1`, and the second `Bearer tok-2`;
/// - each was answered.
#[cfg(unix)]
#[test]
fn a_bell_carries_the_token_its_file_holds_when_it_rings_after_the_kubelet_rotates_it() {
    use std::os::unix::fs::symlink;

    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("door-http-{}-projected", std::process::id()));
    let _stale = std::fs::remove_dir_all(&folder);
    let written = |name: &str, token: &str| {
        std::fs::create_dir_all(folder.join(name)).unwrap();
        std::fs::write(folder.join(name).join("token"), token).unwrap();
    };
    written("..first", "tok-1");
    symlink("..first", folder.join("..data")).unwrap();
    symlink("..data/token", folder.join("token")).unwrap();
    let door = adapter(Some(folder.join("token")));
    let scripted = Scripted::answering(Some(200), "", r#"{"reply":"taken"}"#);

    let before = rung(&door, &scripted.url, SECOND);
    written("..second", "tok-2");
    symlink("..second", folder.join("..data_tmp")).unwrap();
    std::fs::rename(folder.join("..data_tmp"), folder.join("..data")).unwrap();
    std::fs::remove_dir_all(folder.join("..first")).unwrap();
    let after = rung(&door, &scripted.url, SECOND);

    let _removed = std::fs::remove_dir_all(&folder);
    let taken = Rang::Answered(br#"{"reply":"taken"}"#.to_vec());
    assert_eq!((before, after), (taken.clone(), taken));
    let carried: Vec<String> = (scripted.bells().iter())
        .map(|bell| bell.headers["authorization"].clone())
        .collect();
    assert_eq!(carried, ["Bearer tok-1", "Bearer tok-2"]);
}

/// A bell carries no token where the host names no file, and rings nothing where the file named
/// gives none.
///
/// Scenario: a door that answers `taken`; the adapter with no token's file, then with a file that
/// does not exist, then with one that holds only white space.
///
/// Expected behavior:
/// - with no file, the door answers, and the bell carried no `authorization`;
/// - with the missing file and the empty one, no credential is read, in words naming the file, and
///   the door read nothing more.
#[test]
fn a_bell_carries_no_token_where_none_is_named_and_rings_nothing_without_one() {
    let scripted = Scripted::answering(Some(200), "", r#"{"reply":"taken"}"#);
    let missing = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("door-http-no-such-token");
    let empty = token_file("empty", " \n");

    let without = rung(&adapter(None), &scripted.url, SECOND);
    let lost = rung(&adapter(Some(missing.clone())), &scripted.url, SECOND);
    let blank = rung(&adapter(Some(empty.clone())), &scripted.url, SECOND);

    let _removed = std::fs::remove_file(&empty);
    assert_eq!(without, Rang::Answered(br#"{"reply":"taken"}"#.to_vec()));
    assert_eq!(scripted.bells().len(), 1);
    assert!(!scripted.bells()[0].headers.contains_key("authorization"));
    assert_eq!(
        lost,
        Rang::Unanswered(Unrung::Credential(format!(
            "the token's file `{}` cannot be read",
            missing.display()
        )))
    );
    assert_eq!(
        blank,
        Rang::Unanswered(Unrung::Credential(format!(
            "the token's file `{}` holds no token",
            empty.display()
        )))
    );
}

/// Every failure of a door is no reply: another status, a redirect never followed, a refused
/// connection, an answer too slow and one too large.
///
/// Scenario: doors that answer `500`; `302` with a `Location` at a door that answers `taken`; that
/// hold the bell unanswered, rung within a fifth of a second; and that answer a body of 2 KiB
/// under a cap of 1 KiB; and a port where nothing listens, held for the test so that no other
/// socket is given it.
///
/// Expected behavior:
/// - the statuses 500 and 302, the latter's `Location` never rung;
/// - the held bell timed out; the large answer too large; the closed port unreached.
#[test]
fn every_failure_of_a_door_is_no_reply() {
    let door = adapter(None);
    let failed = Scripted::answering(Some(500), "", "");
    let target = Scripted::answering(Some(200), "", r#"{"reply":"taken"}"#);
    let redirect = Scripted::answering(Some(302), &format!("location: {}\r\n", target.url), "");
    let held = Scripted::answering(None, "", "");
    let large = Scripted::answering(Some(200), "", &"a".repeat(2_048));
    let nobody = nobody();
    let closed = format!("http://{}/bell", nobody.address());

    let rangs = [
        rung(&door, &failed.url, SECOND),
        rung(&door, &redirect.url, SECOND),
        rung(&door, &held.url, Duration::from_millis(200)),
        rung(&door, &large.url, SECOND),
        rung(&door, &closed, SECOND),
    ];

    assert_eq!(
        rangs,
        [
            Rang::Unanswered(Unrung::Status(500)),
            Rang::Unanswered(Unrung::Status(302)),
            Rang::Unanswered(Unrung::TimedOut),
            Rang::Unanswered(Unrung::TooLarge),
            Rang::Unanswered(Unrung::Unreached),
        ]
    );
    assert_eq!(target.bells().len(), 0);
}

/// A door at an address the policy refuses, or at a URL in neither `http` nor `https`, is never
/// rung.
///
/// Scenario: a door on this machine rung by an adapter whose policy allows nothing but the
/// public addresses; and the adapter that allows this machine ringing `10.0.0.1`, the metadata
/// service and an `ftp` URL.
///
/// Expected behavior:
/// - each is refused, in words naming the address or the scheme, and the door read nothing.
#[test]
fn a_door_the_policy_refuses_is_never_rung() {
    let scripted = Scripted::answering(Some(200), "", r#"{"reply":"taken"}"#);
    let public = DoorHttp::new(
        Policy::default(),
        Caps::STANDARD,
        None,
        &Authority::new().trust(),
    )
    .unwrap();
    let door = adapter(None);

    let rangs = [
        rung(&public, &scripted.url, SECOND),
        rung(&door, "http://10.0.0.1/bell", SECOND),
        rung(&door, "http://169.254.169.254/latest", SECOND),
        rung(&door, "ftp://door.example/bell", SECOND),
    ];

    let refused = |words: &str| Rang::Unanswered(Unrung::Refused(words.to_owned()));
    assert_eq!(
        rangs,
        [
            refused("the door's address 127.0.0.1 is not public, and the policy does not allow it"),
            refused("the door's address 10.0.0.1 is not public, and the policy does not allow it"),
            refused(
                "the door's address 169.254.169.254 is not public, and the policy does not allow it"
            ),
            refused("the door's URL is in `ftp`, and a bell is rung in `http` or `https` alone"),
        ]
    );
    assert_eq!(scripted.bells().len(), 0);
}

/// A door's URL is admitted unless no bell can ever be rung there: a scheme other than `http` and
/// `https`, a user, or a host written as an address the policy refuses; a name is admitted, to be
/// held to the policy at each bell.
///
/// Scenario: the adapter that may call this machine's loopback address, asked of
/// `ftp://door.example/bell`, `http://ana@door.example/bell`, `http://169.254.169.254/latest`,
/// `http://localhost:9/bell`, `http://127.0.0.1:9/bell` and `https://door.example/bell`.
///
/// Expected behavior:
/// - the first three are refused, in words naming the scheme, the user or the address;
/// - the last three are admitted.
#[test]
fn a_door_s_url_is_admitted_unless_no_bell_can_ever_be_rung_there() {
    let door = adapter(None);
    let urls = [
        "ftp://door.example/bell",
        "http://ana@door.example/bell",
        "http://169.254.169.254/latest",
        "http://localhost:9/bell",
        "http://127.0.0.1:9/bell",
        "https://door.example/bell",
    ];

    let admitted = urls.map(|url| door.admits(url));

    assert_eq!(
        admitted,
        [
            Err("the door's URL is in `ftp`, and a bell is rung in `http` or `https` alone".to_owned()),
            Err("the door's URL: a user or a password".to_owned()),
            Err(
                "the door's address 169.254.169.254 is not public, and the policy does not allow it"
                    .to_owned()
            ),
            Ok(()),
            Ok(()),
            Ok(()),
        ]
    );
}
