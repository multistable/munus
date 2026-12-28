// SPDX-License-Identifier: Apache-2.0
//! The skills the program carries: each a folder of its own under `skills/`, named as the skill,
//! holding `SKILL.md`, its front matter then its text, which the program keeps as it is and
//! `describe skill <name>` prints whole.

use wire::{SkillEntry, Text};

use crate::Error;

/// The skill that an agent follows to operate a server.
pub(super) const OPERATING: &str = "operating-munus";

/// Each skill the program carries, by its folder's name, with its file as it is kept, in the order
/// of the names.
const CARRIED: [(&str, &str); 2] = [
    (
        "building-on-munus",
        include_str!("skills/building-on-munus/SKILL.md"),
    ),
    (OPERATING, include_str!("skills/operating-munus/SKILL.md")),
];

/// The line that opens and closes a skill's front matter.
const FENCE: &str = "---";

/// Returns each skill the program carries, in its folders' order: its name and its description as
/// its front matter gives them, and its file whole.
///
/// # Errors
///
/// As [`entry`] gives, a fault of the program.
pub(crate) fn carried() -> Result<Vec<SkillEntry>, Error> {
    CARRIED.into_iter().map(|(_, file)| entry(file)).collect()
}

/// Returns the skill whose file is `file`: its name and its description as its front matter gives
/// them, and the file whole.
///
/// # Errors
///
/// [`Error::Wire`] where the front matter gives no name or no description, or gives one in a form
/// its reader does not read, so that [`front`] reads it empty.
fn entry(file: &str) -> Result<SkillEntry, Error> {
    let name = front(file, "name");
    let description = front(file, "description");
    Ok(SkillEntry::new(
        Text::new(&name)?,
        Text::new(&description)?,
        Text::new(file)?,
    ))
}

/// Returns the value of `key` in `file`'s front matter: the rest of its line, or, where that is
/// `>-`, the lines indented below it folded into one, each joined to the next by a space. It is
/// empty where the front matter does not give it, and where it gives it in a form this reader does
/// not read: quoted, a block `|`, a fold other than `>-`, a fold that a blank line breaks, or a
/// value on its line continued on a line indented below it, next or after blank lines.
fn front(file: &str, key: &str) -> String {
    let mut lines = file.lines();
    if lines.next() != Some(FENCE) {
        return String::new();
    }
    let matter: Vec<&str> = lines.take_while(|line| *line != FENCE).collect();
    let opens = format!("{key}:");
    let Some(at) = matter.iter().position(|line| line.starts_with(&opens)) else {
        return String::new();
    };
    let below = matter.get(at + 1..).unwrap_or_default();
    let value = matter
        .get(at)
        .and_then(|line| line.strip_prefix(&opens))
        .unwrap_or_default()
        .trim();
    if value.starts_with(['"', '\'', '|']) || (value.starts_with('>') && value != ">-") {
        return String::new();
    }
    if value != ">-" {
        let continued = (below.iter())
            .find(|line| !line.trim().is_empty())
            .is_some_and(|line| line.starts_with(' '));
        return if continued {
            String::new()
        } else {
            value.to_owned()
        };
    }
    let folded: Vec<&str> = (below.iter())
        .take_while(|line| line.starts_with(' '))
        .map(|line| line.trim())
        .collect();
    let after = below.get(folded.len()..).unwrap_or_default();
    let mut rest = after.iter().skip_while(|line| line.trim().is_empty());
    if after.first().is_some_and(|line| line.trim().is_empty())
        && rest.next().is_some_and(|line| line.starts_with(' '))
    {
        return String::new();
    }
    folded.join(" ")
}

#[cfg(test)]
mod tests {
    use crate::Error;

    use super::{CARRIED, carried, entry, front};

    /// A key of a front matter is read from its line, a folded one from the lines indented below
    /// it, and a key it does not give, or a file with none, reads empty.
    ///
    /// Scenario: a front matter of a `name` on one line and a `description` folded over two
    /// lines, then the text; a key it does not give, `license`; and a file with no front matter.
    ///
    /// Expected behavior:
    /// - `name` is the rest of its line;
    /// - `description` is its two lines joined by a space;
    /// - `license` reads empty, and so does `name` of the file with none.
    #[test]
    fn a_front_matter_s_keys_are_read_and_a_folded_one_is_joined() {
        let file = "---\nname: a-skill\ndescription: >-\n  Does a thing,\n  then another.\n---\n\n# A skill\n";

        assert_eq!(front(file, "name"), "a-skill");
        assert_eq!(front(file, "description"), "Does a thing, then another.");
        assert_eq!(front(file, "license"), "");
        assert_eq!(front("# A skill\nname: a-skill\n", "name"), "");
    }

