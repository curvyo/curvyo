//! A fake HPGL cutter (`specs/0159` criterion 100 a): records every byte the connector writes,
//! sends XOFF each time a set number of bytes arrived since the last XON, and XON once a set time
//! of its own clock has passed. The clock is the caller's: it advances only by what the caller
//! passes, never by the wall clock.
#![allow(dead_code)]

use std::time::Duration;

/// XOFF (DC3): stop sending.
pub const XOFF: u8 = 0x13;
/// XON (DC1): go on.
pub const XON: u8 = 0x11;

/// The cutter's buffer as XON/XOFF reports it, and every byte received.
#[derive(Debug)]
pub struct HpglFake {
    /// Every byte received, in order.
    pub received: Vec<u8>,
    /// How many times it sent XOFF.
    pub holds: usize,
    /// The most bytes that arrived during one hold.
    pub most_while_held: usize,
    xoff_after: usize,
    hold: Duration,
    since_xon: usize,
    held_for: Option<Duration>,
    while_held: usize,
}

impl HpglFake {
    /// A cutter that holds after `xoff_after` bytes for `hold` of its clock.
    #[must_use]
    pub fn new(xoff_after: usize, hold: Duration) -> Self {
        Self {
            received: Vec::new(),
            holds: 0,
            most_while_held: 0,
            xoff_after,
            hold,
            since_xon: 0,
            held_for: None,
            while_held: 0,
        }
    }

    /// The connector wrote `bytes`; what the cutter answers (XOFF or nothing).
    pub fn receive(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.received.extend_from_slice(bytes);
        if self.held_for.is_some() {
            self.while_held += bytes.len();
            self.most_while_held = self.most_while_held.max(self.while_held);
            return Vec::new();
        }
        self.since_xon += bytes.len();
        if self.since_xon < self.xoff_after {
            return Vec::new();
        }
        self.held_for = Some(Duration::ZERO);
        self.holds += 1;
        self.while_held = 0;
        vec![XOFF]
    }

    /// `step` of the cutter's clock passed; XON when the hold is over.
    pub fn advance(&mut self, step: Duration) -> Vec<u8> {
        let Some(held) = self.held_for.as_mut() else {
            return Vec::new();
        };
        *held += step;
        if *held < self.hold {
            return Vec::new();
        }
        self.held_for = None;
        self.since_xon = 0;
        vec![XON]
    }
}
