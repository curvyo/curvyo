//! The controller's side of a whole-file settings source (`LinuxCNC`'s INI, a Duet's `config.g`):
//! reading the file into the rows and notes the hub answers with, and the write that follows
//! `settings_file.rs`'s protocol and turns its outcome into events. Which syntax the file is in
//! is the store's source; nothing here is specific to one firmware.

use curvyo_connector_core::duet_config_g::{self, MAX_DEPTH, MAX_FOLLOWED, overrides};
use curvyo_connector_core::ini::FileHash;
use curvyo_connector_core::{
    ErrorCode, Event, RowNote, SettingKey, SettingResult, SettingWrite, SettingsSource,
    SettingsTable, WriteOutcome, parse_for,
};

use crate::settings_file::{FileError, IniStore};

/// The stamp of a backup's name, from the injected clock.
pub type Stamp = Box<dyn Fn() -> String + Send>;

/// The file a controller's settings are, with the clock that names its backups.
pub struct FileSettings {
    store: Option<IniStore>,
    stamp: Stamp,
    source: SettingsSource,
}

/// The file's name without its folder.
#[must_use]
pub fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The folder of a machine's backups: `<state>/backups/<machine>`, the machine's name made safe
/// for a file name.
#[must_use]
pub fn backup_dir(state_dir: &std::path::Path, machine: &str) -> std::path::PathBuf {
    let safe: String = machine
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe = if safe.is_empty() || safe.chars().all(|c| c == '.') {
        "machine".to_owned()
    } else {
        safe
    };
    state_dir.join("backups").join(safe)
}

/// The real clock's stamp, UTC, as a file name wants it: `20261215T101530Z`.
pub fn utc_stamp() -> Stamp {
    Box::new(|| {
        let now = time::OffsetDateTime::now_utc();
        format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
            now.year(),
            u8::from(now.month()),
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        )
    })
}

impl FileSettings {
    /// The file `store` holds, in the syntax of `source`.
    #[must_use]
    pub fn new(source: SettingsSource, store: Option<IniStore>, stamp: Stamp) -> Self {
        Self {
            store,
            stamp,
            source,
        }
    }

    fn unreachable_read(&self, cause: String) -> Event {
        Event::FileSettingsRead {
            source: self.source,
            table: SettingsTable::default(),
            file: None,
            cause: Some(cause),
            notes: Vec::new(),
        }
    }

    /// The other files a `config.g` includes, in the order they were named: names are plain
    /// relative ones beside `config.g` (**unverified**: the firmware resolves `M98 P"..."` its own
    /// way), at most [`MAX_FOLLOWED`] files and [`MAX_DEPTH`] levels, each file once.
    fn followed(&self, store: &IniStore, text: &str) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = Vec::new();
        let mut queue: Vec<(String, usize)> = parse_for(self.source, text)
            .includes()
            .iter()
            .map(|n| (n.clone(), 1))
            .collect();
        let mut at = 0;
        while at < queue.len() && found.len() < MAX_FOLLOWED {
            let (name, depth) = queue[at].clone();
            at += 1;
            if found.iter().any(|(n, _)| *n == name) {
                continue;
            }
            let Some(body) = store.read_beside(&name) else {
                continue;
            };
            if depth < MAX_DEPTH {
                queue.extend(
                    parse_for(self.source, &body)
                        .includes()
                        .iter()
                        .map(|n| (n.clone(), depth + 1)),
                );
            }
            found.push((name, body));
        }
        found
    }

    /// The notes under rows: a parameter another file sets again (S10c-C2).
    fn notes(&self, store: &IniStore, text: &str) -> Vec<RowNote> {
        if self.source != SettingsSource::DuetConfigG {
            return Vec::new();
        }
        let others = self.followed(store, text);
        overrides(&parse_for(self.source, text), &others)
            .iter()
            .map(|o| RowNote {
                key: o.key.clone(),
                text: duet_config_g::override_words(o),
            })
            .collect()
    }

    /// The file's text, `None` when there is none or it cannot be read.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        self.store.as_ref()?.read().ok().map(|file| file.text)
    }

    /// The `ReadSettings` answer: the rows of the file, or the cause there are none.
    #[must_use]
    pub fn read(&self) -> Event {
        let Some(store) = &self.store else {
            return self.unreachable_read(self.source.unreachable_words().to_owned());
        };
        match store.read() {
            Ok(file) => {
                let table = parse_for(self.source, &file.text).rows();
                let cause = table
                    .is_empty()
                    .then(|| format!("{} has no settings in it.", base_name(&file.path)));
                let notes = self.notes(store, &file.text);
                Event::FileSettingsRead {
                    source: self.source,
                    table,
                    file: Some(file),
                    cause,
                    notes,
                }
            }
            Err(e) => self.unreachable_read(e.to_string()),
        }
    }

    /// The events of a `WriteSettings`: `refusal` is why the machine may not be written now.
    #[must_use]
    pub fn write(
        &self,
        rows: &[SettingWrite],
        base: Option<&FileHash>,
        refusal: Option<&str>,
    ) -> Vec<Event> {
        let failed = |text: String| {
            vec![Event::SettingsWriteFailed {
                code: ErrorCode::WrongState,
                text,
            }]
        };
        let Some(store) = &self.store else {
            return vec![Event::SettingsWriteFailed {
                code: ErrorCode::NotAvailable,
                text: self.source.unreachable_words().to_owned(),
            }];
        };
        if let Some(why) = refusal {
            return failed(format!("Settings are not written now: {why}."));
        }
        if base.is_none() {
            // The staleness check is not optional for a file.
            return failed("Settings are not written now: The file was not read first.".to_owned());
        }
        match store.write_through(rows, base, &(self.stamp)()) {
            Ok(written) => {
                let table = parse_for(self.source, &written.file.text).rows();
                let mut events = Vec::new();
                // Every change on disk gets its admin.log line, also one that read back wrong.
                if let Some(backup) = &written.backup {
                    for (key, old, new) in written.taken {
                        events.push(Event::FileSettingLogged {
                            key,
                            old,
                            new,
                            file: written.file.path.clone(),
                            backup: backup.to_string_lossy().into_owned(),
                        });
                    }
                }
                if let Some(e) = written.read_back {
                    events.extend(failed(e.to_string()));
                    return events;
                }
                events.push(Event::FileSettingsWritten {
                    results: written.results,
                    table,
                    file: Some(written.file),
                });
                events
            }
            Err(FileError::Changed(_)) => {
                // The file counterpart of fv64's `base`: every row is `Changed`, the new text goes along.
                let file = store.read().ok();
                let table = file.as_ref().map_or_else(SettingsTable::default, |f| {
                    parse_for(self.source, &f.text).rows()
                });
                vec![Event::FileSettingsWritten {
                    results: changed_results(rows.iter().map(|r| &r.key)),
                    table,
                    file,
                }]
            }
            Err(e) => failed(e.to_string()),
        }
    }
}

/// Every key `Changed`: the file moved on since it was read, nothing was written.
#[must_use]
pub fn changed_results<'a>(keys: impl Iterator<Item = &'a SettingKey>) -> Vec<SettingResult> {
    keys.map(|key| SettingResult {
        key: key.clone(),
        outcome: WriteOutcome::Changed,
    })
    .collect()
}
