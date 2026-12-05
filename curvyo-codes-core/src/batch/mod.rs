//! The batch module of the QR codes: the data source of a series (counter or table), the placeholders
//! of its template and the check of every row (ADR 0111). Pure: no file, clock or thread.

pub mod counter;
pub mod csv_write;
pub mod layout;
pub mod placeholders;
pub mod rows;
pub mod series;
pub mod settings;
pub mod table;

pub use counter::{Counter, CounterError};
pub use rows::{Rows, RowsError};
pub use settings::{LabelSettings, LayoutSettings, SeriesSettings, SizeRule, Source, TableRef};
pub use table::{Delimiter, RowIssue, Table, TableError, TableFault};
