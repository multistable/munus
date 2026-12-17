// SPDX-License-Identifier: Apache-2.0
//! The kit's skips, read from its `JUnit` report: each case it skipped, by its class and its name, and
//! the reason it gave. A case skipped on a binding for a reason that is neither the card's nor a
//! known one leaves the run with no result, never a word: a slow machine skips what a quick one
//! passes.

use std::collections::BTreeMap;

/// Each case the kit skipped, as `Class::name`, and the reason it gave.
pub type Skips = BTreeMap<String, String>;

/// Reads the skips of `junit`, the kit's `junitreport.xml`.
#[must_use]
pub fn read(junit: &str) -> Skips {
    let mut skips = Skips::new();
    for case in junit.split("<testcase ").skip(1) {
        // Each attribute is found after a space, the first one too.
        let head = format!(" {}", case.split('>').next().unwrap_or_default());
        let (Some(class), Some(name)) = (attribute(&head, "classname"), attribute(&head, "name"))
        else {
            continue;
        };
        let body = case.split("</testcase>").next().unwrap_or_default();
        let Some(skipped) = body.split("<skipped").nth(1) else {
            continue;
        };
        let message = attribute(skipped.split('>').next().unwrap_or_default(), "message")
            .unwrap_or_else(|| "the kit gave no reason".to_owned());
        let class = class.rsplit('.').next().unwrap_or_default();
        skips.insert(format!("{class}::{name}"), message);
    }
    skips
}

/// Returns the value of `name` in the XML tag `head`, its entities read.
fn attribute(head: &str, name: &str) -> Option<String> {
    let start = head.find(&format!(" {name}=\""))? + name.len() + 3;
    let value = head.get(start..)?.split('"').next()?;
    Some(
        value
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&#10;", " ")
            .replace("&amp;", "&"),
    )
}

/// Returns the reason the kit gave for skipping, on `binding`, a case of a requirement whose cases
/// are `test_ids`, where it skipped one.
#[must_use]
pub fn on<'a>(skips: &'a Skips, test_ids: &[&str], binding: &str) -> Option<&'a str> {
    test_ids.iter().find_map(|id| {
        let mut parts = id.rsplit("::");
        let (name, class) = (parts.next()?, parts.next()?);
        let bound =
            name.ends_with(&format!("[{binding}]")) || name.ends_with(&format!("_{binding}"));
        bound
            .then(|| skips.get(&format!("{class}::{name}")))?
            .map(String::as_str)
    })
}

#[cfg(test)]
mod tests {
    use super::{on, read};

    /// A skip is read with its reason, and found on its binding alone.
    ///
    /// Scenario: a report of a case passed and a case skipped over HTTP+JSON, whose reason holds
    /// an entity; then the requirement's cases on each binding.
    ///
    /// Expected behavior:
    /// - the skip is read, its reason's entity read too;
    /// - it is found on HTTP+JSON and not on JSON-RPC.
    #[test]
    fn a_skip_is_read_with_its_reason_on_its_binding() {
        let junit = r#"<testsuite><testcase classname="tests.compatibility.core.test_history.TestHistory" name="test_history[jsonrpc]" time="1"></testcase><testcase classname="tests.compatibility.core.test_history.TestHistory" name="test_history[http_json]" time="31"><skipped type="pytest.skip" message="send_message failed: &quot;timed out&quot;">x</skipped></testcase></testsuite>"#;
        let ids = [
            "tests/compatibility/core/test_history.py::TestHistory::test_history[jsonrpc]",
            "tests/compatibility/core/test_history.py::TestHistory::test_history[http_json]",
        ];

        let skips = read(junit);

        assert_eq!(
            on(&skips, &ids, "http_json"),
            Some("send_message failed: \"timed out\"")
        );
        assert_eq!(on(&skips, &ids, "jsonrpc"), None);
    }
}
