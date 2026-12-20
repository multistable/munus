// SPDX-License-Identifier: Apache-2.0
//! HTTP/1.1 as the shim reads and writes it: a request as the kit sent it, heads as bytes, and
//! bodies by their length or their chunks.

use std::io::BufRead;

/// The most bytes of a request's or an answer's head the shim reads.
pub(super) const HEAD: usize = 64 * 1024;

/// Returns the head `head` with its `content-length` made `length`, every other byte kept.
pub(super) fn with_length(head: &[u8], length: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(head.len());
    for line in head.split_inclusive(|byte| *byte == b'\n') {
        let name = line.split(|byte| *byte == b':').next().unwrap_or_default();
        if name.eq_ignore_ascii_case(b"content-length") {
            let ending: &[u8] = if line.ends_with(b"\r\n") {
                b"\r\n"
            } else {
                b"\n"
            };
            out.extend_from_slice(name);
            out.extend_from_slice(format!(": {length}").as_bytes());
            out.extend_from_slice(ending);
        } else {
            out.extend_from_slice(line);
        }
    }
    out
}

/// Whether the message of `head` ends its connection.
pub(super) fn closes(head: &str) -> bool {
    head.starts_with("HTTP/1.0")
        || head
            .lines()
            .next()
            .is_some_and(|line| line.ends_with("HTTP/1.0"))
        || header(head, "connection").is_some_and(|value| value.eq_ignore_ascii_case("close"))
}

/// A request as the kit sent it: its head's bytes, to the blank line, and its body's.
pub(super) struct Message {
    /// The head's bytes, each line with its ending, the blank line left out.
    pub(super) head: Vec<u8>,
    /// The body, its chunks joined where it came in chunks.
    pub(super) body: Vec<u8>,
    /// The body's bytes as they came, framing and all.
    sent: Vec<u8>,
}

impl Message {
    /// Reads one request from `reader`; none where the connection closed first.
    pub(super) fn read(reader: &mut impl BufRead) -> std::io::Result<Option<Self>> {
        let Some(head) = read_head(reader)? else {
            return Ok(None);
        };
        let text = String::from_utf8_lossy(&head).into_owned();
        let (mut body, mut sent) = (Vec::new(), Vec::new());
        if let Some(length) =
            header(&text, "content-length").and_then(|length| length.parse::<usize>().ok())
        {
            body.resize(length, 0);
            reader.read_exact(&mut body)?;
            sent.clone_from(&body);
        } else if chunked(&text) {
            while let Some(chunk) = chunk(reader)? {
                sent.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
                sent.extend_from_slice(&chunk);
                sent.extend_from_slice(b"\r\n");
                body.extend_from_slice(&chunk);
            }
            sent.extend_from_slice(b"0\r\n\r\n");
        }
        Ok(Some(Self { head, body, sent }))
    }

    /// The request's first line.
    pub(super) fn start(&self) -> String {
        String::from_utf8_lossy(&self.head)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    /// Whether the request ends its connection.
    pub(super) fn closes(&self) -> bool {
        closes(&String::from_utf8_lossy(&self.head))
    }

    /// Returns the request as munus is sent it: the kit's head with the token's line after it, and,
    /// where `extensions` is given, a line `A2A-Extensions` of it before the token's; and the kit's
    /// body, or `renamed` in its place, its length or chunks with it.
    pub(super) fn forwarded(
        &self,
        token: &str,
        extensions: Option<&str>,
        renamed: Option<&[u8]>,
    ) -> Vec<u8> {
        let text = String::from_utf8_lossy(&self.head).into_owned();
        let mut out = match renamed {
            Some(body) if header(&text, "content-length").is_some() => {
                with_length(&self.head, body.len())
            }
            _ => self.head.clone(),
        };
        if let Some(extensions) = extensions {
            out.extend_from_slice(format!("a2a-extensions: {extensions}\r\n").as_bytes());
        }
        out.extend_from_slice(format!("authorization: Bearer {token}\r\n\r\n").as_bytes());
        match renamed {
            None => out.extend_from_slice(&self.sent),
            Some(body) if chunked(&text) => {
                out.extend_from_slice(format!("{:x}\r\n", body.len()).as_bytes());
                out.extend_from_slice(body);
                out.extend_from_slice(b"\r\n0\r\n\r\n");
            }
            Some(body) => out.extend_from_slice(body),
        }
        out
    }
}

/// Reads the head of an HTTP/1.1 message from `reader`: its bytes, each line with its ending, the
/// blank line that ends it left out; none where the connection closed first, or the head is past
/// [`HEAD`].
pub(super) fn read_head(reader: &mut impl BufRead) -> std::io::Result<Option<Vec<u8>>> {
    let mut head = Vec::new();
    loop {
        let mut line = Vec::new();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Ok(None);
        }
        if line == b"\r\n" || line == b"\n" {
            break;
        }
        head.extend_from_slice(&line);
        if head.len() > HEAD {
            return Ok(None);
        }
    }
    Ok(Some(head))
}

/// Returns the value of the header `name` that `head` holds, where it holds one.
pub(super) fn header(head: &str, name: &str) -> Option<String> {
    head.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim()
            .eq_ignore_ascii_case(name)
            .then(|| value.trim().to_owned())
    })
}

/// Whether the message of `head` comes in chunks.
pub(super) fn chunked(head: &str) -> bool {
    header(head, "transfer-encoding").is_some_and(|coding| coding.eq_ignore_ascii_case("chunked"))
}

/// Reads the next chunk of a body that comes in chunks; none at its last.
pub(super) fn chunk(reader: &mut impl BufRead) -> std::io::Result<Option<Vec<u8>>> {
    let mut size = String::new();
    reader.read_line(&mut size)?;
    let size = usize::from_str_radix(size.trim().split(';').next().unwrap_or("0"), 16).unwrap_or(0);
    let mut end = String::new();
    if size == 0 {
        reader.read_line(&mut end)?;
        return Ok(None);
    }
    let mut chunk = vec![0; size];
    reader.read_exact(&mut chunk)?;
    reader.read_line(&mut end)?;
    Ok(Some(chunk))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::Message;

    /// A request reaches munus with the token's line last in its head, and, where the run names
    /// extensions, a line `a2a-extensions` of them just before it, nothing else of it changed.
    ///
    /// Scenario: a post with a body of its length, forwarded with the token `t`, naming no
    /// extension, then naming custody and send.
    ///
    /// Expected behavior:
    /// - with none, the kit's head, the token's line and the body;
    /// - naming them, the same with `a2a-extensions: <the two>` alone added, before the token's.
    #[test]
    fn a_run_that_names_extensions_forwards_them_before_the_token() {
        let sent = b"POST /a2a HTTP/1.1\r\nhost: munus\r\ncontent-length: 2\r\n\r\n{}";
        let message = Message::read(&mut Cursor::new(&sent[..])).unwrap().unwrap();
        let named = "https://w3id.org/munus/a2a/custody/v1, https://w3id.org/munus/a2a/send/v1";

        let none = message.forwarded("t", None, None);
        let both = message.forwarded("t", Some(named), None);

        let head = "POST /a2a HTTP/1.1\r\nhost: munus\r\ncontent-length: 2\r\n";
        let token = "authorization: Bearer t\r\n\r\n{}";
        assert_eq!(String::from_utf8(none).unwrap(), format!("{head}{token}"));
        assert_eq!(
            String::from_utf8(both).unwrap(),
            format!("{head}a2a-extensions: {named}\r\n{token}")
        );
    }
}
