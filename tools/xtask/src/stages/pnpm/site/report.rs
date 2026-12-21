// SPDX-License-Identifier: Apache-2.0
//! Reads what the portal's build printed into findings, one for each fault,
//! at the document and the line it is in, all under the id `docusaurus`.
//!
//! Two sources print faults. Docusaurus prints a link to a `.md` file that
//! resolves to none, once for each time it meets it, and a list of the
//! broken links and anchors of the built pages, by the route of each page.
//! `site/build.mjs` prints one `[ERROR]` line for each fault of the files
//! for agents, and denies every warning. A route becomes its document through
//! the list of pages that `site/for-agents.js` leaves, which [`List`] reads.

use std::path::Path;

use serde_json::Value;

use crate::finding::lints::Staged;
use crate::finding::{Finding, relative};

/// The id of every finding of the portal's build.
pub const LINT: Staged = Staged::Docusaurus;

/// The fix for a link to a page that does not exist.
const LINK_FIX: &str = "Link to a file under `docs/` that exists, by its relative path with `.md`";

/// The fix for a link to a heading that does not exist.
const ANCHOR_FIX: &str = "Link to a heading that exists on that page; its anchor is the heading's text in lower case, with spaces as dashes and punctuation dropped";

/// The fix for a page served away from its source.
const MOVED_FIX: &str = "Give the page the address of its file: no `slug` or `id` in its front matter, no number prefix on its name, and for a folder's page `index.md`, not `README.md` nor a file named like the folder";

/// The configuration, where a fault of the build as a whole is found.
const CONFIG: &str = "site/docusaurus.config.js";

/// The sidebar, where a fault of a page that no document is the source of is
/// found.
const SIDEBAR: &str = "site/sidebars.js";

/// The plugin that writes the files for agents.
const FOR_AGENTS: &str = "site/for-agents.js";

/// Holds the pages of the built site, each by its address and its source.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    pages: Vec<(String, String)>,
}

impl List {
    /// Reads the list that `site/for-agents.js` leaves: each page's
    /// `address` and its `source`, made a path from the root. A list that
    /// cannot be read holds no page, and each fault is found where a fault
    /// of no page is.
    #[must_use]
    pub fn read(text: &str, root: &Path) -> Self {
        let pages = serde_json::from_str::<Value>(text)
            .ok()
            .and_then(|list| list.get("pages").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|page| {
                let text = |key: &str| page.get(key).and_then(Value::as_str);
                Some((text("address")?.to_owned(), relative(text("source")?, root)))
            })
            .collect();
        Self { pages }
    }

    /// The source, from the root, of the page at `address`.
    fn source(&self, address: &str) -> Option<&str> {
        self.pages
            .iter()
            .find(|(at, _)| at == address)
            .map(|(_, source)| source.as_str())
    }
}

/// Names a list of the built pages' broken references, and what they break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Broken {
    /// Links to a heading that the page does not have.
    Anchors,
    /// Links to a page that does not exist.
    Links,
}

/// Returns a finding for each fault in `printed`, the build's standard output
/// and standard error. `read` gives a file's text by its path from the root,
/// for the line a fault is on; a file it cannot give puts the fault on line 1.
#[must_use]
pub fn findings(
    printed: &str,
    list: &List,
    root: &Path,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut broken = None;
    let mut route: Option<String> = None;
    for line in printed.lines().map(str::trim) {
        if let Some(kind) = heading(line) {
            broken = Some(kind);
            route = None;
            continue;
        }
        if let Some(kind) = broken {
            if let Some(page) = line
                .strip_prefix("- Broken ")
                .and_then(|rest| rest.split_once(" on source page path = "))
                .and_then(|(_, page)| page.strip_suffix(':'))
            {
                route = Some(page.to_owned());
                continue;
            }
            if let (Some(target), Some(page)) = (line.strip_prefix("-> linking to "), &route) {
                findings.push(reference(kind, page, target, list, read));
                continue;
            }
            if !line.is_empty() {
                broken = None;
            }
        }
        findings.extend(fault(line, list, root, read));
    }
    findings
}

/// The kind of list that a line opens, if it opens one.
fn heading(line: &str) -> Option<Broken> {
    match line {
        "Exhaustive list of all broken anchors found:" => Some(Broken::Anchors),
        "Exhaustive list of all broken links found:" => Some(Broken::Links),
        _ => None,
    }
}

/// The finding for one broken reference on the page at `route`: at the
/// page's source, on the first line that holds the target's fragment (an
/// anchor) or its last part (a link). A route that no document is the source
/// of, such as the generated home, is found at the sidebar.
fn reference(
    kind: Broken,
    route: &str,
    target: &str,
    list: &List,
    read: &dyn Fn(&str) -> Option<String>,
) -> Finding {
    // A link's target is followed by what it was resolved as.
    let target = target
        .split_once(" (resolved as: ")
        .map_or(target, |(target, _)| target);
    let (what, fix, sought) = match kind {
        Broken::Anchors => (
            "anchor",
            ANCHOR_FIX,
            target
                .rsplit_once('#')
                .map_or(target, |(_, fragment)| fragment),
        ),
        Broken::Links => (
            "page",
            LINK_FIX,
            target.rsplit('/').next().unwrap_or(target),
        ),
    };
    let (path, line) = list.source(route).map_or((SIDEBAR, 1), |source| {
        (source, line_holding(read(source).as_deref(), sought))
    });
    Finding::new(
        LINT,
        path,
        line,
        &format!("The link to `{target}` on `{route}` resolves to no {what}"),
        fix,
    )
}

