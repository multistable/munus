// SPDX-License-Identifier: Apache-2.0
//! A backup of the store kept in memory, as a sink its backup writes and a supply its restore
//! reads back once.

use store::{Error, Sink, Supply};

/// A backup kept in memory, which a restore reads back once.
#[derive(Default)]
pub struct Kept {
    bytes: Vec<u8>,
    read: bool,
}

impl Sink for Kept {
    fn write(
        &mut self,
        chunk: &[u8],
    ) -> impl Future<Output = Result<(), Error>> + std::marker::Send {
        self.bytes.extend_from_slice(chunk);
        std::future::ready(Ok(()))
    }
}

impl Supply for Kept {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + std::marker::Send {
        let chunk = (!self.read).then(|| self.bytes.clone());
        self.read = true;
        std::future::ready(Ok(chunk))
    }
}
