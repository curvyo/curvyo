//! Criterion 62 of `specs/0170-qr-studio` (ADR 0109 decision 5).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::batch::{Counter, CounterError};

fn counter(start: i64, end: i64, step: i64, digits: u32) -> Counter {
    Counter {
        start,
        end,
        step,
        digits,
        prefix: String::new(),
        suffix: String::new(),
    }
}

#[test]
fn counts_values_and_the_last_value() {
    let c = counter(1, 10, 3, 0);
    assert_eq!(c.count(), Ok(4));
    let values: Vec<String> = (0..4).map(|i| c.value(i)).collect();
    assert_eq!(values, ["1", "4", "7", "10"]);
    let down = counter(10, -5, -5, 2);
    assert_eq!(
        (down.count(), down.value(2), down.value(3)),
        (Ok(4), "00".to_owned(), "-05".to_owned())
    );
}

#[test]
fn the_sign_comes_before_the_padding_and_after_the_prefix() {
    let c = Counter {
        prefix: "SN".into(),
        suffix: "/A".into(),
        ..counter(-7, 0, 1, 3)
    };
    assert_eq!(c.value(0), "SN-007/A");
}

#[test]
fn every_rule_has_its_error() {
    assert_eq!(counter(1, 2, 0, 0).count(), Err(CounterError::StepZero));
    assert_eq!(
        counter(2, 1, 1, 0).count(),
        Err(CounterError::StartBeyondEnd)
    );
    assert_eq!(
        counter(1, 10_002, 1, 0).count(),
        Err(CounterError::TooMany { limit: 10_000 })
    );
    assert_eq!(counter(1, 10_000, 1, 0).count(), Ok(10_000));
    assert_eq!(
        counter(0, 1_000_000_000_000_001, 1, 0).count(),
        Err(CounterError::OutOfRange("end"))
    );
    assert_eq!(
        counter(1, 2, 1, 19).count(),
        Err(CounterError::DigitsTooMany)
    );
    let long = "p".repeat(65);
    assert_eq!(
        Counter {
            prefix: long.clone(),
            ..counter(1, 2, 1, 0)
        }
        .count(),
        Err(CounterError::PrefixTooLong)
    );
    assert_eq!(
        Counter {
            suffix: long,
            ..counter(1, 2, 1, 0)
        }
        .count(),
        Err(CounterError::SuffixTooLong)
    );
}
