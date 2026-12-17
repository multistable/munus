// SPDX-License-Identifier: Apache-2.0
//! What a message says, between munus's content and the agent's parts, as the edge reads them: a
//! text is one part of text; an object of the key `parts` is those parts; any other value is one
//! part of data. A part's `url` is carried as it came and never fetched; the tasks a sender's
//! message refers to and its own context are never passed on. And the opaque id a munus message
//! is sent to the agent under.

use std::fmt::Write as _;

use a2a::{Message, Part, PartContent, Role};
use serde_json::{Value, json};

/// Returns the parts that `content`, a munus message's, says; one empty part of text where it
/// says nothing, since an agent's message holds one part at least.
pub(crate) fn parts(content: Option<&Value>) -> Vec<Part> {
    match content {
        None => vec![Part::text("")],
        Some(Value::String(text)) => vec![Part::text(text.as_str())],
        Some(value) => (value.get("parts").cloned())
            .and_then(|parts| serde_json::from_value::<Vec<Part>>(parts).ok())
            .filter(|parts| !parts.is_empty())
            .unwrap_or_else(|| vec![Part::data(value.clone())]),
    }
}

/// Returns the munus content that `parts` say: their text, where each is one of text; else the
/// parts themselves, under `parts`, as the edge writes them.
pub(crate) fn content(parts: &[Part]) -> Value {
    let texts: Option<Vec<&str>> = (parts.iter())
        .map(|part| match &part.content {
            PartContent::Text(text) => Some(text.as_str()),
            PartContent::Raw(_) | PartContent::Url(_) | PartContent::Data(_) => None,
        })
        .collect();
    match texts {
        Some(texts) => Value::String(texts.concat()),
        None => json!({ "parts": parts }),
    }
}

/// Returns the message to the agent saying `content` under `id`, in the agent's `context` and on
/// its `task` where they are known: never a context of a sender's.
pub(crate) fn message(
    id: String,
    says: Option<&Value>,
    (context, task): (Option<String>, Option<String>),
) -> Message {
    let mut message = Message::new(Role::User, parts(says));
    message.message_id = id;
    message.context_id = context;
    message.task_id = task;
    message
}

/// Returns the id a munus message is sent to the agent under: a UUID derived from the space, the
/// principal munus records as the act's author and the act's id, which is unique only for its
/// author, so that the same act gives the same id, two authors' acts of one id two ids, and
/// nothing of munus can be read from it.
pub(crate) fn opaque(space: &str, (author, act): (&str, &str)) -> String {
    // Each part after its length in bytes, so that no part's text, whatever it holds, runs into
    // the next.
    let said = [space, author, act]
        .iter()
        .fold(String::new(), |mut said, part| {
            let _ = write!(said, "{}:{part}", part.len());
            said
        });
    let digest = hmac_sha256::HMAC::mac(said.as_bytes(), b"munus front: a message's id");
    let mut bytes = [0_u8; 16];
    for (to, from) in bytes.iter_mut().zip(digest.iter()) {
        *to = *from;
    }
    // A UUID of version 8, its variant RFC 9562's: the bits that say so, set over the digest's.
    if let Some(version) = bytes.get_mut(6) {
        *version = (*version & 0x0f) | 0x80;
    }
    if let Some(variant) = bytes.get_mut(8) {
        *variant = (*variant & 0x3f) | 0x80;
    }
    let hex = bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    let cut = |from: usize, to: usize| hex.get(from..to).unwrap_or_default().to_owned();
    format!(
        "{}-{}-{}-{}-{}",
        cut(0, 8),
        cut(8, 12),
        cut(12, 16),
        cut(16, 20),
        cut(20, 32)
    )
}

/// Returns whose act said `message`, and the act's id: the principal munus records and the id its
/// client made, which is unique only for that principal; or, where the envelope is not shown,
/// munus's own id of the message, `fallback` where it names none, which is unique in the space.
pub(crate) fn said_by(message: &wire::MessageSeen, fallback: &str) -> (String, String) {
    if let (Some(principal), Some(act)) = (&message.principal, &message.act) {
        (principal.as_str().to_owned(), act.as_str().to_owned())
    } else {
        let id = message.id.as_ref().map_or(fallback, |id| id.as_str());
        (String::new(), id.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use a2a::Part;
    use serde_json::json;

    use super::{content, opaque, parts};

    /// The same act gives the same id; another act, the same act's id by another author, or in
    /// another space, another; and the id is a UUID that says nothing of munus.
    ///
    /// Scenario: the id of ana's `act-1` in `work` twice, of ana's `act-2` in `work`, of cy's
    /// `act-1` in `work`, and of ana's `act-1` in `home`; and of `ana\0act`'s act `1` and `ana`'s act
    /// `act\01`.
    ///
    /// Expected behavior:
    /// - the first two are equal, each of the others differs from it and from one another;
    /// - an author and an act that hold the same text cut at another place give two ids;
    /// - each is 36 characters, its version digit `8`, and holds neither the space nor the act.
    #[test]
    fn the_same_act_gives_the_same_opaque_id() {
        let one = opaque("work", ("ana", "act-1"));
        let again = opaque("work", ("ana", "act-1"));
        let other = opaque("work", ("ana", "act-2"));
        let another_author = opaque("work", ("cy", "act-1"));
        let elsewhere = opaque("home", ("ana", "act-1"));

        let ran_together = opaque("work", ("ana\u{0}act", "1"));
        let apart = opaque("work", ("ana", "act\u{0}1"));

        assert_eq!(one, again);
        assert_ne!(ran_together, apart);
        let all = [&one, &other, &another_author, &elsewhere];
        for (at, id) in all.iter().enumerate() {
            assert!(all.iter().skip(at + 1).all(|next| next != id), "{all:?}");
        }
        assert_eq!(one.len(), 36);
        assert_eq!(one.chars().nth(14), Some('8'));
        assert!(!one.contains("work") && !one.contains("act"));
    }

    /// A text is one part of text and back; parts with a `url` are carried as they came; any other
    /// value is one part of data.
    ///
    /// Scenario: the content `"bonjour"`; an object of `parts` with a part of text and one whose
    /// `url` names a local server; and the number 7.
    ///
    /// Expected behavior:
    /// - the text gives one part of text, which reads back as the text;
    /// - the object gives its two parts, the `url` as it came, and reads back as those parts;
    /// - 7 gives one part of data.
    #[test]
    fn content_and_parts_read_both_ways() {
        let url = json!({ "parts": [{ "text": "see" }, { "url": "http://127.0.0.1:9/file" }] });

        assert_eq!(parts(Some(&json!("bonjour"))), vec![Part::text("bonjour")]);
        assert_eq!(content(&[Part::text("bonjour")]), json!("bonjour"));
        let carried = parts(Some(&url));
        assert_eq!(carried.len(), 2);
        assert_eq!(content(&carried), url);
        assert_eq!(parts(Some(&json!(7))), vec![Part::data(json!(7))]);
    }
}
