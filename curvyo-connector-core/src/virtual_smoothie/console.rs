//! The virtual Smoothie's console words: `cat`, `config-get`, `config-set sd` and `abort`
//! (smoothieware.org, "Console commands"). What the answers look like beyond "ends with `ok`"
//! is unverified against a real board.

use std::fmt::Write as _;

use super::VirtualSmoothie;

/// The value span of `key` in `config`: the text from the first blank run after the key to the
/// next blank or `#`; `None` when no line holds the key.
fn value_span(config: &str, key: &str) -> Option<std::ops::Range<usize>> {
    let mut at = 0;
    for line in config.split_inclusive('\n') {
        let body = line.trim_start();
        let lead = line.len() - body.len();
        if let Some(rest) = body.strip_prefix(key)
            && rest.starts_with([' ', '\t'])
        {
            let blanks = rest.len() - rest.trim_start().len();
            let from = at + lead + key.len() + blanks;
            let value = rest.trim_start();
            let len = value
                .find(|c: char| c.is_whitespace() || c == '#')
                .unwrap_or(value.len());
            return Some(from..from + len);
        }
        at += line.len();
    }
    None
}

impl VirtualSmoothie {
    /// Runs a console line; `false` when `raw` is not one (it is G-code).
    pub(super) fn console(&mut self, raw: &str) -> bool {
        let words: Vec<&str> = raw.split_whitespace().collect();
        match words.as_slice() {
            ["abort"] => {
                // Stops a `play` and keeps the position: the queue is emptied where the head is.
                self.pos = self.position();
                self.running = None;
                self.queue.clear();
                self.dwell = None;
                self.planned = self.pos;
                self.print("ok");
            }
            ["cat", path] => {
                if path.ends_with("config") {
                    let text = self.config.clone();
                    self.out.extend_from_slice(text.as_bytes());
                    if !text.ends_with('\n') {
                        self.out.extend_from_slice(b"\r\n");
                    }
                    self.print("ok");
                } else {
                    self.print(&format!("error:File not found: {path}"));
                }
            }
            ["config-get", "sd", key] => {
                match value_span(&self.config, key) {
                    Some(span) => {
                        let value = self.config[span].to_owned();
                        self.print(&format!("sd: {key} is set to {value}"));
                    }
                    None => self.print(&format!("sd: {key} is not in config")),
                }
                self.print("ok");
            }
            ["config-set", "sd", key, value] => {
                if let Some(span) = value_span(&self.config, key) {
                    self.config.replace_range(span, value);
                } else {
                    if !self.config.is_empty() && !self.config.ends_with('\n') {
                        self.config.push('\n');
                    }
                    let _ = writeln!(self.config, "{key} {value}");
                }
                self.print(&format!("Setting {key} to {value}"));
                self.print("ok");
            }
            ["config-get" | "config-set", ..] => {
                self.print("error:Usage: config-get|config-set sd <key> [<value>]");
            }
            _ => return false,
        }
        true
    }
}
