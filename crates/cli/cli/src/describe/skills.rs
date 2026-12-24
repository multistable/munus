// SPDX-License-Identifier: Apache-2.0
//! The skills the program carries: each a folder of its own under `skills/`, named as the skill,
//! holding `SKILL.md`, its front matter then its text, which the program keeps as it is and
//! `describe skill <name>` prints whole.

use wire::{SkillEntry, Text};

use crate::Error;

/// Each skill the program carries, by its folder's name, with its file as it is kept.
const CARRIED: [(&str, &str); 1] = [(
    "operating-munus",
    include_str!("skills/operating-munus/SKILL.md"),
)];

/// The line that opens and closes a skill's front matter.
const FENCE: &str = "---";

/// Returns each skill the program carries, in its folders' order: its name and its description as
/// its front matter gives them, and its file whole.
///
/// # Errors
///
/// [`Error::Wire`] where a skill's front matter gives no name or no description, a fault of the
/// program.
pub(crate) fn carried() -> Result<Vec<SkillEntry>, Error> {
    let mut skills = Vec::new();
    for (_, file) in CARRIED {
        let name = front(file, "name");
        let description = front(file, "description");
        skills.push(SkillEntry::new(
            Text::new(&name)?,
            Text::new(&description)?,
            Text::new(file)?,
        ));
    }
    Ok(skills)
}

/// Returns the value of `key` in `file`'s front matter: the rest of its line, or, where that is
/// `>-`, the lines indented below it folded into one, each joined to the next by a space; empty
/// where the front matter does not give it.
fn front(file: &str, key: &str) -> String {
    let mut lines = file.lines();
    if lines.next() != Some(FENCE) {
        return String::new();
    }
    let matter: Vec<&str> = lines.take_while(|line| *line != FENCE).collect();
    let opens = format!("{key}:");
    let mut lines = matter.into_iter();
    let Some(value) = lines.find_map(|line| line.strip_prefix(&opens)) else {
        return String::new();
    };
    if value.trim() != ">-" {
        return value.trim().to_owned();
    }
    let folded: Vec<&str> = (lines.take_while(|line| line.starts_with(' ')))
        .map(str::trim)
        .collect();
    folded.join(" ")
}

#[cfg(test)]
mod tests {
    use super::{CARRIED, carried, front};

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
