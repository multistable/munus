// SPDX-License-Identifier: Apache-2.0
//! The digests the kernel compares, an act's and its content's here, a selection's in `selection` and a plan's in `plan`, and the hashed form each is taken of, against the known answers that every language reproduces; and in `restore` the command's digest of a restore plan, against answers computed apart from this crate.

use munus_wire::{
    Act, ActName, ActOutcome, Author, Capacity, Content, Digest, Entry, Error, MadeAs, Natural,
    Open, Receipt, Text,
};
use serde::Deserialize;
use serde_json::{Value, json};

mod plan;
mod restore;
mod selection;

const DIGESTS: &str = include_str!("../../fixtures/digests.json");

/// The known answers: RFC 8785's own samples, and acts with their hashed form and digests; the
/// selections' are read in `selection`.
#[derive(Deserialize)]
struct Answers {
    numbers: Vec<NumberAnswer>,
    values: Vec<ValueAnswer>,
    acts: Vec<ActAnswer>,
}

/// A double, by the bits of RFC 8785's Appendix B, and how its hashed form writes it, or none where JSON holds no such number.
#[derive(Deserialize)]
struct NumberAnswer {
    bits: String,
    hashed: Option<String>,
}

/// A JSON text of RFC 8785's section 3.2, and its hashed form.
#[derive(Deserialize)]
struct ValueAnswer {
    example: String,
    hashed: String,
}

/// An act's line, its hashed form, its digest and its content's digest.
#[derive(Deserialize)]
struct ActAnswer {
    act: String,
    hashed: String,
    digest: String,
    content_digest: Option<String>,
}

/// Returns the known answers, or why they are not read.
fn answers() -> Result<Answers, serde_json::Error> {
    serde_json::from_str(DIGESTS)
}

/// Returns an act of `send` with the id `a1`, made as `agent/bo`, that states `agent/cy` and holds `content`, or why one of its texts is not one.
fn send(content: Value) -> Result<Act, Error> {
    let made_as = MadeAs::Seat(Text::new("agent/bo")?);
    let mut act = Act::new(Text::new("a1")?, ActName::Send, made_as);
    act.declared = vec![json!("agent/cy")];
    act.content = Some(Content::new(content));
    Ok(act)
}

/// Every number of RFC 8785's Appendix B is written in the hashed form as the RFC writes it.
///
/// Scenario: the 26 doubles of the RFC's table of number samples, by their
/// bits, each held as a content: zero and minus zero, the least and the
/// largest of each sign, 2^53 and 2^68, the edges where the form turns to an
/// exponent, and a value rounded to even; two of them, not a number and
/// infinity, which JSON cannot hold.
///
/// Expected behavior:
/// - the table holds 26 samples;
/// - each of the 24 that JSON holds is written as the RFC writes it, under the
///   key `content`;
/// - not a number and infinity cannot be held as a JSON number at all.
#[test]
fn every_number_of_the_rfc_s_samples_is_written_as_the_rfc_writes_it() {
    let numbers = answers().unwrap().numbers;
    assert_eq!(numbers.len(), 26);
    for NumberAnswer { bits, hashed } in numbers {
        let double = f64::from_bits(u64::from_str_radix(&bits, 16).unwrap());
        let number = serde_json::Number::from_f64(double);
        match hashed {
            Some(hashed) => {
                let content = Content::new(Value::Number(number.unwrap()));
                assert_eq!(
                    content.hashed(),
                    Ok(format!("{{\"content\":{hashed}}}")),
                    "{bits}"
                );
            }
            None => assert!(number.is_none(), "{bits}"),
        }
    }
}

/// RFC 8785's samples of escaping and of the order of keys are written in the hashed form as the RFC writes them.
///
/// Scenario: the RFC's sample of section 3.2.2, whose numbers are spelt
/// loosely and whose string holds escapes of every kind, and its sample of
/// section 3.2.3, whose keys are a carriage return, a digit, a C1 control, a
/// Latin letter, the euro sign, an emoji and a Hebrew letter; each read, then
/// held as a content.
///
/// Expected behavior:
/// - each is written as the RFC writes it, under the key `content`: the
///   numbers as ECMAScript writes them, the string escaped as little as JSON
///   allows, and the keys in the order of their UTF-16 code units.
#[test]
fn the_rfc_s_samples_of_escaping_and_of_the_order_of_keys_are_written_as_it_writes_them() {
    for ValueAnswer { example, hashed } in answers().unwrap().values {
        let value: Value = serde_json::from_str(&example).unwrap();
        assert_eq!(
            Content::new(value).hashed(),
            Ok(format!("{{\"content\":{hashed}}}")),
            "{example}"
        );
    }
}

