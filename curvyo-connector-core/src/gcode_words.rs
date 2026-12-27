//! The words of one G-code line.

/// Comments (`;` and `( )`), spaces, tabs and a carriage return removed, upper case.
pub(crate) fn strip(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_paren = false;
    for c in line.chars() {
        if in_paren {
            in_paren = c != ')';
        } else if c == '(' {
            in_paren = true;
        } else if c == ';' {
            break;
        } else if !matches!(c, ' ' | '\t' | '\r') {
            out.push(c.to_ascii_uppercase());
        }
    }
    out
}

/// A plain decimal number: optional sign, digits, optional fraction; nothing else.
pub(crate) fn number(text: &str) -> Option<f64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let plain = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let ok = plain(whole) && plain(fraction) && !(whole.is_empty() && fraction.is_empty());
    ok.then(|| text.parse().ok()).flatten()
}

/// The words of a stripped line: a letter and the number after it.
pub(crate) fn words(line: &str) -> Option<Vec<(char, &str)>> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(letter) = rest.chars().next() {
        if !letter.is_ascii_alphabetic() {
            return None;
        }
        let tail = &rest[1..];
        let end = tail
            .find(|c: char| c.is_ascii_alphabetic())
            .unwrap_or(tail.len());
        out.push((letter, &tail[..end]));
        rest = &tail[end..];
    }
    Some(out)
}

/// The pin and the value (0 to 100) an output word of one line sets (`specs/bkdk` S2b-C13): `M62`
/// and `M64` give 100, `M63` and `M65` give 0 (`P<n>`), `M67` and `M68` give their `Q` rounded
/// to a whole percent and held to 100 (`E<n> Q<q>`). Any other line, a word with a missing,
/// fractional or negative number, or more words than the output word names, gives `None`.
#[must_use]
pub fn pin_word(line: &str) -> Option<(u32, u8)> {
    pin_word_kind(line).map(|(pin, value, _)| (pin, value))
}

/// [`pin_word`] and whether the word is an analog one (`M67`, `M68`).
#[must_use]
pub fn pin_word_kind(line: &str) -> Option<(u32, u8, bool)> {
    let stripped = strip(line);
    let list = words(&stripped)?;
    let get = |letter: char| list.iter().find(|(l, _)| *l == letter).map(|(_, v)| *v);
    let whole = |text: Option<&str>| -> Option<u32> {
        let n = number(text?)?;
        // invariant: a whole number from 0 to under a million, checked just before
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = (n >= 0.0 && n.fract().abs() < 1e-9 && n < 1e6).then_some(n as u32);
        whole
    };
    match (whole(get('M'))?, list.len()) {
        (code @ 62..=65, 2) => Some((whole(get('P'))?, if code % 2 == 0 { 100 } else { 0 }, false)),
        (67 | 68, 3) => {
            let pin = whole(get('E'))?;
            let level = number(get('Q')?)?.round().clamp(0.0, 100.0);
            // invariant: held to 0 to 100 on the line above
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let level = level as u8;
            Some((pin, level, true))
        }
        _ => None,
    }
}

#[cfg(test)]
mod pin_word_tests {
    use super::pin_word;

    #[test]
    fn digital_words_give_100_or_0_for_their_pin() {
        assert_eq!(pin_word("M62 P3"), Some((3, 100)));
        assert_eq!(pin_word("M64 P0"), Some((0, 100)));
        assert_eq!(pin_word("M63 P3"), Some((3, 0)));
        assert_eq!(pin_word("m65p15"), Some((15, 0)));
        assert_eq!(pin_word("M62 P3 (relay on)"), Some((3, 100)));
    }

    #[test]
    fn analog_words_give_their_q_in_whole_percent() {
        assert_eq!(pin_word("M67 E1 Q50"), Some((1, 50)));
        assert_eq!(pin_word("M68 E0 Q0"), Some((0, 0)));
        assert_eq!(pin_word("M68 E2 Q49.6"), Some((2, 50)));
        assert_eq!(pin_word("M67 E2 Q130"), Some((2, 100)));
    }

    #[test]
    fn anything_else_is_not_a_pin_word() {
        for line in [
            "",
            "M3 S1000",
            "G1 X1",
            "M62",
            "M62 P",
            "M62 P-1",
            "M62 P1.5",
            "M67 E1",
            "M67 Q5",
            "M68 P1 Q5",
            "M62 P3 X1",
            "M6 P3",
            "M62.1 P3",
            "M66 P3",
        ] {
            assert_eq!(pin_word(line), None, "{line:?}");
        }
    }
}
