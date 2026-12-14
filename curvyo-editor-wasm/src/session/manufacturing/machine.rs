//! The session's machine profiles (`specs/0026-machine-profile`, ADR 0038 §7): the library and
//! the last pick, the commands of the Machine block, and the outbox of writes the host performs.
//! Library edits are no history step; edits of the manufacturing's copy are one step each.

use curvyo_document_core::{
    DocumentSize, FixtureRecord, Length, PageCorner, ProfileChange, ProfileSets,
};

use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::{
    Connection, CopyRead, GENERIC_LASER_ID, LibraryWrite, MachineProfile, MachineProfiles,
    OriginCorner, ProfileCopy, clamp_address, clamp_baud, clamp_default_power, clamp_default_speed,
    clamp_name, clamp_port, clamp_power, clamp_work_area, edit_max_feed, is_profile_id,
    is_valid_work_side, machine_size_offer, new_profile_id, read_choice, read_copy, save_as_name,
    write_choice, write_copy,
};
use curvyo_laser_core::{FixtureKind, FixturePart, job_parts};

use super::super::Session;
use super::commands::workbench_of;

/// `record` with its jobs as a profile write keeps them: known kinds only, each tick a part of
/// the fixture's kind, in Parts-list order (ADR 0052 §7).
pub(in crate::session) fn saved_jobs(mut record: FixtureRecord) -> FixtureRecord {
    let kind = FixtureKind::from_stored(&record.kind);
    let slots = record.slots.len();
    record
        .jobs
        .retain(|job| OperationKind::parse(&job.kind).is_some());
    for job in &mut record.jobs {
        let (parts, _) = job_parts(kind, slots, &job.targets);
        job.targets = parts.into_iter().map(FixturePart::target).collect();
        job.targets.sort_unstable();
    }
    record
}

/// One write the host must perform for the library or the last pick (ADR 0038 §1, §6).
#[derive(Debug, Clone, PartialEq, Eq)]
enum HostWrite {
    /// A record write or removal.
    Library(LibraryWrite),
    /// The new text of `machines-hidden.json` (ADR 0101).
    Hidden(String),
    /// The new text of `machine-choice.json`.
    Choice(String),
}

/// What the session keeps of the maker's machine profiles: per user, never in a project.
#[derive(Debug, Default)]
pub(in crate::session) struct MachineState {
    /// The library.
    pub(in crate::session) profiles: MachineProfiles,
    /// The profile last picked on this computer.
    last_picked: Option<String>,
    /// The machine last added with per other family's process, for this session (UX unify 3,
    /// U20); the laser's lives in `last_picked`.
    last_by_process: std::collections::BTreeMap<String, String>,
    /// The built-in machines the maker deleted (ADR 0101): only ever grows.
    pub(in crate::session) hidden: std::collections::BTreeSet<String>,
    /// A newer Curvyo wrote the hidden file: it is read as empty and never written (ADR 0004 §9).
    pub(in crate::session) hidden_newer: bool,
    /// The writes the host has not taken yet.
    outbox: Vec<HostWrite>,
}

impl MachineState {
    /// Queues the new text of the hidden file for the host.
    pub(in crate::session) fn push_hidden_write(&mut self, text: String) {
        self.outbox.push(HostWrite::Hidden(text));
    }

    /// Queues a record write for the host.
    pub(in crate::session) fn push_library_write(&mut self, write: LibraryWrite) {
        self.outbox.push(HostWrite::Library(write));
    }
}

/// The active manufacturing's copy as read, with its id and page.
pub(in crate::session) struct ActiveCopy {
    pub(in crate::session) id: curvyo_document_core::NodeId,
    pub(in crate::session) read: CopyRead,
    pub(in crate::session) page: DocumentSize,
}

impl MachineState {
    /// Notes `id` as the machine last added with on a page of `process`.
    pub(in crate::session) fn remember(&mut self, process: &str, id: &str) {
        self.last_by_process
            .insert(process.to_owned(), id.to_owned());
    }

    /// Queues a library write from outside this module (a library sync arrival).
    pub(in crate::session) fn queue(&mut self, write: LibraryWrite) {
        self.outbox.push(HostWrite::Library(write));
    }
}

