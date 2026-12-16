//! Crockford's base-32 alphabet and how a typed symbol reads.

/// Crockford's base-32 alphabet: digits and capitals without I, L, O and U.
pub(crate) const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The symbol of a 5-bit value (only its low 5 bits count).
pub(crate) fn symbol(value: u8) -> char {
    char::from(ALPHABET[usize::from(value & 31)])
}

/// The value of one typed character, with Crockford's folding: case is folded, I and L read as
/// 1 and O as 0; U and every other character have none.
pub(crate) fn symbol_value(character: char) -> Option<u8> {
    let folded = match character.to_ascii_uppercase() {
        'I' | 'L' => '1',
        'O' => '0',
        other => other,
    };
    let byte = u8::try_from(folded).ok()?;
    ALPHABET
        .iter()
        .position(|&symbol| symbol == byte)
        .and_then(|index| u8::try_from(index).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_symbol_reads_back_and_look_alikes_fold() {
        for value in 0..32 {
            assert_eq!(symbol_value(symbol(value)), Some(value));
            assert_eq!(
                symbol_value(symbol(value).to_ascii_lowercase()),
                Some(value)
            );
        }
        assert_eq!(symbol_value('i'), Some(1));
        assert_eq!(symbol_value('L'), Some(1));
        assert_eq!(symbol_value('o'), Some(0));
        for refused in ['U', 'u', '!', 'Ä', '-', ' '] {
            assert_eq!(symbol_value(refused), None, "{refused}");
        }
    }
}
