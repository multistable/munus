// SPDX-License-Identifier: Apache-2.0
//! The copy as it is written: a write the system fails is answered by why, `full` where the
//! volume or the quota has no room, `unwritable` otherwise.

use std::io::{self, Write};

use super::Counted;
use crate::{Error, Uncopied};

/// A file whose every write the system fails with `kind`.
struct Failing(io::ErrorKind);

impl Write for Failing {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(self.0.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Returns the refusal that a copy written to a file failing with `kind` is answered with.
fn met(kind: io::ErrorKind) -> Option<Error> {
    let mut counted = Counted {
        file: Failing(kind),
        bytes: 0,
        hash: hmac_sha256::Hash::new(),
        failed: None,
    };
    assert!(counted.write_all(b"a copy").is_err());
    assert_eq!(counted.bytes, 0);
    counted.met()
}

/// A write the system fails for want of room is `full`, by the volume or by the quota; one it
/// fails otherwise is `unwritable`.
///
/// Scenario: a copy written to a file whose writes the system fails with `StorageFull`, then
/// `QuotaExceeded`, then `PermissionDenied`.
///
/// Expected behavior:
/// - the first two are answered `full`, and the third `unwritable`; none counts a byte.
#[test]
fn a_write_failed_for_want_of_room_is_full_and_any_other_unwritable() {
    let full = Some(Error::Uncopied(Some(Uncopied::Full)));
    let unwritable = Some(Error::Uncopied(Some(Uncopied::Unwritable)));

    let said = [
        met(io::ErrorKind::StorageFull),
        met(io::ErrorKind::QuotaExceeded),
        met(io::ErrorKind::PermissionDenied),
    ];

    assert_eq!(said, [full.clone(), full, unwritable]);
}
