//! The rows of a series: a counter or a table with the values `{serial}`, `{date}` and the columns.

use super::counter::{Counter, CounterError};
use super::placeholders::Lookup;
use super::settings::{SeriesSettings, Source};
use super::table::{Table, TableError};

/// Why a series has no rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RowsError {
    /// The counter breaks a rule.
    #[error("the counter makes no series: {0}")]
    Counter(#[from] CounterError),
    /// The table bytes do not parse.
    #[error("the table does not load: {0}")]
    Table(#[from] TableError),
    /// The table asset is not in the file.
    #[error("the table is missing from this file")]
    TableMissing,
    /// The source is Table and none is loaded.
    #[error("no table is loaded")]
    NoTable,
}

enum Data {
    None,
    Counter(Counter, u32),
    Table(Table),
}

/// The rows a series has, as the counter or the table gives them.
pub struct Rows {
    data: Data,
    date: Option<String>,
}

impl Rows {
    /// The rows of `settings`; `table_bytes` are the bytes of the table asset when it is in the file.
    ///
    /// # Errors
    /// [`RowsError`]: a counter rule, a table fault, or a table that is not there.
    pub fn from(settings: &SeriesSettings, table_bytes: Option<&[u8]>) -> Result<Self, RowsError> {
        let data = match settings.source {
            Source::None => Data::None,
            Source::Counter => {
                let count = settings.counter.count()?;
                Data::Counter(settings.counter.clone(), count)
            }
            Source::Table => {
                if settings.table.is_none() {
                    return Err(RowsError::NoTable);
                }
                let bytes = table_bytes.ok_or(RowsError::TableMissing)?;
                Data::Table(Table::parse(bytes)?)
            }
        };
        Ok(Self {
            data,
            date: settings.date.clone(),
        })
    }

    /// The number of rows (0 for a series that is off).
    #[must_use]
    pub fn len(&self) -> u32 {
        match &self.data {
            Data::None => 0,
            Data::Counter(_, count) => *count,
            Data::Table(table) => u32::try_from(table.row_count()).unwrap_or(u32::MAX),
        }
    }

    /// Whether there are no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The table, when the source is one.
    #[must_use]
    pub const fn table(&self) -> Option<&Table> {
        match &self.data {
            Data::Table(table) => Some(table),
            _ => None,
        }
    }

    /// The row number shown to the maker for the row at `index` (0 based): its place in the
    /// counter (from 1), or its record number in the table (the header is 0).
    #[must_use]
    pub fn number(&self, index: u32) -> u32 {
        match &self.data {
            Data::Table(table) => table
                .row(index as usize)
                .map_or(index + 1, |row| row.number()),
            _ => index + 1,
        }
    }

    /// The index of the row with the number `number`.
    #[must_use]
    pub fn index_of(&self, number: u32) -> Option<u32> {
        match &self.data {
            Data::Table(table) => (0..self.len()).find(|index| {
                table
                    .row(*index as usize)
                    .is_some_and(|row| row.number() == number)
            }),
            _ => (1..=self.len()).contains(&number).then(|| number - 1),
        }
    }

    /// The names a placeholder may use: `serial`, `date` and the columns.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let mut names = vec!["serial".to_owned(), "date".to_owned()];
        if let Data::Table(table) = &self.data {
            names.extend(table.header().map(str::to_owned));
        }
        names
    }

    /// What `{name}` stands for in the row at `index`.
    #[must_use]
    pub fn lookup(&self, index: u32, name: &str) -> Lookup<'_> {
        match name {
            "serial" => Lookup::Value(match &self.data {
                Data::Counter(counter, _) => counter.value(index).into(),
                _ => self.number(index).to_string().into(),
            }),
            "date" => self
                .date
                .as_deref()
                .map_or(Lookup::DateMissing, |date| Lookup::Value(date.into())),
            _ => match &self.data {
                Data::Table(table) => table
                    .column(name)
                    .zip(table.row(index as usize))
                    .map_or(Lookup::Unknown, |(column, row)| {
                        Lookup::Value(row.cell(column).into())
                    }),
                _ => Lookup::Unknown,
            },
        }
    }

    /// The bytes the rows keep in memory.
    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        match &self.data {
            Data::Table(table) => table.retained_bytes(),
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::settings::TableRef;

    fn settings(source: Source) -> SeriesSettings {
        SeriesSettings {
            source,
            counter: Counter {
                start: 5,
                end: 7,
                digits: 3,
                prefix: "SN-".into(),
                ..Counter::default()
            },
            table: Some(TableRef {
                asset: "0".repeat(64),
                name: "t.csv".into(),
            }),
            date: Some("2026-12-24".into()),
            ..SeriesSettings::default()
        }
    }

    #[test]
    fn a_counter_gives_values_and_a_table_gives_row_numbers() {
        let counter = Rows::from(&settings(Source::Counter), None).unwrap();
        assert_eq!(counter.len(), 3);
        assert_eq!(counter.lookup(1, "serial"), Lookup::Value("SN-006".into()));
        assert_eq!(counter.lookup(0, "product"), Lookup::Unknown);
        let table = Rows::from(
            &settings(Source::Table),
            Some(b"product;batch\nLamp;7\n\nDesk;8\n"),
        )
        .unwrap();
        assert_eq!(table.len(), 2);
        assert_eq!(table.lookup(1, "serial"), Lookup::Value("3".into()));
        assert_eq!(table.lookup(1, "product"), Lookup::Value("Desk".into()));
        assert_eq!(table.lookup(0, "date"), Lookup::Value("2026-12-24".into()));
        assert_eq!(
            (table.number(1), table.index_of(3), table.index_of(2)),
            (3, Some(1), None)
        );
        assert!(matches!(
            Rows::from(&settings(Source::Table), None),
            Err(RowsError::TableMissing)
        ));
    }
}
