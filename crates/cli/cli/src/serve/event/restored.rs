// SPDX-License-Identifier: Apache-2.0
//! What the log says of a restore a start recorded, `restore.recorded`: the space, where the
//! restore's own entry stands, and how many holds it ended.

use serde_json::{Map, Value, json};

/// A restore of the space's store that a start recorded before it listened, as
/// `restore.recorded` says it: the space; the generation the restore's own entry begins, and that
/// entry's revision; and how many holds it ended, each an entry of its own after it.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Event, Recorded};
///
/// let recorded = Recorded { space: "dev".to_owned(), generation: 2, revision: 5, ended: 1 };
/// let line = Event::RestoreRecorded(recorded).line().unwrap();
/// assert_eq!(
///     line,
///     r#"{"event":"restore.recorded","level":"info","space":"dev","generation":"2","revision":"5","ended":"1"}"#
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    /// The space.
    pub space: String,
    /// The generation the restore's own entry begins.
    pub generation: u64,
    /// The revision of the restore's own entry.
    pub revision: u64,
    /// How many holds the restore ended.
    pub ended: u64,
}

impl Recorded {
    /// Writes its fields into `value`, in their order, each whole number of 64 bits as text.
    pub(super) fn fields(&self, value: &mut Map<String, Value>) {
        value.insert("space".to_owned(), json!(self.space));
        value.insert("generation".to_owned(), json!(self.generation.to_string()));
        value.insert("revision".to_owned(), json!(self.revision.to_string()));
        value.insert("ended".to_owned(), json!(self.ended.to_string()));
    }
}
