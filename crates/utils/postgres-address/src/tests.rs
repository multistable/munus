// SPDX-License-Identifier: Apache-2.0
//! An address read one way: each key once, whatever its case and encoding; only the keys the store
//! reads; no password in any form; written again for the driver; and redacted for a person.

use super::{HIDDEN, Unread, read, redacted};

/// The head of the tests' addresses.
const AT: &str = "postgresql://munus@db.example:5432/munus";

/// Returns the password the tests plant, made by the run from words that are none, so that the
/// source writes no password.
fn planted() -> String {
    ["planted", "word"].join("-")
}

/// Returns the planted password with a `?`, a `#`, an `@` and a `/` in turn at its middle: a mark
/// that a password may hold as typed, and that may end a user's part where a reader looks for one.
fn marked() -> [String; 4] {
    ['?', '#', '@', '/'].map(halved)
}

/// Returns the planted password's two halves with `mark` between them.
fn halved(mark: char) -> String {
    ["planted", "word"].join(&mark.to_string())
}

/// A key given twice is refused, in the query or in the head and the query, whatever its case or
/// encoding, and in the form `key=value` too.
///
/// Scenario: `sslmode` given as `verify-full` then `disable`; the second written `SSLMODE`, and
/// `ssl%6Dode`; `postgres://` alike; the user, the database, the host and the port given in the
/// head and again in the query; and `sslmode=require SSLMODE=disable`.
///
/// Expected behavior:
/// - each is refused as `Twice`, naming the key in lower case.
#[test]
fn a_key_given_twice_is_refused_whatever_its_case_or_encoding() {
    let twice = [
        (
            format!("{AT}?sslmode=verify-full&sslmode=disable"),
            "sslmode",
        ),
        (
            format!("{AT}?sslmode=verify-full&SSLMODE=disable"),
            "sslmode",
        ),
        (
            format!("{AT}?sslmode=verify-full&ssl%6Dode=disable"),
            "sslmode",
        ),
        (
            "postgres://munus@db/munus?sslmode=verify-full&sslmode=disable".to_owned(),
            "sslmode",
        ),
        (format!("{AT}?user=other"), "user"),
        (format!("{AT}?dbname=other"), "dbname"),
        (format!("{AT}?host=other"), "host"),
        (format!("{AT}?port=5433"), "port"),
        ("sslmode=require SSLMODE=disable".to_owned(), "sslmode"),
    ];

    let read: Vec<Result<(), Unread>> =
        twice.iter().map(|(text, _)| read(text).map(drop)).collect();

    let expected: Vec<Result<(), Unread>> = (twice.iter())
        .map(|(_, key)| Err(Unread::Twice((*key).to_owned())))
        .collect();
    assert_eq!(read, expected);
}

/// A password is refused in every form an address can hold one, and a refusal names no piece of
/// it.
///
/// Scenario: a password in the user's part, an empty one there, the key `password`, written
/// `PASSWORD` and `pass%77ord`, and `password=` in the form `key=value`; then a password in the
/// user's part that holds a `?`, a `#`, an `@` and a `/` in turn, each of which the driver reads
/// as the password's, since it takes the user's part to the first `@`; a host and port with no
/// user before a database whose name holds an `@`, of which the driver reads the port and what
/// follows as a password; the planted password's halves on either side of an `&` as the key
/// `password`'s value; and so as the key `sslpassword`'s.
///
/// Expected behavior:
/// - each but the last is refused as `Password`, the marked ones, the database's and the `&` too,
///   never as a malformed part or a key that names a piece of the password;
/// - the last is refused naming `sslpassword`, a key the store does not read, never the part after
///   the `&`.
#[test]
fn a_password_is_refused_in_every_form() {
    let secret = planted();
    let mut given = vec![
        format!("postgresql://munus:{secret}@db/munus"),
        "postgresql://munus:@db/munus".to_owned(),
        format!("{AT}?password={secret}"),
        format!("{AT}?PASSWORD={secret}"),
        format!("{AT}?pass%77ord={secret}"),
        format!("host=db user=munus password={secret}"),
    ];
    given.extend(marked().map(|secret| format!("postgresql://munus:{secret}@db/munus")));
    given.push("postgresql://db:5432/mu@nus".to_owned());
    given.push(format!("{AT}?password={}", halved('&')));

    let ssl = read(&format!("{AT}?sslpassword={}", halved('&'))).map(drop);
    let read: Vec<Result<(), Unread>> = given.iter().map(|text| read(text).map(drop)).collect();

    assert_eq!(read, vec![Err(Unread::Password); 12]);
    assert_eq!(ssl, Err(Unread::Unknown("sslpassword".to_owned())));
}

