//! It announces and finds DNS-SD services through Avahi.
#![cfg(target_os = "linux")]

mod advertise;
mod browse;
mod bus;
mod error;

pub use advertise::{Advertiser, Announcement};
pub use browse::{Browser, Event, Record};
pub use bus::Bus;
pub use error::BrowseError;