impl Session {
    /// The machine Add page preselects for `process` (UX unify 3, U20): the last one a page of
    /// that kind was added with while it is still `listed`, else `default`.
    pub(in crate::session) fn preselected_machine<'a>(
        &'a self,
        process: &str,
        mut listed: impl Iterator<Item = &'a str>,
        default: &'a str,
    ) -> &'a str {
        self.manufacturing
            .machine
            .last_by_process
            .get(process)
            .map(String::as_str)
            .filter(|last| listed.any(|id| id == *last))
            .unwrap_or(default)
    }

    /// Reads the records the host listed: `(file name, text)` pairs (criteria 4, 13). Every laser
    /// page whose profile record is now newer than its set mirror, and differs from it, takes the
    /// record's sets without an undo step (`0113` criteria 44, 47; ADR 0059 §10).
    pub fn load_machine_profiles(&mut self, entries: &[(String, String)]) {
        self.manufacturing.machine.profiles = MachineProfiles::load(entries);
        let hidden = self.manufacturing.machine.hidden.contains(GENERIC_LASER_ID);
        self.manufacturing
            .machine
            .profiles
            .set_builtin_hidden(hidden);
        self.library.loaded |= 2;
        // The cutter materials live in `materials/` and stay (`specs/0159` slice 5).
        let materials = std::mem::take(&mut self.manufacturing.plotter.materials);
        self.manufacturing.plotter = super::super::plotter::PlotterLibrary::load(entries);
        self.manufacturing.plotter.materials = materials;
        self.manufacturing.embroidery.profiles =
            super::super::embroidery::EmbroideryState::load(entries);
        self.manufacturing.cnc.profiles = super::super::cnc::CncState::load(entries);
        self.align_fixture_pages(None);
    }

    /// Reads the records the host listed as the JSON array `[{"name", "text"}]`; a text that is
    /// not such an array loads no user profile.
    pub fn load_machine_profiles_json(&mut self, json: &str) {
        #[derive(serde::Deserialize)]
        struct Entry {
            name: String,
            text: String,
        }
        let entries: Vec<(String, String)> = serde_json::from_str::<Vec<Entry>>(json)
            .unwrap_or_default()
            .into_iter()
            .map(|entry| (entry.name, entry.text))
            .collect();
        self.load_machine_profiles(&entries);
    }

    /// Reads the kept `machine-choice.json` (criterion 10).
    pub fn load_machine_choice(&mut self, text: &str) {
        self.manufacturing.machine.last_picked = read_choice(text);
    }

    /// The host writes made since the last call, in order, as JSON: `{"kind": "write", "id",
    /// "text"}`, `{"kind": "remove", "id"}` or `{"kind": "choice", "text"}`. The library
    /// writes are tapped for the device group's library list (`specs/0116-library-sync`).
    pub fn take_machine_writes_json(&mut self) -> String {
        let writes = std::mem::take(&mut self.manufacturing.machine.outbox);
        let mut out = Vec::with_capacity(writes.len());
        for write in writes {
            if let HostWrite::Library(library) = &write {
                match library {
                    LibraryWrite::Write { id, text } => {
                        self.library.tap_write(
                            curvyo_document_core::LibraryKind::Machine,
                            id,
                            text,
                        );
                    }
                    LibraryWrite::Remove { id } => {
                        self.library
                            .tap_remove(curvyo_document_core::LibraryKind::Machine, id);
                    }
                }
            }
            out.push(match write {
                HostWrite::Library(LibraryWrite::Write { id, text }) => {
                    serde_json::json!({"kind": "write", "id": id, "text": text})
                }
                HostWrite::Library(LibraryWrite::Remove { id }) => {
                    serde_json::json!({"kind": "remove", "id": id})
                }
                HostWrite::Hidden(text) => serde_json::json!({"kind": "hidden", "text": text}),
                HostWrite::Choice(text) => serde_json::json!({"kind": "choice", "text": text}),
            });
        }
        serde_json::Value::from(out).to_string()
    }

    /// The library.
    #[must_use]
    pub const fn machine_profiles(&self) -> &MachineProfiles {
        &self.manufacturing.machine.profiles
    }

    /// The profile a new manufacturing starts with: the last pick on this computer, else Generic
    /// laser, also when that profile no longer exists (criterion 10).
    pub(in crate::session) fn initial_machine_profile(&self) -> MachineProfile {
        let machine = &self.manufacturing.machine;
        machine
            .last_picked
            .as_deref()
            .and_then(|id| machine.profiles.find(id))
            .cloned()
            .unwrap_or_else(MachineProfile::generic_laser)
    }

    /// The copy of the active manufacturing, `None` outside one or when its workbench has no
    /// Machine block.
    pub(in crate::session) fn active_copy(&self) -> Option<ActiveCopy> {
        let manufacturing = self.active_manufacturing()?;
        let contribution = workbench_of(&manufacturing.process)?;
        let has_block = contribution
            .tabs
            .iter()
            .flat_map(|tab| &tab.blocks)
            .any(|block| matches!(block, curvyo_extension_core::Block::MachineProfile { .. }));
        if !has_block {
            return None;
        }
        let read = read_copy(
            manufacturing.profile.as_ref(),
            manufacturing.legacy_machine_name.as_deref(),
        );
        Some(ActiveCopy {
            id: manufacturing.id,
            page: manufacturing.work_area(),
            read,
        })
    }

    /// Writes `copy` and the page size `page` as one step labelled `change`; with `sets` the
    /// page's set mirror is replaced by a fresh one of those in the same step, its job fixtures
    /// kept (ADR 0059 §6 amended 2026-11-16). When the copy's default pair changes, every
    /// operation of the page without `op_settings` gets the numbers it reads now written in the
    /// same step, so no visible number changes (`specs/0150` criteria 8, 22; adrs.md 4 b).
    fn write_active_copy(
        &mut self,
        id: curvyo_document_core::NodeId,
        copy: &ProfileCopy,
        page: DocumentSize,
        change: ProfileChange,
        sets: Option<ProfileSets<'_>>,
    ) -> bool {
        let map = write_copy(copy);
        let origin = copy.values.origin;
        let anchor = PageCorner {
            right: origin.is_right(),
            bottom: origin.is_bottom(),
        };
        let pages = self.document.pages();
        let Some(contents) = self.page_contents() else {
            return false;
        };
        let before = self
            .document
            .manufacturing(id)
            .map(|m| read_copy(m.profile.as_ref(), m.legacy_machine_name.as_deref()));
        let fills = if before.is_some_and(|read| read.copy.values.defaults != copy.values.defaults)
        {
            self.derived_fills(Some(id))
        } else {
            Vec::new()
        };
        let changed = self.recording_unguarded(|this| {
            this.document
                .set_manufacturing_profile_filled(
                    id, &map, page, anchor, change, sets, &fills, &contents,
                )
                .unwrap_or(false)
        });
        if let Some(output) = self.document.manufacturing(id).and_then(|m| m.page) {
            self.note_moved_pages(&pages, &output.id);
        }
        changed
    }

    /// Picks the library profile `id` (criterion 5): the copy takes its values, the output page
    /// its work area and the page's set mirror a fresh mirror of its sets, every set on (Generic
    /// laser: none, no notice; `0113` criterion 9) in one step; remembered as this computer's
    /// last pick.
    pub fn pick_machine_profile(&mut self, id: &str) -> bool {
        let Some(active) = self.active_copy() else {
            return false;
        };
        let Some(profile) = self.manufacturing.machine.profiles.find(id).cloned() else {
            return false;
        };
        let changed = self.write_active_copy(
            active.id,
            &ProfileCopy::of(&profile),
            profile.work_area,
            ProfileChange::Pick,
            Some(ProfileSets {
                sets: &profile.fixture_sets,
                modified: profile.modified,
            }),
        );
        self.remember_machine_pick(&profile.id);
        changed
    }

    /// The Head pick of the Machine group (`specs/qg91-machine-heads` criterion 6): the page's
    /// machine takes head `head_id` as its active one, one step "Change head". An id that is no
    /// head of the copy, or the head already active, changes nothing. Whether it changed.
    pub fn pick_machine_head(&mut self, head_id: &str) -> bool {
        let before = self.document.version();
        self.edit_copy(ProfileChange::PickHead, |copy| {
            let known = copy.values.heads.iter().any(|head| head.id == head_id);
            let already = copy.active().is_some_and(|head| head.id == head_id);
            (known && !already).then(|| {
                copy.active_head = Some(head_id.to_owned());
                None
            })
        });
        self.document.version() != before
    }

    /// Keeps `id` as this computer's last pick (criterion 10).
    pub(in crate::session) fn remember_machine_pick(&mut self, id: &str) {
        let machine = &mut self.manufacturing.machine;
        machine.last_picked = Some(id.to_owned());
        machine.outbox.push(HostWrite::Choice(write_choice(id)));
    }

    /// Edits one value of the copy (criterion 7): `edit` changes the values and returns the
    /// notice; one step with `change`'s label.
    pub(in crate::session) fn edit_copy(
        &mut self,
        change: ProfileChange,
        edit: impl FnOnce(&mut ProfileCopy) -> Option<Option<String>>,
    ) -> Option<String> {
        let active = self.active_copy()?;
        let mut copy = active.read.copy;
        let notice = edit(&mut copy)?;
        self.write_active_copy(active.id, &copy, active.page, change, None);
        notice
    }

    /// The Name field: trimmed, cut to 60 characters; an empty name changes nothing.
    pub fn set_machine_name(&mut self, typed: &str) -> Option<String> {
        self.edit_copy(ProfileChange::EditName, |copy| {
            let limited = clamp_name(typed)?;
            copy.values.name = limited.value;
            Some(limited.notice)
        })
    }

    /// The origin corner by its stored name (`bottom_left`).
    pub fn set_machine_origin(&mut self, name: &str) -> bool {
        let Some(corner) = OriginCorner::from_name(name) else {
            return false;
        };
        let before = self.document.version();
        self.edit_copy(ProfileChange::EditOrigin, |copy| {
            copy.values.origin = corner;
            Some(None)
        });
        self.document.version() != before
    }

    /// The Max feed field, rounded and set into its range; a Default speed above it is lowered to
    /// it in the same step (`specs/0150` criterion 2).
    pub fn set_machine_max_feed(&mut self, typed: f64) -> Option<String> {
        self.edit_copy(ProfileChange::EditMaxFeed, |copy| {
            edit_max_feed(&mut copy.values, typed)
        })
    }

    /// The Default power field, rounded to 0.1 % and set into 1 to 100 % (`specs/0150`
    /// criterion 1).
    pub fn set_machine_default_power(&mut self, typed: f64) -> Option<String> {
        self.edit_copy(ProfileChange::EditDefaultPower, |copy| {
            let limited = clamp_default_power(typed)?;
            copy.values.defaults.power = limited.value;
            Some(limited.notice)
        })
    }

    /// The Default speed field, rounded and set into 1 to the copy's max feed (`specs/0150`
    /// criterion 1).
    pub fn set_machine_default_speed(&mut self, typed: f64) -> Option<String> {
        self.edit_copy(ProfileChange::EditDefaultSpeed, |copy| {
            let limited = clamp_default_speed(typed, copy.values.max_feed)?;
            copy.values.defaults.speed = limited.value;
            Some(limited.notice)
        })
    }

    /// The Max power field, rounded and set into its range.
    pub fn set_machine_max_power(&mut self, typed: f64) -> Option<String> {
        self.edit_copy(ProfileChange::EditMaxPower, |copy| {
            let limited = clamp_power(typed)?;
            copy.values.max_power = limited.value;
            Some(limited.notice)
        })
    }

    /// The Laser mode switch.
    pub fn set_machine_laser_mode(&mut self, on: bool) {
        self.edit_copy(ProfileChange::EditLaserMode, |copy| {
            copy.values.laser_mode = on;
            Some(None)
        });
    }

    /// Edit work area of a user profile (`0098` criterion 15): each side set into the profile
    /// range; a library write, no history step and no change to any page until Reset from
    /// profile. `None` for the built-in or an unknown profile; else the first notice.
    pub fn set_profile_work_area(
        &mut self,
        id: &str,
        width: Length,
        height: Length,
        now_ms: i64,
    ) -> Option<Option<String>> {
        let profile = self.manufacturing.machine.profiles.find(id)?.clone();
        let area = clamp_work_area(DocumentSize::new(width, height));
        let write =
            self.manufacturing
                .machine
                .profiles
                .update(id, profile.values, area.value, now_ms)?;
        self.manufacturing
            .machine
            .outbox
            .push(HostWrite::Library(write));
        Some(area.notice)
    }

    /// Reset from profile (criterion 7): the copy and the page take the library record's values
    /// in one step; the sets are the profile's already and stay (`0113` criterion 9).
    pub fn reset_machine_profile(&mut self) -> bool {
        let Some(active) = self.active_copy() else {
            return false;
        };
        let Some(record) = active
            .read
            .copy
            .id
            .as_deref()
            .and_then(|id| self.manufacturing.machine.profiles.find(id))
            .cloned()
        else {
            return false;
        };
        self.write_active_copy(
            active.id,
            &ProfileCopy::of_keeping(&record, &active.read.copy),
            record.work_area,
            ProfileChange::Reset,
            None,
        )
    }

    /// Save as profile (criteria 3, 8): a user profile from the values the block shows, added to
    /// the library (no history), and the copy points at it in one step. A copy whose id is a
    /// user id this library lacks is saved under that id, unless a record of that id was skipped
    /// at load (it is never written); otherwise a new id is made from `random`. Returns the
    /// notice of a work area cut into the profile range.
    pub fn save_machine_profile(&mut self, random: [u8; 16], now_ms: i64) -> Option<String> {
        let active = self.active_copy()?;
        let profiles = &self.manufacturing.machine.profiles;
        let copy = active.read.copy;
        let picked = copy.active_head.clone();
        let id = copy
            .id
            .clone()
            .filter(|id| {
                is_profile_id(id) && profiles.find(id).is_none() && !profiles.is_skipped(id)
            })
            .unwrap_or_else(|| new_profile_id(random));
        let name = save_as_name(&copy.values.name, |name| profiles.name_taken(name));
        let area = clamp_work_area(active.page);
        let mut profile = MachineProfile {
            id,
            modified: now_ms,
            values: curvyo_laser_core::ProfileValues {
                name,
                ..copy.values
            },
            work_area: area.value,
            connection: Connection::default(),
            shape: curvyo_library_core::MachineShape::default(),
            points: curvyo_library_core::ReferencePoints::default(),
            power_test: curvyo_laser_core::PowerTest::default(),
            fixture_sets: Vec::new(),
            read_from_machine: std::collections::BTreeSet::new(),
            entered_over_read: std::collections::BTreeSet::new(),
        };
        if profile.is_builtin() || profiles.is_skipped(&profile.id) {
            return None;
        }
        // The saved machine keeps the page's pick: it is one of the heads it now holds.
        let mut saved = ProfileCopy::of(&profile);
        saved.active_head = picked;
        let pointed =
            self.write_active_copy(active.id, &saved, active.page, ProfileChange::SaveAs, None);
        // The page's set mirror goes into the new record with its profile ids (every node gets
        // one) and the page is aligned to it, in the same step (ADR 0060 §6 amended 2026-11-16).
        profile.fixture_sets = self.save_set_mirror(active.id, now_ms, pointed);
        let write = self.manufacturing.machine.profiles.add(profile)?;
        self.manufacturing.machine.push_library_write(write);
        area.notice
    }

    /// Update profile (criterion 7): the user record the copy came from takes the copy's values
    /// and the page size (cut into the profile range); its sets stay as they are, they are live
    /// (`0113` criterion 10). No history step. Returns the notice.
    pub fn update_machine_profile(&mut self, now_ms: i64) -> Option<String> {
        let active = self.active_copy()?;
        let id = active.read.copy.id?;
        let area = clamp_work_area(active.page);
        let write = self.manufacturing.machine.profiles.update(
            &id,
            active.read.copy.values,
            area.value,
            now_ms,
        )?;
        self.manufacturing
            .machine
            .outbox
            .push(HostWrite::Library(write));
        area.notice
    }

    /// The size the connected machine reports (`x_mm`, `y_mm`), offered for the active output
    /// page (`specs/0131` criteria 1, 3, 4): derived on every read, no refusal is kept. `None`
    /// outside a laser page, for a copy that is not in the library, and when the report is no
    /// usable size or equals the copy's work area.
    #[must_use]
    pub fn machine_size_offer(&self, x_mm: f64, y_mm: f64) -> Option<[f64; 2]> {
        let active = self.active_copy()?;
        let id = active.read.copy.id.as_deref()?;
        self.manufacturing.machine.profiles.find(id)?;
        machine_size_offer(active.page, [x_mm, y_mm])
            .map(|size| [size.width.as_mm(), size.height.as_mm()])
    }

    /// Whether the machine reports a usable size, `$130` and `$131` within the profile range:
    /// the Machine block keeps the offer's place then, whether or not it differs (`specs/0131`
    /// UX notes §2).
    #[must_use]
    pub fn machine_size_reported(&self, x_mm: f64, y_mm: f64) -> bool {
        is_valid_work_side(x_mm) && is_valid_work_side(y_mm) && self.active_copy().is_some()
    }

    /// Use machine size (`specs/0131` criterion 2): after re-checking the offer, the copy and the
    /// page take the reported size in one step; a user profile the copy points at takes the new
    /// work area in a library write (its other values kept, no undo). Whether anything changed.
    pub fn use_machine_size(&mut self, x_mm: f64, y_mm: f64, now_ms: i64) -> bool {
        let Some([width, height]) = self.machine_size_offer(x_mm, y_mm) else {
            return false;
        };
        let Some(active) = self.active_copy() else {
            return false;
        };
        let area = DocumentSize::from_mm(width, height);
        if !self.write_active_copy(
            active.id,
            &active.read.copy,
            area,
            ProfileChange::UseMachineSize,
            None,
        ) {
            return false;
        }
        let record = active
            .read
            .copy
            .id
            .as_deref()
            .and_then(|id| self.manufacturing.machine.profiles.find(id))
            .filter(|record| !record.is_builtin())
            .cloned();
        if let Some(write) = record.and_then(|record| {
            self.manufacturing.machine.profiles.update(
                &record.id,
                record.values.clone(),
                area,
                now_ms,
            )
        }) {
            self.manufacturing.machine.push_library_write(write);
        }
        true
    }

    /// Duplicate (criterion 2): the new profile's id, made from `random`.
    pub fn duplicate_machine_profile(
        &mut self,
        id: &str,
        random: [u8; 16],
        now_ms: i64,
    ) -> Option<String> {
        let new_id = new_profile_id(random);
        let write = self
            .manufacturing
            .machine
            .profiles
            .duplicate(id, new_id.clone(), now_ms)?;
        self.manufacturing
            .machine
            .outbox
            .push(HostWrite::Library(write));
        Some(new_id)
    }

    /// Renames the user profile `id`; an empty name changes nothing. Returns the notice.
    pub fn rename_machine_profile(&mut self, id: &str, typed: &str, now_ms: i64) -> Option<String> {
        let limited = clamp_name(typed)?;
        let write = self
            .manufacturing
            .machine
            .profiles
            .rename(id, limited.value, now_ms)?;
        self.manufacturing
            .machine
            .outbox
            .push(HostWrite::Library(write));
        limited.notice
    }

    /// Deletes the user profile `id`; manufacturings keep their copy (criterion 3).
    pub fn delete_machine_profile(&mut self, id: &str) -> bool {
        let Some(write) = self.manufacturing.machine.profiles.delete(id) else {
            return false;
        };
        self.manufacturing
            .machine
            .outbox
            .push(HostWrite::Library(write));
        true
    }

    /// The connection of the chosen user profile (criterion 9): a library write, no history
    /// step. Returns the first notice.
    pub fn set_machine_connection(
        &mut self,
        address: &str,
        port: &str,
        baud: f64,
        now_ms: i64,
    ) -> Option<String> {
        let active = self.active_copy()?;
        let id = active.read.copy.id?;
        let address = clamp_address(address);
        let port = clamp_port(port);
        let baud = clamp_baud(baud)?;
        let connection = Connection {
            connector_address: address.value,
            controller_port: port.value,
            baud_rate: baud.value,
        };
        let write = self
            .manufacturing
            .machine
            .profiles
            .set_connection(&id, connection, now_ms);
        if let Some(write) = write {
            self.manufacturing
                .machine
                .outbox
                .push(HostWrite::Library(write));
        }
        address.notice.or(port.notice).or(baud.notice)
    }
}
