// SPDX-License-Identifier: Apache-2.0
//! The copies that the tree keeps of a text whose one source is elsewhere,
//! which the generator `copies` of [`super::GENERATORS`] writes:
//!
//! - the licence and the notice, the root's `LICENSE` and `NOTICE`, in the
//!   folder of each crate that may be published, so that its package carries
//!   them ([`LICENCE_FILES`]);
//! - the notice on the specification, its one source between
//!   `<!-- begin notice -->` and `<!-- end notice -->` in [`SOURCE`], in each
//!   place of [`NOTICE_COPIES`] between `begin generated notice` and
//!   `end generated notice`: a Markdown file between HTML comments, the
//!   portal's configuration between line comments, as its announcement's
//!   `content`.

use crate::context::Context;
use crate::system::System;

/// The root's files that each crate that may be published carries a copy of.
pub const LICENCE_FILES: [&str; 2] = ["LICENSE", "NOTICE"];

/// The one source of the notice on the specification, from the root.
pub const SOURCE: &str = "docs/spec/index.md";

/// Each place that presents the specification and holds a copy of its notice.
pub const NOTICE_COPIES: [&str; 2] = ["models/reference/README.md", "site/docusaurus.config.js"];

/// The markers of the notice in its source.
const SOURCE_MARKERS: (&str, &str) = ("<!-- begin notice -->", "<!-- end notice -->");

/// The words of the markers of a copy, after a file's own comment sign.
const COPY_MARKERS: (&str, &str) = ("begin generated notice", "end generated notice");

/// Returns each copy that is not what its source gives, as `(path, text)`:
/// the path from the root, and the file's whole text as it should be.
///
/// # Errors
///
/// Returns why, when a source cannot be read, or a file that holds a copy of
/// the notice has no markers to hold it between.
pub fn stale(context: &Context, system: &dyn System) -> Result<Vec<(String, String)>, String> {
    let read = |path: &str| system.read(&context.root.join(path));
    let mut stale = Vec::new();
    for name in LICENCE_FILES {
        let source =
            read(name).map_err(|why| format!("the source `{name}` cannot be read: {why}"))?;
        for member in context
            .packages
            .iter()
            .filter(|member| member.published.is_some())
        {
            let folder = member.manifest.trim_end_matches("Cargo.toml");
            let path = format!("{folder}{name}");
            if read(&path).ok().as_deref() != Some(source.as_str()) {
                stale.push((path, source.clone()));
            }
        }
    }
    let text =
        read(SOURCE).map_err(|why| format!("the source `{SOURCE}` cannot be read: {why}"))?;
    let notice = between(&text, SOURCE_MARKERS).ok_or_else(|| {
        format!(
            "`{SOURCE}` holds no `{}` and `{}` around the notice",
            SOURCE_MARKERS.0, SOURCE_MARKERS.1
        )
    })?;
    for path in NOTICE_COPIES {
        let held = read(path).map_err(|why| format!("`{path}` cannot be read: {why}"))?;
        let written = with_notice(&held, notice.trim()).ok_or_else(|| {
            format!(
                "`{path}` holds no `{}` and `{}` around its copy of the notice",
                COPY_MARKERS.0, COPY_MARKERS.1
            )
        })?;
        if written != held {
            stale.push((path.to_owned(), written));
        }
    }
    Ok(stale)
}

/// The text between the line that is `markers.0` and the line that is
/// `markers.1`.
fn between<'t>(text: &'t str, markers: (&str, &str)) -> Option<&'t str> {
    let start = text.find(&format!("{}\n", markers.0))? + markers.0.len() + 1;
    let end = start + text.get(start..)?.find(markers.1)?;
    text.get(start..end)
}

/// Returns `text` with its copy of the notice written again between its
/// markers, each a line of its own after the file's comment sign: an HTML
/// comment holds the notice as a paragraph, a line comment as the
/// announcement's `content`, a string of JSON, which JavaScript reads as it
/// is. `None` when the markers are not there.
#[must_use]
pub fn with_notice(text: &str, notice: &str) -> Option<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let begin = lines
        .iter()
        .position(|line| line.contains(COPY_MARKERS.0))?;
    let end = begin
        + lines
            .iter()
            .skip(begin)
            .position(|line| line.contains(COPY_MARKERS.1))?;
    let opening = lines.get(begin)?;
    let indent: String = opening.chars().take_while(|c| c.is_whitespace()).collect();
    let body = if opening.trim_start().starts_with("//") {
        let quoted = serde_json::to_string(notice).ok()?;
        format!("{indent}content: {quoted},")
    } else {
        notice.to_owned()
    };
    let mut written: Vec<String> = lines
        .get(..=begin)?
        .iter()
        .map(|line| (*line).to_owned())
        .collect();
    written.push(body);
    written.extend(lines.get(end..)?.iter().map(|line| (*line).to_owned()));
    Some(written.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::{SOURCE_MARKERS, between, with_notice};

    /// The notice on the specification is read between the markers of its
    /// source.
    ///
    /// Scenario: a page of the specification that holds one line between
    /// `<!-- begin notice -->` and `<!-- end notice -->`, and a page with no
    /// markers.
    ///
    /// Expected behavior:
    /// - the notice read is that line, with its line break;
    /// - the page with no markers gives no notice.
    #[test]
    fn the_notice_is_read_between_its_source_s_markers() {
        let source = "# The specification\n\n<!-- begin notice -->\nIt is under revision.\n<!-- end notice -->\n";

        assert_eq!(
            between(source, SOURCE_MARKERS),
            Some("It is under revision.\n")
        );
        assert_eq!(between("# No notice\n", SOURCE_MARKERS), None);
    }

    /// A copy of the notice is written between its markers, as Markdown in a
    /// page and as a quoted string in a script.
    ///
    /// Scenario: a page whose copy of the notice, between HTML comments, says
    /// something else; the portal's configuration, whose copy is the `content`
    /// of an announcement between line comments; a notice with quotes in it for
    /// the script; and a text with no markers.
    ///
    /// Expected behavior:
    /// - the page holds the notice in place of its old copy, and is unchanged
    ///   around it;
    /// - the script's `content` holds the notice as a string in double quotes,
    ///   its own quotes escaped, and is unchanged around it;
    /// - the text with no markers is not written.
    #[test]
    fn a_markdown_copy_and_a_script_copy_are_written_between_their_markers() {
        let markdown = "# munus\n\n<!-- begin generated notice -->\nIt is finished.\n<!-- end generated notice -->\n\n## More\n";
        let script = "  bar: {\n    // begin generated notice\n    content: 'old',\n    // end generated notice\n  },\n";

        assert_eq!(
            with_notice(markdown, "It is under revision.").as_deref(),
            Some(
                "# munus\n\n<!-- begin generated notice -->\nIt is under revision.\n<!-- end generated notice -->\n\n## More\n"
            )
        );
        assert_eq!(
            with_notice(script, "It is \"under\" revision.").as_deref(),
            Some(
                "  bar: {\n    // begin generated notice\n    content: \"It is \\\"under\\\" revision.\",\n    // end generated notice\n  },\n"
            )
        );
        assert_eq!(with_notice("no markers\n", "x"), None);
    }
}