/// An address that holds no password is read, though an `@` stands in its query, in its
/// database's name or in its bundle's path: the store hands the driver its head as given and its
/// query encoded, an `@` there as `%40`, so no password is read from it.
///
/// Scenario: a host and port with no user before a query whose `user` holds an `@`; an IPv6
/// host and port before a query whose `application_name` holds one; the user `munus` before the
/// database `mu@nus`; `application_name=me@corp` after a user; a bundle at `/etc/a@b.pem` beside
/// `sslmode=verify-full`; and a user written with `%3A`, which the driver decodes as its name.
///
/// Expected behavior:
/// - each is read, the first naming the user `me@corp` and the second the application `a@b`.
#[test]
fn an_address_that_holds_no_password_is_read_though_an_at_stands_in_it() {
    let (user, application) = (
        "postgresql://db:5432/munus?user=me@corp",
        "postgresql://[::1]:5432/munus?application_name=a@b",
    );
    let given = [
        user.to_owned(),
        application.to_owned(),
        "postgresql://munus@db/mu@nus".to_owned(),
        format!("{AT}?application_name=me@corp"),
        format!("{AT}?sslmode=verify-full&sslrootcert=/etc/a@b.pem"),
        format!("postgresql://mu{}nus@db/munus", "%3A"),
    ];

    let named = (
        read(user).map(|address| address.get("user").map(str::to_owned)),
        read(application).map(|address| address.get("application_name").map(str::to_owned)),
    );
    let read: Vec<Result<(), Unread>> = given.iter().map(|text| read(text).map(drop)).collect();

    assert_eq!(read, vec![Ok(()); 6]);
    assert_eq!(
        named,
        (Ok(Some("me@corp".to_owned())), Ok(Some("a@b".to_owned())))
    );
}

/// A key the store does not read is refused naming it, and a part that does not read as malformed,
/// naming its key and never its value.
///
/// Scenario: the keys `sslcert` and `Foo`; the part `sslmode`, with no `=`; the key `%FF`, which
/// does not decode as UTF-8; the value `%FF` of `application_name`; an empty address; and a quote
/// not closed in the form `key=value`.
///
/// Expected behavior:
/// - the first two are `Unknown`, naming `sslcert` and `foo`;
/// - each other is `Malformed`, the three of the query naming `sslmode`, `%FF` and
///   `application_name` in turn.
#[test]
fn a_key_the_store_does_not_read_is_named_and_a_malformed_part_refused() {
    let unknown = [
        read(&format!("{AT}?sslcert=client.pem")).map(drop),
        read(&format!("{AT}?Foo=1")).map(drop),
    ];
    let named = [
        (read(&format!("{AT}?sslmode")), "`sslmode`"),
        (read(&format!("{AT}?%FF=1")), "`%FF`"),
        (
            read(&format!("{AT}?application_name=%FF")),
            "`application_name`",
        ),
    ];
    let malformed = [read(""), read("host='db")];

    assert_eq!(
        unknown,
        [
            Err(Unread::Unknown("sslcert".to_owned())),
            Err(Unread::Unknown("foo".to_owned()))
        ]
    );
    for (refused, key) in named {
        assert!(
            matches!(&refused, Err(Unread::Malformed(why)) if why.contains(key)),
            "{refused:?}"
        );
    }
    for refused in malformed {
        assert!(matches!(refused, Err(Unread::Malformed(_))), "{refused:?}");
    }
}

/// An address read is written again for the driver without the keys its reader keeps, each key in
/// lower case and each value encoded again; in the form `key=value`, each value quoted.
///
/// Scenario: the URI with `SSLMODE=verify-full`, a bundle's path encoded, and an application's
/// name holding a space; then `host=db user=munus application_name='a b' sslmode=disable`.
///
/// Expected behavior:
/// - the URI's `sslmode` reads `verify-full` and its bundle `/etc/my ca.pem`; written without them,
///   it keeps its head and `application_name=a%20b`;
/// - the pairs are no URI, and written without `sslmode` are each quoted.
#[test]
fn an_address_read_is_written_again_for_the_driver() {
    let uri = read(&format!(
        "{AT}?SSLMODE=verify-full&sslrootcert=%2Fetc%2Fmy%20ca.pem&application_name=a%20b"
    ))
    .unwrap();
    let pairs = read("host=db user=munus application_name='a b' sslmode=disable").unwrap();

    assert_eq!(uri.get("sslmode"), Some("verify-full"));
    assert_eq!(uri.get("sslrootcert"), Some("/etc/my ca.pem"));
    assert_eq!(
        uri.written(&["sslmode", "sslrootcert"]),
        format!("{AT}?application_name=a%20b")
    );
    assert!(uri.is_uri() && !pairs.is_uri());
    assert_eq!(
        pairs.written(&["sslmode"]),
        "host='db' user='munus' application_name='a b'"
    );
}

