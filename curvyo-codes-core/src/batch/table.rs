//! The CSV or TSV data source of a QR series: bytes to a header and rows of cells (RFC 4180, hand-written).

use std::ops::Range;

/// The most bytes of a table.
pub const MAX_BYTES: usize = 5_000_000;
/// The most data rows of a table.
pub const MAX_ROWS: usize = 10_000;
/// The most bytes of one cell (the limit of a text field).
pub const MAX_CELL_BYTES: usize = 8192;
/// The longest placeholder name.
pub const MAX_NAME_CHARS: usize = 64;

/// The separator between the cells of a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delimiter {
    /// A tab (TSV).
    Tab,
    /// A semicolon (German spreadsheet exports).
    Semicolon,
    /// A comma.
    Comma,
    /// None found: one column.
    None,
}

impl Delimiter {
    const fn byte(self) -> Option<u8> {
        match self {
            Self::Tab => Some(b'\t'),
            Self::Semicolon => Some(b';'),
            Self::Comma => Some(b','),
            Self::None => None,
        }
    }

    /// The stored and spoken name.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Tab => "tab",
            Self::Semicolon => "semicolon",
            Self::Comma => "comma",
            Self::None => "none",
        }
    }
}

/// What stops a table from loading (the previous table stays).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableFault {
    /// More than 5,000,000 bytes.
    TooLarge,
    /// A UTF-16 or UTF-32 byte-order mark, invalid UTF-8 or a NUL byte.
    NotUtf8,
    /// No record at all.
    NoHeader,
    /// A header cell that is empty.
    HeaderEmpty,
    /// A header name used twice.
    HeaderDuplicate,
    /// A header name `serial` or `date`.
    HeaderReserved,
    /// A header name with a brace, a control character or more than 64 characters.
    HeaderBadName,
    /// More than 10,000 data rows.
    TooManyRows,
    /// Text after the closing quote of a cell.
    TextAfterQuote,
    /// A quote inside an unquoted cell.
    QuoteInField,
    /// A quote that is never closed.
    UnterminatedQuote,
}

impl TableFault {
    /// The stable id of the fault.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::NotUtf8 => "not_utf8",
            Self::NoHeader => "no_header",
            Self::HeaderEmpty => "header_empty",
            Self::HeaderDuplicate => "header_duplicate",
            Self::HeaderReserved => "header_reserved",
            Self::HeaderBadName => "header_bad_name",
            Self::TooManyRows => "too_many_rows",
            Self::TextAfterQuote => "text_after_quote",
            Self::QuoteInField => "quote_in_field",
            Self::UnterminatedQuote => "unterminated_quote",
        }
    }
}

/// A fault with where it is: the row (the header is row 0), the column (1 based) or the byte offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{}", .fault.id())]
pub struct TableError {
    /// What is wrong.
    pub fault: TableFault,
    /// The row, the header being 0.
    pub row: Option<u32>,
    /// The column, 1 based.
    pub column: Option<u32>,
    /// The byte offset of the first bad byte (`not_utf8`).
    pub offset: Option<usize>,
}

impl TableError {
    const fn at(fault: TableFault, row: u32, column: u32) -> Self {
        Self {
            fault,
            row: Some(row),
            column: Some(column),
            offset: None,
        }
    }

    const fn plain(fault: TableFault) -> Self {
        Self {
            fault,
            row: None,
            column: None,
            offset: None,
        }
    }
}

/// What is wrong with one row, short of refusing the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowIssue {
    /// Fewer cells than the header; the rest read as empty (a warning).
    ShortRow,
    /// More cells than the header (an error).
    LongRow,
    /// A cell over 8,192 bytes (an error).
    CellTooLong,
}

impl RowIssue {
    /// Whether the row cannot be built.
    #[must_use]
    pub const fn is_error(self) -> bool {
        !matches!(self, Self::ShortRow)
    }

    /// The stable id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::ShortRow => "short_row",
            Self::LongRow => "long_row",
            Self::CellTooLong => "cell_too_long",
        }
    }
}

/// A row problem with its row number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableIssue {
    /// The row number, the header being 0.
    pub row: u32,
    /// What is wrong.
    pub issue: RowIssue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RowRecord {
    number: u32,
    cells: Range<u32>,
}