    /// A value in a form the reader does not read reads empty, whatever it holds: a quoted one, a
    /// block, and a fold other than `>-`.
    ///
    /// Scenario: front matters whose `description` is `"a: b"`, `'a: b'`, a block `|` and a fold
    /// `>`, each over a line indented below it where a block or a fold has one.
    ///
    /// Expected behavior:
    /// - each `description` reads empty, while each `name` beside it is read.
    #[test]
    fn a_value_quoted_or_a_block_or_a_fold_other_than_one_joined_reads_empty() {
        let forms = [
            "description: \"a: b\"\n",
            "description: 'a: b'\n",
            "description: |\n  Does a thing.\n",
            "description: >\n  Does a thing.\n",
        ];

        for form in forms {
            let file = format!("---\nname: a-skill\n{form}---\n");
            assert_eq!(front(&file, "description"), "", "{form}");
            assert_eq!(front(&file, "name"), "a-skill", "{form}");
        }
    }

    /// A value on its line continued on a line indented below it, next or after a blank line,
    /// reads empty, and one the next key follows, next or after a blank line, is read.
    ///
    /// Scenario: a `description` on its line, then a line indented below it; the same, a blank
    /// line between them; and the same value followed by the key `license`, next and after a
    /// blank line.
    ///
    /// Expected behavior:
    /// - each continued value reads empty;
    /// - each value the next key follows reads as its line.
    #[test]
    fn a_value_continued_on_an_indented_line_reads_empty() {
        let continued = "---\ndescription: Does a thing,\n  then another.\n---\n";
        let spaced = "---\ndescription: Does a thing,\n\n  then another.\n---\n";
        let ended = "---\ndescription: Does a thing.\nlicense: Apache-2.0\n---\n";
        let apart = "---\ndescription: Does a thing.\n\nlicense: Apache-2.0\n---\n";

        assert_eq!(front(continued, "description"), "");
        assert_eq!(front(spaced, "description"), "");
        assert_eq!(front(ended, "description"), "Does a thing.");
        assert_eq!(front(apart, "description"), "Does a thing.");
    }

    /// A fold that a blank line breaks reads empty, and one that a blank line only follows is read.
    ///
    /// Scenario: a `description` folded over a line, a blank line, then a line indented as the
    /// fold's; and the same fold followed by a blank line and the key `license`.
    ///
    /// Expected behavior:
    /// - the broken fold reads empty;
    /// - the fold a blank line follows reads as its one line.
    #[test]
    fn a_fold_a_blank_line_breaks_reads_empty() {
        let broken = "---\ndescription: >-\n  Does a thing,\n\n  then another.\n---\n";
        let ended = "---\ndescription: >-\n  Does a thing.\n\nlicense: Apache-2.0\n---\n";

        assert_eq!(front(broken, "description"), "");
        assert_eq!(front(ended, "description"), "Does a thing.");
    }

    /// A skill whose front matter the reader does not read is a fault of the program.
    ///
    /// Scenario: a file whose `description` is quoted, one whose fold a blank line breaks, and one
    /// whose value is continued on an indented line.
    ///
    /// Expected behavior:
    /// - none becomes a skill: each is refused as an empty text.
    #[test]
    fn a_skill_whose_front_matter_is_not_read_is_a_fault() {
        let files = [
            "---\nname: a-skill\ndescription: \"Does a thing.\"\n---\n",
            "---\nname: a-skill\ndescription: >-\n  Does\n\n  a thing.\n---\n",
            "---\nname: a-skill\ndescription: Does\n  a thing.\n---\n",
        ];

        for file in files {
            let refused = entry(file);
            assert!(
                matches!(refused, Err(Error::Wire(wire::Error::EmptyText))),
                "{file}"
            );
        }
    }

    /// Each skill the program carries is its folder's, its file kept whole.
    ///
    /// Scenario: the skills the program carries, and the folders they are kept in.
    ///
    /// Expected behavior:
    /// - each skill's name is its folder's, and its text is its file as kept.
    #[test]
    fn each_skill_carried_is_its_folder_s_and_keeps_its_file_whole() {
        let skills = carried().unwrap();

        let named: Vec<(&str, &str)> = (skills.iter())
            .map(|skill| (skill.name(), skill.text()))
            .collect();
        assert_eq!(named, CARRIED);
    }
}
