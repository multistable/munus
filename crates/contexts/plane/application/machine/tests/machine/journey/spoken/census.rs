// SPDX-License-Identifier: Apache-2.0
//! The census of the kernel's refusal codes: every code its sources refuse an act or a signal with,
//! read from them where they stand beside this crate, each of which the wire's registry words
//! (`speak::worded`), so that no refusal of the plane answers `not_built` for want of a word; but
//! one, whose words name what the call gave.

use std::path::{Path, PathBuf};

use munus_machine::speak::worded;

/// The kernel's sources, beside this crate.
fn kernel() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../domain/kernel/src")
}

/// Every source file under `folder`, in the order of their paths.
fn sources(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    found
}

/// What `text` holds from the bracket at `at`, `(` or `{`, to the one that closes it; none where
/// none stands there.
fn bracketed(text: &str, at: usize) -> Option<&str> {
    let from = text.get(at..)?;
    let (open, close) = if from.starts_with('(') {
        ('(', ')')
    } else {
        ('{', '}')
    };
    let mut depth = 0_usize;
    for (offset, letter) in from.char_indices() {
        if letter == open {
            depth += 1;
        } else if letter == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return from.get(..=offset);
            }
        }
    }
    Some(from)
}

/// Each string `text` holds that reads as a code: lower-case letters and underscores, a letter first.
fn codes_in(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .filter(|word| {
            word.starts_with(|letter: char| letter.is_ascii_lowercase())
                && word
                    .chars()
                    .all(|letter| letter.is_ascii_lowercase() || letter == '_')
        })
        .map(str::to_owned)
        .collect()
}

/// Every code a source of the kernel refuses with: each string given to a call that makes a
/// refusal, `refused`, `refusal`, `refuse` or `missed`, or to a refusal's `code`; and each string a
/// function that names a refusal's code gives, `code`, `counts` or a `refused` that answers one.
fn census(source: &str) -> Vec<String> {
    let mut codes = Vec::new();
    for call in ["refused(", "refusal(", "refuse(", "missed(", "code: Name("] {
        for (at, _) in source.match_indices(call) {
            let defined = (source.get(..at)).is_some_and(|before| before.ends_with("fn "));
            if let (false, Some(given)) = (defined, bracketed(source, at + call.len() - 1)) {
                codes.extend(codes_in(given));
            }
        }
    }
    for named in ["fn code(", "fn counts(", "fn refused("] {
        for (at, _) in source.match_indices(named) {
            let body = (source.get(at..))
                .and_then(|rest| rest.find(['{', ';']))
                .filter(|found| {
                    source
                        .get(at + found..)
                        .is_some_and(|rest| rest.starts_with('{'))
                })
                .and_then(|found| bracketed(source, at + found));
            codes.extend(body.map_or_else(Vec::new, codes_in));
        }
    }
    codes
}

/// Every code the kernel refuses an act or a signal with is one the machine finds a reason for.
///
/// Scenario: every source of the kernel, read where it stands beside this crate, and the codes it
/// refuses with: each string given to a call that makes a refusal or to a refusal's `code`, and
/// each string a function that names a refusal's code gives (§8.1).
///
/// Expected behavior:
/// - the census finds the codes it is known to hold, `not_holder`, `rate`, `burst` and `full`
///   among them, so that it reads what it says;
/// - every code it finds is one the wire's registry words, but `malformed`: a cursor for what came
///   back alone is refused with it, in words that name its mark, where it is heard (§4.6).
#[test]
fn every_code_the_kernel_refuses_with_has_its_reason_on_the_wire() {
    let mut codes: Vec<String> = sources(&kernel())
        .iter()
        .flat_map(|path| census(&std::fs::read_to_string(path).unwrap()))
        .collect();
    codes.sort();
    codes.dedup();
    let missing: Vec<&String> = (codes.iter()).filter(|code| !worded(code)).collect();

    for known in ["not_holder", "rate", "burst", "full"] {
        assert!(codes.iter().any(|code| code == known), "{known}: {codes:?}");
    }
    assert_eq!(missing, ["malformed"]);
}