/// The finding for one line that is not part of a list of broken
/// references, if it says a fault.
fn fault(
    line: &str,
    list: &List,
    root: &Path,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<Finding> {
    if let Some(rest) = line
        .split_once("Markdown link with URL `")
        .map(|(_, rest)| rest)
    {
        return unresolved(rest);
    }
    if is_warning(line) {
        return Some(Finding::new(
            LINT,
            CONFIG,
            1,
            &format!("The build printed a warning: {line}"),
            "Make the build print no warning; a warning is denied as an error is",
        ));
    }
    let error = line.strip_prefix("[ERROR] ")?;
    if let Some(rest) = error.strip_prefix("The page ") {
        return page_fault(rest, list, root, read);
    }
    if let Some(rest) = error.strip_prefix("The Markdown of the page ") {
        let (page, target) = rest
            .strip_suffix(", which is no Markdown of the site.")?
            .split_once(" links to ")?;
        let address = page.split_once(", ").map_or(page, |(address, _)| address);
        let (path, at) = list.source(address).map_or((SIDEBAR, 1), |source| {
            (source, line_outside_code(read(source).as_deref(), target))
        });
        return Some(Finding::new(
            LINT,
            path,
            at,
            &format!("The link to `{target}` leads to no page's Markdown"),
            "Write the link relative to this file's folder, to a page under `docs/`, with `.md`",
        ));
    }
    if error.starts_with("The build left no list of pages at ") {
        return Some(Finding::new(
            LINT,
            CONFIG,
            1,
            "The build left no list of pages, so `for-agents.js` did not run",
            "Keep `./for-agents.js` among the site's plugins",
        ));
    }
    agents_fault(error, root)
}

/// The finding for an `[ERROR]` line of `build.mjs` about `llms.txt` or
/// `llms-full.txt`, `error` being what follows `[ERROR] `.
fn agents_fault(error: &str, root: &Path) -> Option<Finding> {
    if let Some(link) = error
        .strip_prefix("llms.txt links to ")
        .and_then(|rest| rest.strip_suffix(", which is no file of the site."))
    {
        return Some(Finding::new(
            LINT,
            FOR_AGENTS,
            1,
            &format!("`llms.txt` links to `{link}`, which is no file of the site"),
            "Link each page at its `.md` address under the site's prefix",
        ));
    }
    if let Some((page, link)) = error
        .strip_prefix("llms.txt has no link to the page ")
        .and_then(|rest| rest.strip_suffix('.'))
        .and_then(|rest| rest.rsplit_once(" at "))
    {
        return Some(Finding::new(
            LINT,
            FOR_AGENTS,
            1,
            &format!("`llms.txt` has no link to `{page}` at `{link}`"),
            "Write one link for each page of the list",
        ));
    }
    let (_, source) = error
        .strip_prefix("llms-full.txt does not hold the source of the page ")
        .and_then(|rest| rest.strip_suffix(", byte for byte."))
        .and_then(|rest| rest.rsplit_once(", "))?;
    Some(Finding::new(
        LINT,
        &relative(source, root),
        1,
        "`llms-full.txt` does not hold this file whole",
        "Make `for-agents.js` write each source as read into `llms-full.txt`",
    ))
}

/// The finding for a link that Docusaurus could not resolve to a document:
/// `` …`<url>` in source file "<file>" (<line>:<column>) couldn't be resolved. ``,
/// the file written from `site/`.
fn unresolved(rest: &str) -> Option<Finding> {
    let (url, rest) = rest.split_once("` in source file \"")?;
    let (file, rest) = rest.split_once("\" (")?;
    let (line, _) = rest.split_once(':')?;
    Some(Finding::new(
        LINT,
        &from_site(file),
        line.parse().unwrap_or(1),
        &format!("The link to `{url}` resolves to no page"),
        LINK_FIX,
    ))
}

/// The finding for an `[ERROR]` line of `build.mjs` about one page, `rest`
/// being what follows `The page `.
fn page_fault(
    rest: &str,
    list: &List,
    root: &Path,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<Finding> {
    let at_source = |address: &str| list.source(address).map_or(SIDEBAR, |source| source);
    if let Some((page, markdown)) = rest
        .strip_suffix('.')
        .and_then(|rest| rest.split_once(" has no Markdown at "))
    {
        return Some(Finding::new(
            LINT,
            at_source(page),
            1,
            &format!("The page has no Markdown at `{markdown}`"),
            "Keep `for-agents.js` writing each page's source at its Markdown path",
        ));
    }
    if let Some(html) = rest.strip_suffix(" is not in the list of pages, so it has no Markdown.") {
        return Some(Finding::new(
            LINT,
            SIDEBAR,
            1,
            &format!("The page `{html}` is in no sidebar, so it has no Markdown"),
            "Put the page in the sidebar, or list it in `build.mjs`'s `notDocuments` if no document is its source",
        ));
    }
    if let Some((page, rest)) = rest.split_once(" has its Markdown at ") {
        let (markdown, rest) = rest.split_once(", not at ")?;
        let (source, _) = rest.split_once(", where its source is under docs/,")?;
        let path = format!("docs/{source}");
        return Some(Finding::new(
            LINT,
            &path,
            front_matter_line(read(&path).as_deref()),
            &format!(
                "The page is served at `{page}`, so its Markdown is at `{markdown}`, not beside its source, and the relative links in it break"
            ),
            MOVED_FIX,
        ));
    }
    let (_, rest) = rest.split_once(" has Markdown at ")?;
    let (markdown, source) = rest
        .strip_suffix('.')?
        .split_once(" that is not byte for byte its source, ")?;
    Some(Finding::new(
        LINT,
        &relative(source, root),
        1,
        &format!("The page's Markdown at `{markdown}` is not byte for byte this file"),
        "Make `for-agents.js` write the source as read, with nothing added or taken away",
    ))
}

/// Whether a line is a warning, as `build.mjs` counts one: `warning]` or
/// `warning:`, in any case, as in `[WARNING] …` or `ExperimentalWarning: …`.
fn is_warning(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("warning]") || lower.contains("warning:")
}

/// A path that the build prints from `site/`, made a path from the root.
fn from_site(file: &str) -> String {
    let mut parts: Vec<&str> = vec!["site"];
    for part in file.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// The number of the first line of `text` that holds `sought`, else 1.
fn line_holding(text: Option<&str>, sought: &str) -> u32 {
    text.and_then(|text| {
        text.lines()
            .position(|line| !sought.is_empty() && line.contains(sought))
    })
    .map_or(1, number)
}

/// The number of the first line of `text` that holds `sought` outside a
/// fenced block of code, else 1.
fn line_outside_code(text: Option<&str>, sought: &str) -> u32 {
    let Some(text) = text else {
        return 1;
    };
    let mut fenced = false;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
        } else if !fenced && line.contains(sought) {
            return number(index);
        }
    }
    1
}

/// The line of the `slug:` or `id:` of a document's front matter, which
/// moves its page, else 1.
fn front_matter_line(text: Option<&str>) -> u32 {
    let Some(text) = text else {
        return 1;
    };
    let mut lines = text.lines().enumerate();
    if lines.next().map(|(_, line)| line.trim_end()) != Some("---") {
        return 1;
    }
    lines
        .take_while(|(_, line)| line.trim_end() != "---")
        .find(|(_, line)| line.starts_with("slug:") || line.starts_with("id:"))
        .map_or(1, |(index, _)| number(index))
}

/// A line's number from its index; a file past four billion lines is past
/// every allowance.
fn number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::{from_site, front_matter_line, line_outside_code};

    /// A path that the site's build names is made a path from the root.
    ///
    /// Scenario: a page named from the site's folder through `..`, and a file
    /// of the site named through `.`.
    ///
    /// Expected behavior:
    /// - `../docs/guides/planted.md` is `docs/guides/planted.md`;
    /// - `./sidebars.js` is `site/sidebars.js`.
    #[test]
    fn a_path_from_the_site_is_made_a_path_from_the_root() {
        assert_eq!(
            from_site("../docs/guides/planted.md"),
            "docs/guides/planted.md"
        );
        assert_eq!(from_site("./sidebars.js"), "site/sidebars.js");
    }

    /// A page's slug or id is found in its front matter alone.
    ///
    /// Scenario: a page whose front matter gives its slug at line 3; a page
    /// with no front matter whose text holds a line that looks like an id; and
    /// a page that cannot be read.
    ///
    /// Expected behavior:
    /// - the slug is at line 3;
    /// - the page with no front matter falls at line 1;
    /// - the page that cannot be read falls at line 1.
    #[test]
    fn a_page_s_slug_or_id_is_found_in_its_front_matter_alone() {
        assert_eq!(
            front_matter_line(Some("---\ntitle: x\nslug: /start\n---\n")),
            3
        );
        assert_eq!(
            front_matter_line(Some("# Planted\n\nid: not front matter\n")),
            1
        );
        assert_eq!(front_matter_line(None), 1);
    }

    /// A link in a fenced block is passed over.
    ///
    /// Scenario: a page that links `spec/kernel.md` inside a fence at line 4,
    /// and again outside it at line 7; and `nowhere.md`, a page that the page
    /// does not link.
    ///
    /// Expected behavior:
    /// - the link is found at line 7;
    /// - a link the page does not hold falls at line 1.
    #[test]
    fn a_link_in_a_fenced_block_is_passed_over() {
        let text = "# Links\n\n```\n[x](spec/kernel.md)\n```\n\n[x](spec/kernel.md)\n";

        assert_eq!(line_outside_code(Some(text), "spec/kernel.md"), 7);
        assert_eq!(line_outside_code(Some(text), "nowhere.md"), 1);
    }
}