/// Every act of the known answers has the hashed form and the digests that every language reproduces.
///
/// Scenario: eight acts, computed apart from this crate: an `attend` that
/// states nothing; a `send` with content, and the same `send` under another
/// id; a `send` in a capacity, at a generation, whose content nests an object
/// in a list; two `send`s whose content holds the same keys, outside ASCII
/// among them, in two orders; each made as a seat; a `rule` made as the
/// scope's owner; and the first `attend`, made under a hold.
///
/// Expected behavior:
/// - the answers hold eight acts;
/// - each act is read, and its hashed form, its digest and its content's
///   digest, or none, are the ones stated;
/// - the `send` under another id has the first `send`'s digest;
/// - the two acts whose content differs only in its order of keys have one
///   digest;
/// - the `attend` under a hold has the digest of the one under none.
#[test]
fn every_act_of_the_known_answers_has_the_hashed_form_and_the_digests_stated() {
    let acts = answers().unwrap().acts;
    assert_eq!(acts.len(), 8);
    let mut digests = Vec::new();
    for answer in &acts {
        let act: Act = serde_json::from_str(&answer.act).unwrap();
        assert_eq!(act.hashed(), Ok(answer.hashed.clone()), "{}", answer.act);
        let digest = act.digest().unwrap();
        assert_eq!(digest.as_str(), answer.digest, "{}", answer.act);
        let content_digest = act
            .content
            .as_ref()
            .map(|content| content.digest().unwrap());
        assert_eq!(
            content_digest.as_ref().map(Digest::as_str),
            answer.content_digest.as_deref(),
            "{}",
            answer.act
        );
        digests.push(digest);
    }
    assert_eq!(digests[1], digests[3]);
    assert_eq!(digests[4], digests[5]);
    assert_eq!(digests[0], digests[7]);
}

/// An act's digest covers every field but its id, and its content by the content's digest.
///
/// Scenario: a `send` made as `agent/bo`, stating `agent/cy`, with a content;
/// beside it, the same act under another id, and the same act with one other
/// field changed: its word, what it is made as, another seat or the scope's
/// owner, a capacity named, a generation read, what it states, and its content
/// (§8.1, step 2; §9, clause 3).
///
/// Expected behavior:
/// - under another id, the digest is the same;
/// - with any other field changed, the digest differs from the first and from
///   every other;
/// - the act's hashed form holds its content's digest, and not its content.
#[test]
fn an_act_s_digest_covers_every_field_but_its_id() {
    let first = send(json!({ "price": "4000" })).unwrap();
    let mut retry = first.clone();
    retry.id = Text::new("a1-retry").unwrap();
    assert_eq!(retry.digest(), first.digest());
    let changes: [fn(&mut Act); 7] = [
        |act| act.act = Open::Known(ActName::Ask),
        |act| act.made_as = MadeAs::Seat(Text::new("agent/ana").unwrap()),
        |act| act.made_as = MadeAs::Owner,
        |act| act.capacity = Some(Capacity::Seat(Text::new("lock/r").unwrap())),
        |act| act.generation = Some(Natural::from(2)),
        |act| act.declared.push(json!(["deadline", "60"])),
        |act| act.content = Some(Content::new(json!({ "price": "50000" }))),
    ];
    let mut digests = vec![first.digest().unwrap()];
    for change in changes {
        let mut other = first.clone();
        change(&mut other);
        let digest = other.digest().unwrap();
        assert!(!digests.contains(&digest), "{other:?}");
        digests.push(digest);
    }
    let hashed = first.hashed().unwrap();
    let content_digest = first.content.as_ref().unwrap().digest().unwrap();
    assert!(hashed.contains(content_digest.as_str()), "{hashed}");
    assert!(!hashed.contains("4000"), "{hashed}");
}

