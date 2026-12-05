//! Criteria 63 and 71 of `specs/0170-qr-studio` (ADR 0109 decisions 6 and 7): the 100-row golden,
//! every error with its row and column, the delimiters, and what the writer writes parses back.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::batch::csv_write;
use curvyo_codes_core::batch::{Delimiter, RowIssue, Table, TableFault};
use proptest::prelude::*;
use serde_json::{Value, json};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/batch")
            .join(name),
    )
    .unwrap()
}

/// The table as the golden writes it.
fn as_json(table: &Table) -> Value {
    let rows: Vec<Value> = (0..table.row_count())
        .map(|i| {
            let row = table.row(i).unwrap();
            let cells: Vec<&str> = (0..table.column_count()).map(|c| row.cell(c)).collect();
            json!({"number": row.number(), "cells": cells})
        })
        .collect();
    let issues: Vec<Value> = table
        .issues()
        .iter()
        .map(|i| json!({"row": i.row, "issue": i.issue.id()}))
        .collect();
    json!({
        "delimiter": table.delimiter().id(),
        "header": table.header().collect::<Vec<_>>(),
        "rows": rows,
        "issues": issues,
    })
}

#[test]
fn the_hundred_row_golden_parses_byte_for_byte() {
    let table = Table::parse(&fixture("serials_100.csv")).unwrap();
    let golden: Value = serde_json::from_slice(&fixture("serials_100.json")).unwrap();
    assert_eq!(as_json(&table), golden);
    assert_eq!(table.row_count(), 100);
    assert_eq!(
        table.row(6).unwrap().cell(2),
        "Say \"hi\";\nsecond line",
        "quotes, delimiter and line break"
    );
    assert_eq!(
        table.row(11).unwrap().number(),
        13,
        "the blank record keeps its number"
    );
}

#[test]
fn the_same_bytes_parse_the_same_in_a_utf8_bom_and_crlf_dress() {
    let plain = Table::parse(&fixture("serials_100.csv")).unwrap();
    let mut dressed = vec![0xEF, 0xBB, 0xBF];
    // CRLF outside the quoted cell; the one quoted line break keeps its LF.
    let text = String::from_utf8(fixture("serials_100.csv"))
        .unwrap()
        .replace('\n', "\r\n")
        .replace("hi\"\";\r\nsecond", "hi\"\";\nsecond");
    dressed.extend_from_slice(text.as_bytes());
    let table = Table::parse(&dressed).unwrap();
    assert_eq!(as_json(&table), as_json(&plain));
}

#[test]
fn every_error_names_its_row_and_column() {
    let at = |bytes: &[u8]| {
        let e = Table::parse(bytes).unwrap_err();
        (e.fault, e.row, e.column)
    };
    assert_eq!(
        at(b"a;b\n1;2\n3;x\"y\n"),
        (TableFault::QuoteInField, Some(2), Some(2))
    );
    assert_eq!(
        at(b"a;b\n\"1\"x;2\n"),
        (TableFault::TextAfterQuote, Some(1), Some(1))
    );
    assert_eq!(
        at(b"a;b\n1;\"2\n3;4\n"),
        (TableFault::UnterminatedQuote, Some(1), Some(2))
    );
    assert_eq!(at(b"a;;c\n"), (TableFault::HeaderEmpty, Some(0), Some(2)));
    assert_eq!(
        at(b"a;b;a\n"),
        (TableFault::HeaderDuplicate, Some(0), Some(3))
    );
    assert_eq!(
        at(b"date;b\n"),
        (TableFault::HeaderReserved, Some(0), Some(1))
    );
    assert_eq!(at(b"a;b\n\xFF\xFE\n").0, TableFault::NotUtf8);
    assert_eq!(
        Table::parse(b"a;b\n\xC3\x28\n").unwrap_err().offset,
        Some(4)
    );
    assert_eq!(at(b"\xFF\xFEa\x00").0, TableFault::NotUtf8);
    assert_eq!(at(b"\n\n").0, TableFault::NoHeader);
}

#[test]
fn rows_with_fewer_or_more_cells() {
    let table = Table::parse(b"a;b;c\n1;2\n1;2;3;4\n1;2;3\n").unwrap();
    let issues: Vec<_> = table.issues().iter().map(|i| (i.row, i.issue)).collect();
    assert_eq!(issues, [(1, RowIssue::ShortRow), (2, RowIssue::LongRow)]);
    assert!(!RowIssue::ShortRow.is_error() && RowIssue::LongRow.is_error());
    assert_eq!(table.row(0).unwrap().cell(2), "");
}

#[test]
fn the_delimiter_is_the_most_frequent_outside_quotes_ties_in_order() {
    let found = |header: &[u8]| {
        let mut bytes = header.to_vec();
        bytes.push(b'\n');
        Table::parse(&bytes).unwrap().delimiter()
    };
    assert_eq!(found(b"a,b,c"), Delimiter::Comma);
    assert_eq!(found(b"a;b;c,d"), Delimiter::Semicolon);
    assert_eq!(found(b"a\tb;c"), Delimiter::Tab, "tab wins a tie");
    assert_eq!(
        found(b"a;b,c"),
        Delimiter::Semicolon,
        "; wins a tie with a comma"
    );
    assert_eq!(
        found(b"\"a,b,c\";d"),
        Delimiter::Semicolon,
        "commas in quotes do not count"
    );
    assert_eq!(found(b"name"), Delimiter::None);
}

#[test]
fn a_cell_over_the_field_limit_is_a_row_error_and_never_cut() {
    let long = "x".repeat(8193);
    let table = Table::parse(format!("a\n{long}\nok\n").as_bytes()).unwrap();
    assert_eq!(table.issues().len(), 1);
    assert_eq!(table.issues()[0].issue, RowIssue::CellTooLong);
    assert_eq!(table.row(0).unwrap().cell(0).len(), 8193);
}

proptest! {
    /// What the writer writes parses back to the same cells (formula-guarded where it guards).
    #[test]
    fn what_csv_write_writes_parses_back(rows in prop::collection::vec(("[ -~\u{e4}\u{f6}\u{fc}\u{20ac}\t\r\n]{0,20}", "[ -~\u{e4}\n,\"]{0,20}"), 0..12)) {
        let cells: Vec<[String; 2]> = rows.iter().map(|(a, b)| [a.clone(), b.clone()]).collect();
        let bytes = csv_write::write(&["a", "b"], cells.iter().map(|r| r.iter().map(String::as_str)));
        let table = Table::parse(&bytes).unwrap();
        prop_assert_eq!(table.row_count(), cells.len());
        let guard = |c: &str| if c.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{c}") } else { c.to_owned() };
        for (i, row) in cells.iter().enumerate() {
            let parsed = table.row(i).unwrap();
            prop_assert_eq!(parsed.cell(0), guard(&row[0]));
            prop_assert_eq!(parsed.cell(1), guard(&row[1]));
        }
    }
}
