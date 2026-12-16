//! The laser-mode G-code writer: a canonical program in the GRBL laser spelling (formats `grbl`
//! and `grblhal`, which differ only in the air pump's output map).

mod addon;
mod grbl;

pub use grbl::{coordinate, s_value, write};
