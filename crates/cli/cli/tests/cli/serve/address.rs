// SPDX-License-Identifier: Apache-2.0
//! Where a development server with no data directory keeps its token, on a real file system: with a
//! data directory's modes and checks, used again by the next start, replaced where another start
//! kept its own since, and removed with its directory. What a start does with it, and when, is the
//! program's tests' (`crates/hosts/munus/tests/munus/serve/started/found.rs`).

use std::fs::{self, File, Metadata};
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use munus_cli::serve::{Address, Files, SystemFiles, Token};
use munus_cli::{Error, Unkept};

use super::fresh;
use super::kept::{KEPT, file, mode, state};
use crate::planted::Failed;

/// Returns the state directory of the test `name`, which does not exist, and where it keeps the
/// token of the server at `127.0.0.1:4242`.
fn address(name: &str) -> Result<(PathBuf, Address), Failed> {
    let folder = fresh(name)?;
    let at = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 4242);
    let address = Address::of(&folder, at);
    Ok((folder, address))
}

/// Returns the token the tests keep.
fn token() -> Result<Token, Failed> {
    Ok(Token::read(KEPT).ok_or("a token")?)
}

/// A file system where the flush of a directory fails, after the link.
struct Unflushed;

impl Files for Unflushed {
    fn flush(&self, _: &File) -> io::Result<()> {
        Err(io::ErrorKind::Other.into())
    }
}

/// A file system where each directory is another user's, and each file the test's own.
struct Foreign;

impl Files for Foreign {
    fn owner(&self, _: &Path, found: &Metadata) -> u32 {
        found.uid() + u32::from(found.is_dir())
    }
}

/// A token is kept for its address owner only, and read there again; where nothing is kept, reading
/// makes nothing.
///
/// Scenario: a state directory that does not exist; what it keeps for `127.0.0.1:4242` read, a
/// token kept there twice, and read again.
///
/// Expected behavior:
/// - none is read at first, and no directory is made;
/// - then `servers` and `servers/127.0.0.1-4242` are `0700`, its file `token` `0600` and whole, and
///   no draft is beside it;
/// - the token read is the one kept.
#[test]
fn a_token_is_kept_for_its_address_owner_only_and_read_again() -> Result<(), Failed> {
    let (folder, address) = address("address-kept")?;

    assert_eq!(address.token(&SystemFiles), None);
    assert!(!folder.exists());
    for _ in 0..2 {
        address.keep(&SystemFiles, &token()?)?;
        assert_eq!(
            state(&folder)?,
            [
                "servers directory 700".to_owned(),
                "servers/127.0.0.1-4242 directory 700".to_owned(),
                format!(
                    "servers/127.0.0.1-4242/token file 600 {:?}",
                    format!("{KEPT}\n")
                ),
            ]
        );
    }
    assert_eq!(address.token(&SystemFiles), Some(token()?));
    Ok(())
}

/// A token another start kept since is replaced by the one of the server that holds the address,
/// and one that stands whole is kept though its directory's flush failed.
///
/// Scenario: another token kept for the address, then a token kept there; and, in a state directory
/// of its own, a token kept through a file system whose flush of a directory fails.
///
/// Expected behavior:
/// - each is kept without an error, and read there again.
#[test]
fn the_token_of_the_server_that_holds_the_address_is_the_one_kept() -> Result<(), Failed> {
    let (_, replaced) = address("address-replaced")?;
    let other = Token::read("dev_ffffffffffffffffffffffffffffffff").ok_or("a token")?;
    replaced.keep(&SystemFiles, &other)?;
    replaced.keep(&SystemFiles, &token()?)?;
    assert_eq!(replaced.token(&SystemFiles), Some(token()?));

    let (_, unflushed) = address("address-unflushed")?;
    unflushed.keep(&Unflushed, &token()?)?;
    assert_eq!(unflushed.token(&SystemFiles), Some(token()?));
    Ok(())
}

/// What another user could read or change is neither used again nor written over.
///
/// Scenario: a token kept for the address, sound, whose file then grants the group a read; then one
/// whose directory the group may write; each read, and another token kept there.
///
/// Expected behavior:
/// - none is read;
/// - the keep fails, `Unkept::Exposed` and `Unkept::Shared`, and leaves what was there.
#[test]
fn what_another_user_could_read_is_neither_used_nor_written_over() -> Result<(), Failed> {
    for (name, bits, folder_bits, why) in [
        ("address-exposed", 0o640, 0o700, Unkept::Exposed),
        ("address-shared", 0o600, 0o770, Unkept::Shared),
    ] {
        let (folder, address) = address(name)?;
        fs::create_dir_all(address.directory())?;
        file(&address.directory().join("token"), KEPT, bits)?;
        mode(address.directory(), folder_bits)?;
        let before = state(&folder)?;

        assert_eq!(address.token(&SystemFiles), None, "{name}");
        let other = Token::read("dev_ffffffffffffffffffffffffffffffff").ok_or("a token")?;
        assert_eq!(
            address.keep(&SystemFiles, &other),
            Err(Error::Kept(why)),
            "{name}"
        );
        assert_eq!(state(&folder)?, before, "{name}");
    }
    Ok(())
}

/// A token in a directory of another user, who can put any token there, is neither used again nor
/// written over, sound as it is and the test's own.
///
/// Scenario: a token kept for the address; then, through a file system where the directory is
/// another user's and the file is not, it is read, and another token is kept there.
///
/// Expected behavior:
/// - none is read;
/// - the keep fails, `Unkept::Foreign`, and leaves what was there.
#[test]
fn a_token_in_another_user_s_directory_is_neither_used_nor_written_over() -> Result<(), Failed> {
    let (folder, address) = address("address-foreign")?;
    address.keep(&SystemFiles, &token()?)?;
    let before = state(&folder)?;

    assert_eq!(address.token(&Foreign), None);
    let other = Token::read("dev_ffffffffffffffffffffffffffffffff").ok_or("a token")?;
    assert_eq!(
        address.keep(&Foreign, &other),
        Err(Error::Kept(Unkept::Foreign))
    );
    assert_eq!(state(&folder)?, before);
    Ok(())
}

/// A token is removed with the directory it leaves empty, and with nothing else.
///
/// Scenario: a token kept for the address removed twice; one whose directory holds a file more; one
/// where no state directory is; and a directory where the token's file would be.
///
/// Expected behavior:
/// - the first leaves `servers` empty, and the second removal does nothing;
/// - the file more stays, with its directory;
/// - where nothing is kept, the removal does nothing;
/// - the directory is left, and the removal fails.
#[test]
fn a_token_is_removed_with_the_directory_it_leaves_empty() -> Result<(), Failed> {
    let (folder, once) = address("address-removed")?;
    once.keep(&SystemFiles, &token()?)?;
    once.remove()?;
    once.remove()?;
    assert_eq!(state(&folder)?, ["servers directory 700"]);

    let (_, more) = address("address-more")?;
    more.keep(&SystemFiles, &token()?)?;
    file(&more.directory().join("more"), "more", 0o600)?;
    more.remove()?;
    assert_eq!(state(more.directory())?, [r#"more file 600 "more""#]);

    let (missing, none) = address("address-missing")?;
    none.remove()?;
    assert!(!missing.exists());

    let (_, odd) = address("address-odd")?;
    fs::create_dir_all(odd.directory().join("token"))?;
    assert!(odd.remove().is_err());
    assert!(odd.directory().join("token").is_dir());
    Ok(())
}
