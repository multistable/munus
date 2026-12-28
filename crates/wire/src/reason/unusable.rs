// SPDX-License-Identifier: Apache-2.0
//! Why a data directory cannot be served as it stands: one member of [`Unusable`] for each cause of
//! `data_unusable`, and the one place that words them. A refusal carries its member's text as its
//! `cause`, and the reason's entry lists the same texts, joined, so that the two cannot differ.

/// Declares [`Unusable`], each member with its text, and [`CAUSES`], the texts in the members' order.
macro_rules! caused {
    ($($(#[doc = $doc:literal])+ $cause:ident => $text:literal,)+) => {
        /// Why a data directory cannot be served as it stands, as a refusal `data_unusable` says it.
        ///
        /// Each is one of the causes that the reason's entry lists, word for word.
        ///
        /// # Examples
        ///
        /// ```
        /// use munus_wire::{Reason, Unusable};
        ///
        /// let said = Unusable::Foreign.text();
        /// assert_eq!(said, "Another user owns the data directory.");
        /// assert!(Reason::DataUnusable.causes().contains(said));
        /// ```
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Unusable {
            $($(#[doc = $doc])+ $cause,)+
        }

        impl Unusable {
            /// Every member, in the order the reason's entry lists its causes.
            pub const ALL: &'static [Self] = &[$(Self::$cause,)+];

            /// Returns the cause in words: the `cause` of a refusal, and its sentence of the
            /// reason's causes.
            ///
            /// # Examples
            ///
            /// ```
            /// assert!(munus_wire::Unusable::Spoilt.text().ends_with("holds no development token."));
            /// ```
            #[must_use]
            pub const fn text(self) -> &'static str {
                match self {
                    $(Self::$cause => $text,)+
                }
            }
        }

        /// The usual causes of `data_unusable`: each member's text, in their order.
        pub(super) const CAUSES: &str = concat!($($text, " ",)+).trim_ascii_end();
    };
}

caused! {
    /// The path, its links followed, holds something that is not a directory.
    NotADirectory => "The path that `--data` or `store.data` names holds something that is not a directory.",
    /// A step of keeping a file in the directory failed, whichever it was and whatever the system
    /// said, but for a volume with no room.
    Unkept => "A file could not be kept in the data directory, as where its path cannot be searched, leads through a file or to a link whose target is gone, or holds nothing where no directory can be made; where the directory cannot be written, as one that another user owns, or cannot be read and does not yet keep the file that a start locks there, `token` or `lock`; or where its volume takes no writes or no hard links.",
    /// Group or others may write to the directory.
    Shared => "Group or others may write to the data directory.",
    /// Another user owns the directory.
    Foreign => "Another user owns the data directory.",
    /// The file that a start locks is a link, or was replaced as it was read.
    Link => "The file that a start locks in the data directory, `token` or `lock`, is a link, or was replaced as it was read.",
    /// The file's name holds no regular file.
    Unusual => "The file that a start locks in the data directory, `token` or `lock`, is not a regular file.",
    /// Another user owns the file.
    Planted => "The file that a start locks in the data directory, `token` or `lock`, belongs to another user.",
    /// The file grants group or others access.
    Exposed => "The file that a start locks in the data directory, `token` or `lock`, is open to group or others.",
    /// The file is there and could not be read.
    Unreadable => "The file that a start locks in the data directory, `token` or `lock`, could not be read.",
    /// The token's file holds no development token.
    Spoilt => "The data directory's file `token` holds no development token.",
    /// The store keeps a time ahead of the system's clock, which the start runs on.
    Ahead => "The start runs on the system's clock, and the store keeps a time ahead of it, as one in a directory served with `--clock held` may.",
}