/// An act and a content that hold the same JSON never share a digest.
///
/// Scenario: an act, and a content whose value is the act's hashed parts,
/// every field of the act but its id, as JSON; each wrapped, when hashed, in
/// an object of one key that names what it is.
///
/// Expected behavior:
/// - the content's hashed form is the act's with the key `content` in place of
///   `act`;
/// - their digests differ.
#[test]
fn an_act_and_a_content_that_hold_the_same_json_never_share_a_digest() {
    let act = Act::new(
        Text::new("a1").unwrap(),
        ActName::Attend,
        MadeAs::Seat(Text::new("agent/bo").unwrap()),
    );
    let parts = json!({ "act": "attend", "as": { "seat": "agent/bo" }, "declared": [] });
    let content = Content::new(parts);
    assert_eq!(
        content.hashed().unwrap().replacen("content", "act", 1),
        act.hashed().unwrap()
    );
    assert_ne!(
        content.digest().unwrap().as_str(),
        act.digest().unwrap().as_str()
    );
}

/// A value that holds a whole number past ±9007199254740991 has no digest.
///
/// Scenario: an act whose content holds 9007199254740992, one that states
/// -9007199254740992, acts whose content holds the largest whole number of
/// 64 bits, 10^19 or the least of 64 bits, past what a signed whole number of
/// 64 bits holds or at its end, and one whose content holds 9007199254740991
/// and -9007199254740991, the largest a double holds with every whole number
/// below it; each made in code, where no reader refuses it.
///
/// Expected behavior:
/// - the first two have no digest, nor do their content or their entry or
///   receipt: each meets `Error::NotHashable`;
/// - those at the ends of 64 bits, and 10^19, have no digest, nor does their
///   content;
/// - the last has one.
#[test]
fn a_value_past_the_whole_numbers_of_a_double_has_no_digest() {
    let past = send(json!({ "count": 9_007_199_254_740_992_u64 })).unwrap();
    assert_eq!(past.digest(), Err(Error::NotHashable));
    assert_eq!(
        past.content.as_ref().unwrap().digest(),
        Err(Error::NotHashable)
    );
    assert_eq!(Receipt::new(&past), Err(Error::NotHashable));
    let mut below = send(json!(null)).unwrap();
    below.declared.push(json!(-9_007_199_254_740_992_i64));
    assert_eq!(below.digest(), Err(Error::NotHashable));
    let author = Author::Plane;
    let entry = Entry::new(
        &below,
        author,
        Natural::from(1),
        Natural::from(1),
        Natural::from(0),
        ActOutcome::Admitted,
    );
    assert_eq!(entry, Err(Error::NotHashable));
    for whole in [
        json!(u64::MAX),
        json!(10_000_000_000_000_000_000_u64),
        json!(i64::MIN),
    ] {
        let past = send(json!({ "count": whole })).unwrap();
        assert_eq!(past.digest(), Err(Error::NotHashable), "{whole}");
        assert_eq!(
            past.content.as_ref().unwrap().digest(),
            Err(Error::NotHashable),
            "{whole}"
        );
    }
    let within = send(json!([
        9_007_199_254_740_991_u64,
        -9_007_199_254_740_991_i64
    ]))
    .unwrap();
    assert!(within.digest().is_ok());
}

