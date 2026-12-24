//! The line rule of every dialect (`specs/0161-cnc-output` criteria 13 and 85): numbers with at
//! most 3 decimals and comments without the characters a controller would act on.

use std::fmt::Write as _;

use super::rules::CommentStyle;

/// The longest line written (the connector's check, `0127`).
pub const MAX_LINE: usize = 79;

/// `value` in mm on the written micrometre grid (3 decimals), half away from zero.
pub(super) fn micrometres(value: f64) -> i64 {
    // invariant: machine coordinates in µm are far below 2^53
    #[allow(clippy::cast_possible_truncation)]
    let um = (value * 1000.0).round() as i64;
    um
}

/// Appends `um` micrometres as mm with at most 3 decimals, no trailing zeros, no exponent and
/// `0` for zero: without a float formatter, as a file holds hundreds of thousands of numbers.
pub(super) fn push_micrometres(out: &mut String, um: i64) {
    if um < 0 {
        out.push('-');
    }
    let a = um.unsigned_abs();
    let _ = write!(out, "{}", a / 1000);
    let frac = a % 1000;
    if frac != 0 {
        let digit = |d: u64| char::from(b'0' + u8::try_from(d % 10).unwrap_or(0));
        out.push('.');
        out.push(digit(frac / 100));
        if !frac.is_multiple_of(100) {
            out.push(digit(frac / 10));
            if !frac.is_multiple_of(10) {
                out.push(digit(frac));
            }
        }
    }
}

/// `value` with at most 3 decimals, no trailing zeros, no exponent, `-0` as `0`.
#[must_use]
pub fn number(value: f64) -> String {
    let mut out = String::new();
    push_micrometres(&mut out, micrometres(value));
    out
}

/// `value` as the controller reads it back from [`number`]: the arc fit rounds with it, so a
/// written arc is the fitted one (`adrs.md` CN34).
#[must_use]
pub fn written(value: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)] // exact: micrometres far below 2^53
    let mm = micrometres(value) as f64 / 1000.0;
    mm
}

/// A comment line of `text`: every character GRBL would act on (`(`, `)`, `?`, `!`, `~`, `%`,
/// `;`) or that is not plain ASCII becomes `_`, cut to fit [`MAX_LINE`] (CN27).
#[must_use]
pub fn comment(style: CommentStyle, text: &str) -> String {
    let clean: String = text
        .chars()
        .map(|c| match c {
            '(' | ')' | '?' | '!' | '~' | '%' | ';' => '_',
            c if (' '..='}').contains(&c) => c,
            _ => '_',
        })
        .take(MAX_LINE - 2)
        .collect();
    match style {
        CommentStyle::Parens => format!("({clean})"),
        CommentStyle::Semicolon => format!(";{clean}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_at_most_three_decimals_and_no_negative_zero() {
        assert_eq!(number(1.587_54), "1.588");
        assert_eq!(number(-0.000_1), "0");
        assert_eq!(number(10.0), "10");
        assert_eq!(number(-2.5), "-2.5");
        assert_eq!(number(1e-7), "0");
        assert_eq!(number(123_456.0), "123456");
        assert_eq!(number(0.05), "0.05");
        assert_eq!(number(-0.007), "-0.007");
        assert_eq!(number(3.1), "3.1");
        assert_eq!(written(1.587_54), 1.588);
    }

    #[test]
    fn comments_lose_what_grbl_would_act_on() {
        let line = comment(
            CommentStyle::Parens,
            &format!("Page (a)? ~!% {}", "x".repeat(100)),
        );
        assert!(line.len() <= MAX_LINE);
        assert!(line.starts_with("(Page _a__ ___ x"));
    }

    #[test]
    fn c18_a_semicolon_comment_is_cleaned_and_cut_like_a_parenthesis_one() {
        let line = comment(
            CommentStyle::Semicolon,
            &format!("T1: a;b (c) {}", "x".repeat(100)),
        );
        assert!(line.len() <= MAX_LINE);
        assert!(line.starts_with(";T1: a_b _c_ x"));
        assert!(!line[1..].contains([';', '(', ')']));
    }
}
