// SPDX-License-Identifier: Apache-2.0
//! An agent, as A2A knows one: an address of a space, at a URL of its own,
//! `<base>/a2a/<space>/<role>/<key>`, each of the three one segment of the path, escaped as a path
//! writes it (RFC 3986, section 2).

use std::fmt::Write as _;

use listen::decoded;
use wire::Text;

/// The first segment of every agent's path.
pub(crate) const PREFIX: &str = "a2a";

/// An agent: the address `<role>/<key>` of a space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Agent {
    /// The space.
    space: Text,
    /// The role of its seat.
    role: String,
    /// The key of its seat, which may hold a `/` where it is one under a prefix.
    key: String,
}

impl Agent {
    /// Returns the agent that three segments of a path name, as they came; none where one is empty
    /// or no text, or where the role holds a `/`, which no role does and which would name another
    /// address's role and key.
    pub(crate) fn read(space: &str, role: &str, key: &str) -> Option<Self> {
        let (role, key) = (decoded(role)?, decoded(key)?);
        if role.is_empty() || role.contains('/') || key.is_empty() {
            return None;
        }
        Some(Self {
            space: Text::new(&decoded(space)?).ok()?,
            role,
            key,
        })
    }

    /// Returns the agent at the address `seat`, `<role>/<key>`, of `space`; none where it is
    /// written otherwise.
    pub(crate) fn at(space: &Text, seat: &Text) -> Option<Self> {
        let (role, key) = seat.as_str().split_once('/')?;
        (!role.is_empty() && !key.is_empty()).then(|| Self {
            space: space.clone(),
            role: role.to_owned(),
            key: key.to_owned(),
        })
    }

    /// Returns its space.
    pub(crate) const fn space(&self) -> &Text {
        &self.space
    }

    /// Returns its address, `<role>/<key>`, as the wire writes a seat.
    pub(crate) fn seat(&self) -> String {
        format!("{}/{}", self.role, self.key)
    }

    /// Returns its URL under `base`, which ends in no `/`.
    pub(crate) fn url(&self, base: &str) -> String {
        let mut url = format!("{base}/{PREFIX}");
        for segment in [self.space.as_str(), &self.role, &self.key] {
            url.push('/');
            for byte in segment.bytes() {
                if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                    url.push(char::from(byte));
                } else {
                    // A write to a `String` never fails.
                    let _ = write!(url, "%{byte:02X}");
                }
            }
        }
        url
    }
}

#[cfg(test)]
mod tests {
    use wire::Text;

    use super::Agent;

    /// An agent's URL names it by three segments, each escaped whole, and reads back as it.
    ///
    /// Scenario: the addresses of `agent/bo`, of a key under a prefix, `cases/c 7`, and of a key
    /// with a letter past ASCII, a `%` and a `?`, each in the space `my space`.
    ///
    /// Expected behavior:
    /// - each URL is asserted whole, a `/` of a key written `%2F`, so that the key is one segment;
    /// - the segments of each read back as the same agent, its seat the address.
    #[test]
    fn an_agent_s_url_names_it_by_three_segments_and_reads_back() {
        let space = Text::new("my space").unwrap();
        let seats = ["agent/bo", "review/cases/c 7", "agent/ana\u{ef}%?"];

        let agents = seats.map(|seat| Agent::at(&space, &Text::new(seat).unwrap()).unwrap());
        let urls = agents.clone().map(|agent| agent.url("https://here"));
        let read = urls.clone().map(|url| {
            let segments: Vec<&str> = url.split('/').skip(4).collect();
            Agent::read(segments[0], segments[1], segments[2]).unwrap()
        });

        assert_eq!(
            urls,
            [
                "https://here/a2a/my%20space/agent/bo",
                "https://here/a2a/my%20space/review/cases%2Fc%207",
                "https://here/a2a/my%20space/agent/ana%C3%AF%25%3F",
            ]
        );
        assert_eq!(read, agents);
        assert_eq!(read.map(|agent| agent.seat()), seats);
    }

    /// Segments that can be no address name no agent.
    ///
    /// Scenario: an empty role, an empty key, an empty space, an escape cut short, bytes that are no
    /// UTF-8, and a role that holds an escaped `/`, which would read as the role `a` and the key
    /// `b/c`.
    ///
    /// Expected behavior:
    /// - each names none.
    #[test]
    fn segments_that_can_be_no_address_name_no_agent() {
        let none = [
            ("dev", "", "bo"),
            ("dev", "agent", ""),
            ("", "agent", "bo"),
            ("dev", "agent", "b%2"),
            ("dev", "agent", "%FF"),
            ("dev", "a%2Fb", "c"),
        ]
        .map(|(space, role, key)| Agent::read(space, role, key));

        assert_eq!(none, [const { None }; 6]);
    }
}
