// SPDX-License-Identifier: Apache-2.0
//! The text of a JavaScript string literal, as the language reads it: its quotes removed and its
//! escapes decoded. A TypeScript test is named by such a string, and Node names its case by the
//! text, so that a name written `'it\'s'` is the case `it's`.

/// Returns the text of `literal`, a string written between `'` or `"`: each escape decoded as
/// JavaScript decodes it, a line continuation dropped, and a surrogate that pairs with none read
/// as U+FFFD.
#[must_use]
pub fn decoded(literal: &str) -> String {
    let mut inner = literal.chars();
    inner.next();
    inner.next_back();
    let mut text = String::new();
    let mut chars = inner.as_str().chars().peekable();
    let mut high: Option<u32> = None;
    while let Some(character) = chars.next() {
        let unit = if character == '\\' {
            escape(&mut chars)
        } else {
            Unit::Char(character)
        };
        match (high.take(), unit) {
            (Some(first), Unit::Code(low)) if (0xDC00..0xE000).contains(&low) => {
                let code = 0x10000 + ((first - 0xD800) << 10) + (low - 0xDC00);
                text.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            (pending, unit) => {
                if pending.is_some() {
                    text.push(char::REPLACEMENT_CHARACTER);
                }
                match unit {
                    Unit::Code(code) if (0xD800..0xDC00).contains(&code) => high = Some(code),
                    Unit::Code(code) => {
                        text.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
                    }
                    Unit::Char(character) => text.push(character),
                    Unit::Nothing => {}
                }
            }
        }
    }
    if high.is_some() {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    text
}

/// What one escape gives.
enum Unit {
    /// A character, as written or named by a letter.
    Char(char),
    /// A code given by its digits, which may be half of a pair of surrogates.
    Code(u32),
    /// Nothing: a line continuation.
    Nothing,
}

/// Reads the escape after a `\` from `chars`.
fn escape(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Unit {
    let Some(character) = chars.next() else {
        return Unit::Char('\\');
    };
    match character {
        'n' => Unit::Char('\n'),
        'r' => Unit::Char('\r'),
        't' => Unit::Char('\t'),
        'b' => Unit::Char('\u{8}'),
        'f' => Unit::Char('\u{c}'),
        'v' => Unit::Char('\u{b}'),
        '0' if !chars.peek().is_some_and(char::is_ascii_digit) => Unit::Char('\0'),
        'x' => digits(chars, 2),
        'u' if chars.peek() == Some(&'{') => {
            chars.next();
            let hex: String = chars.by_ref().take_while(|&digit| digit != '}').collect();
            u32::from_str_radix(&hex, 16)
                .map_or(Unit::Char(char::REPLACEMENT_CHARACTER), Unit::Code)
        }
        'u' => digits(chars, 4),
        '\r' => {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            Unit::Nothing
        }
        '\n' | '\u{2028}' | '\u{2029}' => Unit::Nothing,
        other => Unit::Char(other),
    }
}

/// Reads `count` hexadecimal digits from `chars` as one code.
fn digits(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, count: usize) -> Unit {
    let hex: String = chars.by_ref().take(count).collect();
    u32::from_str_radix(&hex, 16).map_or(Unit::Char(char::REPLACEMENT_CHARACTER), Unit::Code)
}

#[cfg(test)]
mod tests {
    use super::decoded;

    /// Each escape of a string is decoded as JavaScript decodes it.
    ///
    /// Scenario: string literals as a TypeScript test names itself, each with one form of escape:
    /// a quote, a backslash, a tab, a newline, a backspace, a form feed, a vertical tab, four and
    /// two hexadecimal digits, U+2028 by its digits, a code point in braces, a pair of surrogates,
    /// a line continuation by a newline and by a raw U+2028, `\0`, and an escape of a plain
    /// letter.
    ///
    /// Expected behavior:
    /// - each gives the text the language reads, its quotes removed.
    #[test]
    fn each_escape_of_a_string_is_decoded_as_javascript_decodes_it() {
        let cases = [
            (r"'it\'s'", "it's"),
            (r#""a \"b\" c""#, "a \"b\" c"),
            (r#""back\\slash""#, "back\\slash"),
            (r#""a\tb""#, "a\tb"),
            (r#""a\nb""#, "a\nb"),
            (r#""a\bb""#, "a\u{8}b"),
            (r#""a\fb""#, "a\u{c}b"),
            (r#""a\vb""#, "a\u{b}b"),
            (r#""a\u2028b""#, "a\u{2028}b"),
            ("\"a\\\u{2028}b\"", "ab"),
            (r#""\u00e9""#, "é"),
            (r#""\x41""#, "A"),
            (r#""\u{1F600}""#, "\u{1F600}"),
            (r#""\uD83D\uDE00""#, "\u{1F600}"),
            ("\"a\\\nb\"", "ab"),
            (r#""\0""#, "\0"),
            (r#""\q""#, "q"),
            (r#""plain words""#, "plain words"),
        ];

        for (literal, text) in cases {
            assert_eq!(decoded(literal), text, "{literal}");
        }
    }

    /// A surrogate that pairs with none is read as U+FFFD.
    ///
    /// Scenario: a string that holds a high surrogate followed by a letter, and one that ends with
    /// a high surrogate.
    ///
    /// Expected behavior:
    /// - each surrogate is U+FFFD, and the letter is kept.
    #[test]
    fn a_surrogate_that_pairs_with_none_is_read_as_the_replacement_character() {
        assert_eq!(decoded(r#""\uD83Dx""#), "\u{FFFD}x");
        assert_eq!(decoded(r#""a\uD83D""#), "a\u{FFFD}");
    }
}
