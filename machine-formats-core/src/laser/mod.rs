//! The laser-mode G-code writer: a canonical program in the GRBL laser spelling (formats `grbl`
//! and `grblhal`, which differ only in the air pump's output map).

mod addon;
mod frame;
mod grbl;

pub use frame::{FrameError, write_frame};

pub use grbl::{KEYS, WriteError, coordinate, s_value, write, write_mapped};