/// A parsed table: the text of every cell once, and ranges into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    text: String,
    ranges: Vec<(u32, u32)>,
    columns: usize,
    rows: Vec<RowRecord>,
    issues: Vec<TableIssue>,
    delimiter: Delimiter,
}

/// One data row.
#[derive(Debug, Clone, Copy)]
pub struct RowView<'a> {
    table: &'a Table,
    record: &'a RowRecord,
}

impl<'a> RowView<'a> {
    /// The row number, the header being 0, blank records counted.
    #[must_use]
    pub const fn number(&self) -> u32 {
        self.record.number
    }

    /// The cell of column `column` (0 based); empty when the row is shorter.
    #[must_use]
    pub fn cell(&self, column: usize) -> &'a str {
        let at = self.record.cells.start as usize + column;
        if at >= self.record.cells.end as usize {
            return "";
        }
        let (from, to) = self.table.ranges[at];
        &self.table.text[from as usize..to as usize]
    }
}

impl Table {
    /// Parses `bytes`.
    ///
    /// # Errors
    /// The first file-level fault: the load is refused and the previous table stays.
    pub fn parse(bytes: &[u8]) -> Result<Self, TableError> {
        if bytes.len() > MAX_BYTES {
            return Err(TableError::plain(TableFault::TooLarge));
        }
        let input = decode(bytes)?;
        let delimiter = detect(input);
        let mut parser = Parser {
            input: input.as_bytes(),
            at: 0,
            delimiter: delimiter.byte(),
            text: String::new(),
            ranges: Vec::new(),
        };
        // The header: the first non-blank record.
        parser.skip_blank();
        if parser.at >= parser.input.len() {
            return Err(TableError::plain(TableFault::NoHeader));
        }
        let header = parser.record(0)?;
        let columns = header.len();
        check_header(&parser, &header)?;
        // The names are kept trimmed: the ranges of the header narrow to them.
        for (range, (from, to)) in parser.ranges.iter_mut().zip(&header) {
            let name = &parser.text[*from as usize..*to as usize];
            let lead = name.len() - name.trim_start_matches([' ', '\t']).len();
            let trimmed = name.trim_matches([' ', '\t']).len();
            *range = (*from + to_u32(lead), *from + to_u32(lead + trimmed));
        }
        let mut rows = Vec::new();
        let mut issues = Vec::new();
        let mut number = 0_u32;
        while parser.at < parser.input.len() {
            number += 1;
            if parser.blank_record() {
                continue;
            }
            if rows.len() >= MAX_ROWS {
                return Err(TableError::at(TableFault::TooManyRows, number, 1));
            }
            let first = u32::try_from(parser.ranges.len()).unwrap_or(u32::MAX);
            let cells = parser.record(number)?;
            let cells_range = first..first + u32::try_from(cells.len()).unwrap_or(u32::MAX);
            if cells.len() < columns {
                issues.push(TableIssue {
                    row: number,
                    issue: RowIssue::ShortRow,
                });
            } else if cells.len() > columns {
                issues.push(TableIssue {
                    row: number,
                    issue: RowIssue::LongRow,
                });
            }
            if cells
                .iter()
                .any(|(from, to)| (to - from) as usize > MAX_CELL_BYTES)
            {
                issues.push(TableIssue {
                    row: number,
                    issue: RowIssue::CellTooLong,
                });
            }
            rows.push(RowRecord {
                number,
                cells: cells_range,
            });
        }
        // The header's own ranges stay at the front of `ranges`; rows index after them.
        Ok(Self {
            text: parser.text,
            ranges: parser.ranges,
            columns,
            rows,
            issues,
            delimiter,
        })
    }

    /// The names of the columns.
    pub fn header(&self) -> impl Iterator<Item = &str> {
        self.ranges[..self.columns]
            .iter()
            .map(|&(from, to)| &self.text[from as usize..to as usize])
    }

    /// The index of the column called `name` (exact, case-sensitive).
    #[must_use]
    pub fn column(&self, name: &str) -> Option<usize> {
        self.header().position(|header| header == name)
    }

    /// The number of columns.
    #[must_use]
    pub const fn column_count(&self) -> usize {
        self.columns
    }