/// A password that holds a mark that may end a user's part, or one that holds an `&` in a query,
/// is never printed, in part or whole: an address whose user's part cannot be told with certainty
/// is said by its scheme alone, as `munus-cli` says a URL a person typed, and a query is hidden
/// from a password's key to its end.
///
/// Scenario: the planted password with a `?`, a `#`, an `@` and a `/` at its middle, each in the
/// user's part of an address; one under `postgres://` with a `/`; and the planted password's halves
/// on either side of an `&` as the value of `password`, and of `sslpassword` before another key.
///
/// Expected behavior:
/// - the `?`, the `#` and the `/` give `postgresql://(hidden)`, where an `@` follows a `?` or a
///   `#`, or a `/` stands before the last `@`, and the `postgres://` one `postgres://(hidden)`;
/// - the `@` gives the address with its password `(hidden)`, the last `@` ending the user's part;
/// - each `&` gives the address to its password's key, then `(hidden)` for all that follows;
/// - no piece of the password is printed.
#[test]
fn a_password_that_holds_a_mark_is_never_printed_in_part() {
    let [question, hash, at, slash] = marked();
    let said = [
        redacted(&format!("postgresql://munus:{question}@db/munus")),
        redacted(&format!("postgresql://munus:{hash}@db/munus")),
        redacted(&format!("postgresql://munus:{at}@db/munus")),
        redacted(&format!("postgresql://munus:{slash}@db/munus")),
        redacted(&format!("postgres://munus:{slash}@db/munus")),
        redacted(&format!("{AT}?password={}", halved('&'))),
        redacted(&format!("{AT}?sslpassword={}&x=1", halved('&'))),
    ];

    assert_eq!(
        said,
        [
            format!("postgresql://{HIDDEN}"),
            format!("postgresql://{HIDDEN}"),
            format!("postgresql://munus:{HIDDEN}@db/munus"),
            format!("postgresql://{HIDDEN}"),
            format!("postgres://{HIDDEN}"),
            format!("{AT}?password={HIDDEN}"),
            format!("{AT}?sslpassword={HIDDEN}"),
        ]
    );
    let pieces = |said: &str| {
        let said = said.replace("password", "");
        said.contains("planted") || said.contains("word")
    };
    assert!(!said.iter().any(|said| pieces(said)), "{said:?}");
}

/// An address that reads is shown as it was written, since it holds no password then, though an
/// `@` stands in its query, its database's name or its bundle's path; but by its scheme alone
/// where a `:` before its first `?` and an `@` after it leave its user's part in doubt, a password
/// with a `?` then reading as a host, a port and a query.
///
/// Scenario: `application_name=me@corp` after a user; the database `mu@nus`; a bundle at
/// `/etc/a@b.pem`; then a host and port with no user before a query whose `user` holds an `@`, and
/// the planted password's halves on either side of `?user=` and before `@db`.
///
/// Expected behavior:
/// - the first three are given as they were written;
/// - the last two are `postgresql://(hidden)`, though each reads, and no piece of the password is
///   printed.
#[test]
fn an_address_that_reads_is_shown_as_it_was_written() {
    let written = [
        format!("{AT}?application_name=me@corp"),
        "postgresql://munus@db/mu@nus".to_owned(),
        format!("{AT}?sslmode=verify-full&sslrootcert=/etc/a@b.pem"),
    ];
    let doubted = [
        "postgresql://db:5432/munus?user=me@corp".to_owned(),
        format!(
            "postgresql://munus:{}@db/munus",
            halved('?').replace('?', "?user=")
        ),
    ];

    let said: Vec<String> = written
        .iter()
        .chain(&doubted)
        .map(|text| redacted(text))
        .collect();

    let mut expected = written.to_vec();
    expected.extend([
        format!("postgresql://{HIDDEN}"),
        format!("postgresql://{HIDDEN}"),
    ]);
    assert_eq!(said, expected);
    assert!(doubted.iter().all(|text| read(text).is_ok()), "{doubted:?}");
}

/// Every credential is redacted from what a person reads, whether or not the address reads.
///
/// Scenario: a password in the user's part; the key `PassWord` beside another; `pass%77ord`; the
/// form `key=value`; the key of a client's key's password, `SSLpassword`, in both forms; an address
/// with no password; and a text that is no address but names a password.
///
/// Expected behavior:
/// - each password is `(hidden)`, the rest of each address as it was but for a query after a
///   password's key, which is hidden with it;
/// - the address with none is as it was; the text that is no address is `(hidden)` whole.
#[test]
fn every_credential_is_redacted_whether_or_not_the_address_reads() {
    let secret = planted();
    let said = [
        redacted(&format!("postgresql://munus:{secret}@db/munus")),
        redacted(&format!("{AT}?PassWord={secret}&application_name=x")),
        redacted(&format!("{AT}?pass%77ord={secret}")),
        redacted(&format!("host=db password='{secret}'")),
        redacted(&format!("{AT}?SSLpassword={secret}")),
        redacted(&format!("host=db sslpassword={secret}")),
        redacted(AT),
        redacted(&format!("not an address, password {secret}")),
    ];

    assert_eq!(
        said,
        [
            format!("postgresql://munus:{HIDDEN}@db/munus"),
            format!("{AT}?PassWord={HIDDEN}"),
            format!("{AT}?pass%77ord={HIDDEN}"),
            format!("host=db password={HIDDEN}"),
            format!("{AT}?SSLpassword={HIDDEN}"),
            format!("host=db sslpassword={HIDDEN}"),
            AT.to_owned(),
            HIDDEN.to_owned(),
        ]
    );
    assert!(said.iter().all(|said| !said.contains(&secret)));
}
