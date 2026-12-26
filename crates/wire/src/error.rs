// SPDX-License-Identifier: Apache-2.0
//! The crate's one error: what a writer gave that no reader of the wire would read.

use std::fmt;

/// What was wrong with a value that a writer gave, in plain words.
///
/// Each member is a condition, and its message names no value: what varies
/// is the caller's own. A later version may add a condition.
///
/// # Examples
///
/// ```
/// let refused = munus_wire::Text::new("").err();
/// assert_eq!(refused, Some(munus_wire::Error::EmptyText));
/// assert_eq!(
///     munus_wire::Error::EmptyText.to_string(),
///     "a text is empty, and every text holds at least one character",
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// A text holds no character.
    EmptyText,
    /// A text is not a path of the tree.
    NotAPath,
    /// A text is not spelt as a member's name is.
    NotAName,
    /// A text is not a section of the specification.
    NotASection,
    /// A line would nest deeper than a reader reads.
    TooDeep,
    /// A text is not a whole number of 64 bits from zero, in decimal digits.
    NotANatural,
    /// A text is not a digest.
    NotADigest,
    /// A value holds a number that its hashed form cannot write exactly.
    NotHashable,
    /// A number is not the status of an HTTP answer that refuses.
    NotAStatus,
    /// A parameter of a leaf has no description.
    NotDescribed,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyText => "a text is empty, and every text holds at least one character",
            Self::NotAPath => {
                "a text is not a path, which is lower-case words of letters, digits and hyphens, each starting with a letter, one space apart"
            }
            Self::NotAName => {
                "a text is not spelt as a member's name is: lower-case letters, digits and underscores, starting with a letter"
            }
            Self::NotASection => {
                "a text is not a section, which is `§` and its numbers, one dot apart, such as `§4.6`, or the word `Appendix` and one capital letter, such as `Appendix B`"
            }
            Self::TooDeep => "the line nests deeper than 127 arrays and objects",
            Self::NotANatural => {
                "a text is not a whole number from 0 to 18446744073709551615, written in decimal digits with no leading zero"
            }
            Self::NotADigest => {
                "a text is not a digest, which is `sha256:` and 64 lower-case hexadecimal digits"
            }
            Self::NotHashable => {
                "a value holds a whole number past 9007199254740991 or below -9007199254740991, which its hashed form cannot write exactly; such a number travels as a string"
            }
            Self::NotAStatus => {
                "a number is not the status of an HTTP answer that refuses, which is from 400 to 599"
            }
            Self::NotDescribed => {
                "a parameter of a leaf has no `description` that is a text, and each of a leaf's arguments carries its parameter's"
            }
        })
    }
}

impl std::error::Error for Error {}