    /// The number of data rows.
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// The data row at `index` (0 based).
    #[must_use]
    pub fn row(&self, index: usize) -> Option<RowView<'_>> {
        self.rows.get(index).map(|record| RowView {
            table: self,
            record,
        })
    }

    /// The row problems, in row order.
    #[must_use]
    pub fn issues(&self) -> &[TableIssue] {
        &self.issues
    }

    /// The problems of the row with number `number`.
    #[must_use]
    pub fn row_issues(&self, number: u32) -> &[TableIssue] {
        let from = self.issues.partition_point(|issue| issue.row < number);
        let to = self.issues.partition_point(|issue| issue.row <= number);
        &self.issues[from..to]
    }

    /// The delimiter that was found.
    #[must_use]
    pub const fn delimiter(&self) -> Delimiter {
        self.delimiter
    }

    /// The bytes this table keeps in memory (the retained-memory budget).
    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        self.text.capacity()
            + self.ranges.capacity() * 8
            + self.rows.capacity() * std::mem::size_of::<RowRecord>()
            + self.issues.capacity() * std::mem::size_of::<TableIssue>()
    }
}

fn decode(bytes: &[u8]) -> Result<&str, TableError> {
    let not_utf8 = |offset| TableError {
        fault: TableFault::NotUtf8,
        row: None,
        column: None,
        offset: Some(offset),
    };
    if bytes.starts_with(&[0xFF, 0xFE])
        || bytes.starts_with(&[0xFE, 0xFF])
        || bytes.starts_with(&[0, 0, 0xFE, 0xFF])
    {
        return Err(not_utf8(0));
    }
    if let Some(nul) = bytes.iter().position(|b| *b == 0) {
        return Err(not_utf8(nul));
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    std::str::from_utf8(bytes).map_err(|error| not_utf8(error.valid_up_to()))
}

/// The delimiter of the header record: the most frequent of tab, `;` and `,` outside quotes.
fn detect(input: &str) -> Delimiter {
    let mut counts = [0_usize; 3];
    let mut quoted = false;
    let mut seen = false;
    for &byte in input.as_bytes() {
        match byte {
            b'"' => {
                quoted = !quoted;
                seen = true;
            }
            b'\n' if !quoted => {
                if seen {
                    break;
                }
            }
            b'\r' if !quoted => {}
            b'\t' if !quoted => {
                counts[0] += 1;
                seen = true;
            }
            b';' if !quoted => {
                counts[1] += 1;
                seen = true;
            }
            b',' if !quoted => {
                counts[2] += 1;
                seen = true;
            }
            _ => seen = true,
        }
    }
    let best = counts.iter().copied().max().unwrap_or(0);
    if best == 0 {
        return Delimiter::None;
    }
    [Delimiter::Tab, Delimiter::Semicolon, Delimiter::Comma]
        .into_iter()
        .zip(counts)
        .find(|&(_, count)| count == best)
        .map_or(Delimiter::None, |(delimiter, _)| delimiter)
}

fn check_header(parser: &Parser<'_>, header: &[(u32, u32)]) -> Result<(), TableError> {
    let names: Vec<&str> = header
        .iter()
        .map(|&(from, to)| parser.text[from as usize..to as usize].trim_matches([' ', '\t']))
        .collect();
    for (at, name) in names.iter().enumerate() {
        let column = u32::try_from(at + 1).unwrap_or(u32::MAX);
        let fault = if name.is_empty() {
            Some(TableFault::HeaderEmpty)
        } else if *name == "serial" || *name == "date" {
            Some(TableFault::HeaderReserved)
        } else if name.chars().count() > MAX_NAME_CHARS
            || name.chars().any(|c| c == '{' || c == '}' || c.is_control())
        {
            Some(TableFault::HeaderBadName)
        } else if names[..at].contains(name) {
            Some(TableFault::HeaderDuplicate)
        } else {
            None
        };
        if let Some(fault) = fault {
            return Err(TableError::at(fault, 0, column));
        }
    }
    Ok(())
}

struct Parser<'a> {
    input: &'a [u8],
    at: usize,
    delimiter: Option<u8>,
    text: String,
    ranges: Vec<(u32, u32)>,
}