/// A whole number past 64 bits is read as the nearest double, and has that double's digest.
///
/// Scenario: acts read by the wire's reader whose content holds
/// 18446744073709551616 or 18446744073709551617, past the largest whole
/// number of 64 bits and held by one double; one whose content holds
/// -9223372036854775809, below the least; and one whose content holds
/// 18446744073709551615, the largest.
///
/// Expected behavior:
/// - the first two are read, each content the double 2^64, written
///   `18446744073709552000` in its hashed form, so the two acts have one
///   digest;
/// - the third is read, its content written `-9223372036854776000`;
/// - the last is refused, as a whole number of 64 bits past the limit.
#[test]
fn a_whole_number_past_64_bits_is_read_as_the_nearest_double_with_its_digest() {
    let read = |number: &str| {
        serde_json::from_str::<Act>(&format!(
            r#"{{"id":"a1","act":"send","as":{{"seat":"agent/bo"}},"declared":["agent/cy"],"content":{number}}}"#
        ))
    };
    let first = read("18446744073709551616").unwrap();
    let second = read("18446744073709551617").unwrap();
    let content = first.content.as_ref().unwrap();
    assert_eq!(content.value(), &json!(2_f64.powi(64)));
    assert_eq!(
        content.hashed(),
        Ok(r#"{"content":18446744073709552000}"#.to_owned())
    );
    assert_eq!(first.digest().unwrap(), second.digest().unwrap());
    let below = read("-9223372036854775809").unwrap();
    assert_eq!(
        below.content.as_ref().unwrap().hashed(),
        Ok(r#"{"content":-9223372036854776000}"#.to_owned())
    );
    let refused = read("18446744073709551615").unwrap_err().to_string();
    assert!(
        refused.starts_with(
            "the number `18446744073709551615` is a whole number past ±9007199254740991"
        ),
        "{refused}"
    );
}

/// An entry and a receipt of an act carry the act's id, its digest and its content's digest.
///
/// Scenario: a `send` with a content, recorded as an entry by a principal at
/// generation 1, revision 4 and time 30, admitted; and the receipt of the same
/// act (§1.1, §13).
///
/// Expected behavior:
/// - the entry carries the act's word, what it stated, its id, its digest and
///   its content's digest, the place given, the outcome `admitted`, no time due
///   and no fact;
/// - the receipt carries the act's id and digest, no outcome, nothing opened
///   and no wake.
#[test]
fn an_entry_and_a_receipt_of_an_act_carry_its_id_and_its_digests() {
    let act = send(json!("A quote, please.")).unwrap();
    let author = Author::Party {
        principal: Text::new("bo").unwrap(),
        seat: Text::new("agent/bo").unwrap(),
        capacity: None,
    };
    let entry = Entry::new(
        &act,
        author,
        Natural::from(1),
        Natural::from(4),
        Natural::from(30),
        ActOutcome::Admitted,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&entry).unwrap(),
        json!({
            "generation": "1", "revision": "4", "time": "30",
            "author": { "party": { "principal": "bo", "seat": "agent/bo" } },
            "act": "send", "declared": ["agent/cy"], "id": "a1",
            "digest": act.digest().unwrap().as_str(),
            "content_digest": act.content.as_ref().unwrap().digest().unwrap().as_str(),
            "outcome": "admitted", "effects": []
        })
    );
    let receipt = Receipt::new(&act).unwrap();
    assert_eq!(
        serde_json::to_value(&receipt).unwrap(),
        json!({ "id": "a1", "digest": act.digest().unwrap().as_str(), "opened": [] })
    );
}

/// A digest is `sha256:` and 64 lower-case hexadecimal digits, and nothing else.
///
/// Scenario: a digest of 64 zeros and one of the hexadecimal digits in lower
/// case; and texts that are not: no prefix, another algorithm's prefix, a
/// capital digit, 63 and 65 digits, a letter past `f`, and a newline at the
/// end; each made, and read as an act's digest.
///
/// Expected behavior:
/// - each digest is made and read as it is;
/// - each of the others is refused when made, as `Error::NotADigest`, and when
///   read.
#[test]
fn a_digest_is_sha256_and_64_lower_case_hexadecimal_digits() {
    let zeros = format!("sha256:{}", "0".repeat(64));
    let digits = format!("sha256:{}", "0123456789abcdef".repeat(4));
    for text in [&zeros, &digits] {
        assert_eq!(Digest::<Act>::new(text).unwrap().as_str(), text);
        let read: Digest<Act> = serde_json::from_value(json!(text)).unwrap();
        assert_eq!(read.as_str(), text);
    }
    for text in [
        "0".repeat(64),
        format!("sha1:{}", "0".repeat(64)),
        format!("sha256:{}A", "0".repeat(63)),
        format!("sha256:{}", "0".repeat(63)),
        format!("sha256:{}", "0".repeat(65)),
        format!("sha256:{}g", "0".repeat(63)),
        format!("{zeros}\n"),
    ] {
        assert_eq!(Digest::<Act>::new(&text), Err(Error::NotADigest), "{text}");
        assert!(
            serde_json::from_value::<Digest<Act>>(json!(text)).is_err(),
            "{text}"
        );
    }
}
