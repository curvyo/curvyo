//! The G-code line rule of the `CutcutGo` file (`specs/0159-cutting-plotter` criterion 86, `0161`
//! criterion 13, `adrs.md` PL28): numbers with at most 3 decimals and comments without the
//! characters a controller would act on. A copy of `curvyo-cnc-core`'s `gcode/text.rs` by design
//! (ADR 0097 decision 2); the connector's line check guards both through their goldens.

/// The longest line written (the connector's check, `0127`).
pub const MAX_LINE: usize = 79;

/// `um` micrometres as mm with at most 3 decimals, no trailing zeros and `0` for zero.
pub(crate) fn number(um: i64) -> String {
    let sign = if um < 0 { "-" } else { "" };
    let a = um.unsigned_abs();
    let frac = format!("{:03}", a % 1000);
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        format!("{sign}{}", a / 1000)
    } else {
        format!("{sign}{}.{frac}", a / 1000)
    }
}

/// A comment line of `text`: every character GRBL would act on (`(`, `)`, `?`, `!`, `~`, `%`,
/// `;`) or that is not plain ASCII becomes `_`, cut to fit [`MAX_LINE`].
pub(crate) fn comment(text: &str) -> String {
    let clean: String = text
        .chars()
        .map(|c| match c {
            '(' | ')' | '?' | '!' | '~' | '%' | ';' => '_',
            c if (' '..='}').contains(&c) => c,
            _ => '_',
        })
        .take(MAX_LINE - 2)
        .collect();
    format!("({clean})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_comments_keep_the_line_rule() {
        assert_eq!(number(1_588), "1.588");
        assert_eq!(number(-2_500), "-2.5");
        assert_eq!(number(10_000), "10");
        assert_eq!(number(0), "0");
        assert_eq!(comment("Cut (1) ä"), "(Cut _1_ _)");
        assert_eq!(comment(&"x".repeat(100)).len(), MAX_LINE);
    }
}