impl Parser<'_> {
    /// Whether a line break starts at `at`, and how long it is.
    fn line_break(&self, at: usize) -> Option<usize> {
        match self.input.get(at) {
            Some(b'\n') => Some(1),
            Some(b'\r') if self.input.get(at + 1) == Some(&b'\n') => Some(2),
            _ => None,
        }
    }

    fn skip_blank(&mut self) {
        while let Some(length) = self.line_break(self.at) {
            self.at += length;
        }
    }

    /// Consumes an empty record (an empty line); false when the record has content.
    fn blank_record(&mut self) -> bool {
        match self.line_break(self.at) {
            Some(length) => {
                self.at += length;
                true
            }
            None => false,
        }
    }

    /// Parses one record at `at` and appends its cells; returns their ranges (those of this record).
    fn record(&mut self, row: u32) -> Result<Vec<(u32, u32)>, TableError> {
        let first = self.ranges.len();
        loop {
            let column = u32::try_from(self.ranges.len() - first + 1).unwrap_or(u32::MAX);
            let from = self.text.len();
            if self.input.get(self.at) == Some(&b'"') {
                self.quoted(row, column)?;
            } else {
                self.plain(row, column)?;
            }
            let to = self.text.len();
            self.ranges.push((to_u32(from), to_u32(to)));
            match self.input.get(self.at) {
                Some(&byte) if Some(byte) == self.delimiter => self.at += 1,
                _ => {
                    if let Some(length) = self.line_break(self.at) {
                        self.at += length;
                    }
                    break;
                }
            }
        }
        Ok(self.ranges[first..].to_vec())
    }

    fn quoted(&mut self, row: u32, column: u32) -> Result<(), TableError> {
        self.at += 1;
        let mut run = self.at;
        loop {
            let Some(offset) = self.input[self.at..].iter().position(|b| *b == b'"') else {
                return Err(TableError::at(TableFault::UnterminatedQuote, row, column));
            };
            self.at += offset;
            // invariant: the input is valid UTF-8 and a quote is ASCII, so the slice ends on a boundary.
            self.text
                .push_str(std::str::from_utf8(&self.input[run..self.at]).unwrap_or_default());
            if self.input.get(self.at + 1) == Some(&b'"') {
                self.text.push('"');
                self.at += 2;
                run = self.at;
            } else {
                self.at += 1;
                break;
            }
        }
        match self.input.get(self.at) {
            None => Ok(()),
            Some(&byte) if Some(byte) == self.delimiter => Ok(()),
            _ if self.line_break(self.at).is_some() => Ok(()),
            _ => Err(TableError::at(TableFault::TextAfterQuote, row, column)),
        }
    }

    fn plain(&mut self, row: u32, column: u32) -> Result<(), TableError> {
        let from = self.at;
        while let Some(&byte) = self.input.get(self.at) {
            if Some(byte) == self.delimiter || self.line_break(self.at).is_some() {
                break;
            }
            if byte == b'"' {
                return Err(TableError::at(TableFault::QuoteInField, row, column));
            }
            self.at += 1;
        }
        self.text
            .push_str(std::str::from_utf8(&self.input[from..self.at]).unwrap_or_default());
        Ok(())
    }
}

fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    fn rows(table: &Table) -> Vec<Vec<String>> {
        (0..table.row_count())
            .map(|i| {
                let row = table.row(i).unwrap();
                (0..table.column_count())
                    .map(|c| row.cell(c).to_owned())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn comma_semicolon_tab_and_ties() {
        let comma = Table::parse(b"a,b\n1,2\n").unwrap();
        assert_eq!(comma.delimiter(), Delimiter::Comma);
        assert_eq!(
            Table::parse(b"a;b\n1;2\n").unwrap().delimiter(),
            Delimiter::Semicolon
        );
        assert_eq!(
            Table::parse(b"a\tb\n1\t2\n").unwrap().delimiter(),
            Delimiter::Tab
        );
        assert_eq!(
            Table::parse(b"a;b,c\n1;2,3\n").unwrap().delimiter(),
            Delimiter::Semicolon
        );
        assert_eq!(
            Table::parse(b"a\t;b\n").unwrap().delimiter(),
            Delimiter::Tab
        );
        assert_eq!(
            Table::parse(b"a\n1\n").unwrap().delimiter(),
            Delimiter::None
        );
        assert_eq!(rows(&comma), vec![vec!["1", "2"]]);
    }

    #[test]
    fn quotes_hold_delimiters_and_line_breaks() {
        let t = Table::parse(b"name,note\n\"a, b\",\"x\r\ny\"\"z\"\n").unwrap();
        assert_eq!(rows(&t), vec![vec!["a, b", "x\r\ny\"z"]]);
    }

    #[test]
    fn bom_is_skipped_and_utf16_refused() {
        let t = Table::parse(b"\xEF\xBB\xBFa;b\n1;2").unwrap();
        assert_eq!(t.header().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(rows(&t), vec![vec!["1", "2"]]);
        assert_eq!(
            Table::parse(b"\xFF\xFEa\0").unwrap_err().fault,
            TableFault::NotUtf8
        );
        assert_eq!(Table::parse(b"a\n\xC3\x28\n").unwrap_err().offset, Some(2));
        assert_eq!(Table::parse(b"a\n1\0\n").unwrap_err().offset, Some(3));
    }

    #[test]
    fn blank_records_are_skipped_but_keep_their_number() {
        let t = Table::parse(b"\n\na,b\n1,2\n\n3,4\r\n").unwrap();
        assert_eq!(t.row_count(), 2);
        assert_eq!(t.row(0).unwrap().number(), 1);
        assert_eq!(t.row(1).unwrap().number(), 3);
    }

    #[test]
    fn short_and_long_rows_are_issues_not_faults() {
        let t = Table::parse(b"a,b\n1\n1,2,3\n").unwrap();
        assert_eq!(
            t.issues(),
            [
                TableIssue {
                    row: 1,
                    issue: RowIssue::ShortRow
                },
                TableIssue {
                    row: 2,
                    issue: RowIssue::LongRow
                }
            ]
        );
        assert_eq!(t.row(0).unwrap().cell(1), "");
    }

    #[test]
    fn faults_carry_row_and_column() {
        let e = Table::parse(b"a,b\n1,x\"y\n").unwrap_err();
        assert_eq!(
            (e.fault, e.row, e.column),
            (TableFault::QuoteInField, Some(1), Some(2))
        );
        let e = Table::parse(b"a,b\n1,\"x\"y\n").unwrap_err();
        assert_eq!(e.fault, TableFault::TextAfterQuote);
        let e = Table::parse(b"a,b\n1,\"x\n").unwrap_err();
        assert_eq!((e.fault, e.row), (TableFault::UnterminatedQuote, Some(1)));
        assert_eq!(Table::parse(b"").unwrap_err().fault, TableFault::NoHeader);
        assert_eq!(
            Table::parse(b"a,,c\n").unwrap_err().fault,
            TableFault::HeaderEmpty
        );
        assert_eq!(
            Table::parse(b"a,a\n").unwrap_err().fault,
            TableFault::HeaderDuplicate
        );
        assert_eq!(
            Table::parse(b"a,serial\n").unwrap_err().fault,
            TableFault::HeaderReserved
        );
        assert_eq!(
            Table::parse(b"a,{b}\n").unwrap_err().fault,
            TableFault::HeaderBadName
        );
    }

    #[test]
    fn caps() {
        let mut many = String::from("a\n");
        for i in 0..10_001 {
            writeln!(many, "{i}").unwrap();
        }
        assert_eq!(
            Table::parse(many.as_bytes()).unwrap_err().fault,
            TableFault::TooManyRows
        );
        let ok = &many[..many.len() - "10000\n".len()];
        assert_eq!(Table::parse(ok.as_bytes()).unwrap().row_count(), 10_000);
        assert_eq!(
            Table::parse(&vec![b'a'; MAX_BYTES + 1]).unwrap_err().fault,
            TableFault::TooLarge
        );
        let long = format!("a\n{}\n", "x".repeat(MAX_CELL_BYTES + 1));
        assert_eq!(
            Table::parse(long.as_bytes()).unwrap().issues()[0].issue,
            RowIssue::CellTooLong
        );
    }

    #[test]
    fn header_names_are_trimmed() {
        let t = Table::parse(b"  a ;  b  \n1;2\n").unwrap();
        assert_eq!((t.column("a"), t.column("b")), (Some(0), Some(1)));
    }
}
