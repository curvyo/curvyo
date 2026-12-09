//! The device group's library stream as this session's libraries see it (ADR 0062 decision 5,
//! `specs/0116-library-sync` criteria 3, 7 to 15, 21 to 27): arrivals applied through the
//! record merge, host writes queued, local edits tapped for the group's list. Every notice is
//! `curvyo-ui-core::library_text`'s.

use curvyo_document_core::LibraryKind;
use curvyo_laser_core::library::{Material, MaterialRead, PhotoWrite, remove_photo};
use curvyo_laser_core::{
    LibraryWrite, MergeReason, RecordMerge, conflict_id, read_record as read_machine,
    record_file_name, write_record as write_machine,
};
use curvyo_ui_core::library_text as texts;
use curvyo_ui_core::preset_record::{read_preset, write_preset};

use crate::device_group_glue::{ArrivalChange, DeviceGroupGlue};

use super::Session;
use super::materials::MaterialWrite;

/// One local library edit, tapped from the host write lists for the group's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryEdit {
    /// The record `id` was written with `text` (a new item or an edit).
    Write {
        /// Which library.
        kind: LibraryKind,
        /// The record id.
        id: String,
        /// The record text.
        text: String,
    },
    /// The record `id` was deleted.
    Remove {
        /// Which library.
        kind: LibraryKind,
        /// The record id.
        id: String,
    },
}

/// What the session keeps for the library sync: the local edits not yet handed to the group's
/// list, and the notices of the arrivals not yet shown.
#[derive(Debug, Default)]
pub(in crate::session) struct LibrarySyncState {
    pub(in crate::session) edits: Vec<LibraryEdit>,
    pub(in crate::session) notices: std::collections::VecDeque<String>,
    /// An arrival changed a local record or queued a host write since the page last asked.
    pub(in crate::session) applied: bool,
    /// The host's loads seen: 1 the materials, 2 the machine profiles. The entries the group
    /// held before this session are applied only once both are in (`specs/0159` L4).
    pub(in crate::session) loaded: u8,
}

impl LibrarySyncState {
    /// Taps a library write the host write list produced.
    pub(in crate::session) fn tap_write(&mut self, kind: LibraryKind, id: &str, text: &str) {
        self.edits.push(LibraryEdit::Write {
            kind,
            id: id.to_owned(),
            text: text.to_owned(),
        });
    }

    /// Taps a library removal the host write list produced.
    pub(in crate::session) fn tap_remove(&mut self, kind: LibraryKind, id: &str) {
        self.edits.push(LibraryEdit::Remove {
            kind,
            id: id.to_owned(),
        });
    }
}

/// The photo removals deleted with `material` (ADR 0058 §4).
fn photo_removals(material: &Material) -> Vec<PhotoWrite> {
    material
        .tests
        .iter()
        .filter_map(|test| {
            test.photo
                .map(|kind| remove_photo(&material.id, test.id, kind))
        })
        .collect()
}

impl Session {
    /// Every local machine and material record as `(kind, id, text)`, for the first sync
    /// (criterion 3) and the rows of task 7.
    #[must_use]
    pub fn library_items(&self) -> Vec<(LibraryKind, String, String)> {
        let mut items = Vec::new();
        for profile in self.manufacturing.machine.profiles.listed() {
            if self.manufacturing.machine.profiles.is_user(&profile.id) {
                items.push((
                    LibraryKind::Machine,
                    profile.id.clone(),
                    write_machine(profile),
                ));
            }
        }
        // The maker's cutter profiles travel in the same machines list (`0159` criterion 18).
        for profile in &self.manufacturing.plotter.profiles {
            items.push((
                LibraryKind::Machine,
                profile.id.clone(),
                curvyo_cutter_core::write_record(profile),
            ));
        }
        // And the embroidery profiles (`0160` criterion 2).
        for profile in &self.manufacturing.embroidery.profiles {
            items.push((
                LibraryKind::Machine,
                profile.id.clone(),
                curvyo_embroidery_core::write_record(profile),
            ));
        }
        // And the CNC profiles (`0161` criterion 2).
        for profile in &self.manufacturing.cnc.profiles {
            items.push((
                LibraryKind::Machine,
                profile.id.clone(),
                crate::session::cnc::write_record(profile),
            ));
        }
        for read in self.materials.library().listed() {
            if matches!(read, MaterialRead::Loaded(_))
                && let Some(text) = self.materials.library().text(read.id())
            {
                items.push((LibraryKind::Material, read.id().to_owned(), text.to_owned()));
            }
        }
        // And the fabrics in the same list (`0160` criterion 100, `0159` L2).
        for fabric in &self.manufacturing.embroidery.fabrics.own {
            items.push((
                LibraryKind::Material,
                fabric.id.clone(),
                curvyo_embroidery_core::write_fabric_record(fabric),
            ));
        }
        // And the cutter materials (`0159` criterion 63).
        for material in &self.manufacturing.plotter.materials.own {
            items.push((
                LibraryKind::Material,
                material.id.clone(),
                curvyo_cutter_core::write_material_record(material),
            ));
        }
        // And the CNC materials (`specs/hhhm-cnc-materials` criterion 11).
        for (id, text) in self.manufacturing.cnc.materials.texts() {
            items.push((LibraryKind::Material, id, text));
        }
        // And the CNC tools in their own map (`0161` criterion 67, CN23).
        for (id, text) in self.manufacturing.cnc.tools.texts() {
            items.push((LibraryKind::Tool, id, text));
        }
        // And the palettes in their own map (`specs/0022-color-management` R6, ADR 09q8).
        for (id, text) in self.palettes_texts() {
            items.push((LibraryKind::Palette, id, text));
        }
        items
    }

    /// The first sync (criterion 3): writes every local item of this device on. How many were
    /// written.
    pub fn library_first_sync(&mut self, group: &mut DeviceGroupGlue) -> usize {
        let items = self.library_items();
        group.library_first_sync(&items)
    }

    /// The per-item toggle (criteria 3, 4, 10): on writes the local record's text, off keeps
    /// the marker entry. Whether the item is on or off now.
    pub fn library_switch(
        &mut self,
        group: &mut DeviceGroupGlue,
        kind: LibraryKind,
        id: &str,
        on: bool,
    ) -> bool {
        if !on {
            group.library_switch_off(kind, id);
            return false;
        }
        match self.library_local_text(kind, id) {
            Some(text) => {
                group.library_set(kind, id, &text);
                true
            }
            None => false,
        }
    }

    /// Feeds this session's local library edits to the group's list, then applies the entries
    /// that arrived; the next notice, empty when there was none.
    pub fn library_sync_pump(&mut self, group: &mut DeviceGroupGlue) -> String {
        let edits = std::mem::take(&mut self.library.edits);
        group.library_local_edits(edits);
        self.apply_library_arrivals(group);
        self.take_library_notice().unwrap_or_default()
    }

    /// The library entries that arrived in the group, applied against the local records
    /// through the merge (ADR 0062 decision 5).
    pub fn apply_library_arrivals(&mut self, group: &mut DeviceGroupGlue) {
        // L4: an entry held before this session with no local record arrives once, after the
        // host loaded the local records (else every record would look missing).
        let held = if self.library.loaded == 3 {
            group.take_library_held()
        } else {
            Vec::new()
        };
        let mut arrivals: Vec<_> = held
            .into_iter()
            .filter(|arrival| self.library_local_text(arrival.kind, &arrival.id).is_none())
            .collect();
        arrivals.extend(group.take_library_arrivals());
        let mut machines = 0;
        let mut materials = 0;
        let mut presets = 0;
        let mut tools = 0;
        let mut palettes = 0;
        let mut only: Option<(LibraryKind, String)> = None;
        for arrival in arrivals {
            match arrival.change {
                ArrivalChange::Arrived {
                    sync: true,
                    text: Some(text),
                    previous,
                } => {
                    if self.library_arrived(
                        group,
                        arrival.kind,
                        &arrival.id,
                        &text,
                        previous.as_deref(),
                    ) {
                        only = Some((arrival.kind, arrival.id.clone()));
                        match arrival.kind {
                            LibraryKind::Machine => machines += 1,
                            LibraryKind::Material => materials += 1,
                            LibraryKind::GeneratorPreset => presets += 1,
                            LibraryKind::Tool => tools += 1,
                            LibraryKind::Palette => palettes += 1,
                        }
                    }
                }
                ArrivalChange::SwitchedOff => {
                    self.library
                        .notices
                        .push_back(texts::SYNC_OFF_NOTICE.to_owned());
                }
                ArrivalChange::Removed { previous } => {
                    if arrival.kind == LibraryKind::Palette {
                        self.palette_removed(group, &arrival.id, previous.as_deref());
                    } else {
                        self.library_removed(arrival.kind, &arrival.id);
                    }
                }
                ArrivalChange::Arrived { sync: false, .. }
                | ArrivalChange::Arrived {
                    sync: true,
                    text: None,
                    ..
                } => {}
            }
        }
        let notice = if machines + materials + presets + tools + palettes == 1
            && let Some((kind, id)) = only
            && let Some(name) = self.library_arrival_name(kind, &id)
        {
            match kind {
                LibraryKind::Machine => texts::machine_arrived_notice(&name),
                LibraryKind::Material => texts::material_arrived_notice(&name),
                LibraryKind::GeneratorPreset => texts::preset_arrived_notice(&name),
                LibraryKind::Tool => texts::tool_arrived_notice(&name),
                LibraryKind::Palette => texts::palette_arrived_notice(&name),
            }
        } else if palettes > 0 {
            texts::library_palettes_arrived_notice(machines, materials, presets, tools, palettes)
        } else if tools > 0 {
            texts::library_tools_arrived_notice(machines, materials, presets, tools)
        } else if machines + materials + presets > 0 {
            texts::library_arrived_notice(0, machines, materials, presets)
        } else {
            return;
        };
        self.library.notices.push_back(notice);
    }

    /// Whether arrivals changed local records or queued host writes since the last call: the
    /// page then flushes the writes and re-reads its rows, notice or none (an edit of an item
    /// the device holds is applied without a notice).
    pub fn take_library_applied(&mut self) -> bool {
        std::mem::take(&mut self.library.applied)
    }

    /// The next notice of a library arrival, once.
    pub fn take_library_notice(&mut self) -> Option<String> {
        self.library.notices.pop_front()
    }

    /// A synced item's name from the local record that holds it now, for its notice.
    fn library_arrival_name(&self, kind: LibraryKind, id: &str) -> Option<String> {
        match kind {
            LibraryKind::Machine => self
                .manufacturing
                .machine
                .profiles
                .find(id)
                .map(|profile| profile.values.name.clone())
                .or_else(|| {
                    self.manufacturing
                        .plotter
                        .find(id)
                        .map(|profile| profile.values.name.clone())
                })
                .or_else(|| {
                    self.manufacturing
                        .embroidery
                        .find(id)
                        .map(|profile| profile.values.name.clone())
                })
                .or_else(|| {
                    self.manufacturing
                        .cnc
                        .find(id)
                        .map(|profile| profile.values.name.clone())
                }),
            LibraryKind::Material => self.material_record_name(id),
            LibraryKind::GeneratorPreset => self.preset_name(id),
            LibraryKind::Tool => self.manufacturing.cnc.tools.find(id).map(|t| t.tool.name()),
            LibraryKind::Palette => self.palettes_name(id),
        }
    }

    /// The local record text of the item, if this device holds it.
    fn library_local_text(&self, kind: LibraryKind, id: &str) -> Option<String> {
        match kind {
            LibraryKind::Machine => self.machine_record_text(id),
            LibraryKind::Material => self.material_record_text(id),
            LibraryKind::GeneratorPreset => self.preset_text(id),
            LibraryKind::Tool => self.manufacturing.cnc.tools.text(id),
            LibraryKind::Palette => self.palettes_text(id),
        }
    }

    /// One arrived record text against the local record of the same id: the merge decides
    /// (ADR 0062 decision 5); the loser becomes the conflict copy, a local winner is written
    /// back to the stream. A local record that still equals the entry's `previous` text was not
    /// edited here: the arrival is an edit of the other device, not a conflict, and keeps no
    /// copy. Whether the item is new to this device: only a new item is an arrival of the
    /// notice (UX notes section 5), an edit of an item the device holds is applied silently.
    fn library_arrived(
        &mut self,
        group: &mut DeviceGroupGlue,
        kind: LibraryKind,
        id: &str,
        text: &str,
        previous: Option<&str>,
    ) -> bool {
        let local = self.library_local_text(kind, id);
        let merge = Self::record_merge(kind, id, text, local.as_deref());
        match merge {
            // Another machine family's record is its own merge's to take, with no notice (ADR
            // 0097 §4).
            RecordMerge::Same
            | RecordMerge::SkipIncoming {
                reason: MergeReason::OtherFamily,
            } => false,
            RecordMerge::IncomingWins { loser } => {
                self.library_write_local(kind, id, text);
                let arrived = local.is_none();
                if let Some(loser) = loser.filter(|loser| Some(loser.as_str()) != previous) {
                    self.library_conflict(kind, id, &loser);
                }
                arrived
            }
            RecordMerge::LocalWins { conflict } => {
                // A palette's copy is made by the device whose local text lost; the winner's
                // device makes none (ADR 09q8 decision 4), so each conflict is copied once.
                if kind != LibraryKind::Palette && local.as_deref() != previous {
                    self.library_conflict(kind, id, &conflict);
                }
                if let Some(winner) = local {
                    group.library_set(kind, id, &winner);
                }
                false
            }
            RecordMerge::SkipIncoming { reason } => {
                let notice = match reason {
                    MergeReason::Damaged => texts::DAMAGED_NOTICE,
                    MergeReason::Newer => texts::NEWER_NOTICE,
                    MergeReason::Older | MergeReason::OtherFamily => texts::OLDER_NOTICE,
                };
                self.library.notices.push_back(notice.to_owned());
                false
            }
            RecordMerge::LocalNewer { conflict } => {
                self.library_conflict(kind, id, &conflict);
                self.library
                    .notices
                    .push_back(texts::LOCAL_NEWER_NOTICE.to_owned());
                false
            }
        }
    }

    /// The winner becomes the local record, written through the existing host write paths with
    /// the exact text that travelled (criterion 7).
    fn library_write_local(&mut self, kind: LibraryKind, id: &str, text: &str) {
        self.library.applied = true;
        match kind {
            LibraryKind::Machine => {
                if let Ok(profile) = read_machine(&record_file_name(id), text) {
                    let _ = self.manufacturing.machine.profiles.add(profile);
                } else if let Ok(profile) =
                    curvyo_cutter_core::read_record(&record_file_name(id), text)
                {
                    self.manufacturing.plotter.put(profile);
                } else if let Ok(profile) =
                    curvyo_embroidery_core::read_record(&record_file_name(id), text)
                {
                    self.manufacturing.embroidery.put(profile);
                } else if let Ok(profile) =
                    crate::session::cnc::read_record(&record_file_name(id), text)
                {
                    self.manufacturing.cnc.put(profile);
                }
                self.manufacturing.machine.queue(LibraryWrite::Write {
                    id: id.to_owned(),
                    text: text.to_owned(),
                });
            }
            LibraryKind::Material => {
                self.restore_material_record(id, text);
                self.materials.queue(MaterialWrite::Write {
                    id: id.to_owned(),
                    text: text.to_owned(),
                });
            }
            LibraryKind::GeneratorPreset => {
                self.generator_presets.library.put(id, text);
                self.queue_preset_write(LibraryWrite::Write {
                    id: id.to_owned(),
                    text: text.to_owned(),
                });
            }
            LibraryKind::Palette => self.palette_arrived_text(id, text),
            LibraryKind::Tool => {
                // The exact text travels: written as it came, read back into the library.
                if let Ok(tool) = curvyo_cnc_core::read_tool_record(&record_file_name(id), text) {
                    self.manufacturing.cnc.tools.put(tool);
                    if let Some(LibraryWrite::Write { text: queued, .. }) =
                        self.manufacturing.cnc.tools.outbox.last_mut()
                    {
                        text.clone_into(queued);
                    }
                }
            }
        }
    }

    /// The loser of a merge becomes the conflict copy `<uuid>.conflict` (ADR 0062 decision 5),
    /// a host write beside the record, renamed "<name> (from your devices)" (criterion 9) when
    /// its text parses; the notice names the copy.
    fn library_conflict(&mut self, kind: LibraryKind, id: &str, loser: &str) {
        self.library.applied = true;
        if kind == LibraryKind::Palette {
            self.palette_conflict(id, loser);
            return;
        }
        if kind == LibraryKind::GeneratorPreset {
            let fresh = self.new_record_id();
            let (text, name) = preset_conflict_copy(&fresh, id, loser);
            self.generator_presets.library.put(&fresh, &text);
            self.queue_preset_write(LibraryWrite::Write { id: fresh, text });
            self.library.notices.push_back(match name {
                Some(name) => texts::preset_conflict_notice(&name),
                None => texts::CONFLICT_UNNAMED_NOTICE.to_owned(),
            });
            return;
        }
        let copy = conflict_id(id);
        let (text, name) = Self::conflict_copy(kind, id, loser);
        match kind {
            LibraryKind::Machine => {
                self.manufacturing
                    .machine
                    .queue(LibraryWrite::Write { id: copy, text });
            }
            LibraryKind::Material => {
                self.materials
                    .queue(MaterialWrite::Write { id: copy, text });
            }
            LibraryKind::Tool => {
                self.manufacturing
                    .cnc
                    .tools
                    .outbox
                    .push(LibraryWrite::Write { id: copy, text });
            }
            LibraryKind::GeneratorPreset | LibraryKind::Palette => {}
        }
        let notice = match name {
            Some(name) => texts::conflict_notice(&name),
            None => texts::CONFLICT_UNNAMED_NOTICE.to_owned(),
        };
        self.library.notices.push_back(notice);
    }

    /// A deleted synced item (criterion 11): the local record goes with its photos and retired
    /// test ids, through the existing host write paths.
    pub(in crate::session) fn library_removed(&mut self, kind: LibraryKind, id: &str) {
        let name = self.library_arrival_name(kind, id);
        let gone = match kind {
            LibraryKind::Machine => {
                let write = self
                    .manufacturing
                    .machine
                    .profiles
                    .delete(id)
                    .or_else(|| {
                        let plotter = &mut self.manufacturing.plotter.profiles;
                        let at = plotter.iter().position(|p| p.id == id)?;
                        plotter.remove(at);
                        Some(LibraryWrite::Remove { id: id.to_owned() })
                    })
                    .or_else(|| {
                        let embroidery = &mut self.manufacturing.embroidery.profiles;
                        let at = embroidery.iter().position(|p| p.id == id)?;
                        embroidery.remove(at);
                        Some(LibraryWrite::Remove { id: id.to_owned() })
                    })
                    .or_else(|| {
                        let cnc = &mut self.manufacturing.cnc.profiles;
                        let at = cnc.iter().position(|p| p.id == id)?;
                        cnc.remove(at);
                        Some(LibraryWrite::Remove { id: id.to_owned() })
                    });
                let Some(write) = write else {
                    return;
                };
                self.manufacturing.machine.queue(write);
                true
            }
            LibraryKind::Material
                if self.manufacturing.embroidery.fabrics.remove(id)
                    || self.manufacturing.plotter.materials.remove(id)
                    || self.manufacturing.cnc.materials.remove(id) =>
            {
                self.materials
                    .queue(MaterialWrite::Remove { id: id.to_owned() });
                true
            }
            LibraryKind::Material => {
                let Ok((write, material)) = self.materials.library_mut().delete(id) else {
                    return;
                };
                self.materials.queue(write.into());
                if let Some(material) = material {
                    for photo in photo_removals(&material) {
                        self.materials.queue_photo(photo);
                    }
                    self.retire_test_ids(material.tests.iter().map(|test| test.id).collect());
                }
                true
            }
            LibraryKind::GeneratorPreset => {
                let Some(write) = self.generator_presets.library.delete(id) else {
                    return;
                };
                self.queue_preset_write(write);
                true
            }
            LibraryKind::Tool => self.manufacturing.cnc.tools.remove(id),
            // A palette goes through `palette_removed` and its rule (ADR 09q8 decision 5).
            LibraryKind::Palette => return,
        };
        if gone {
            self.library.applied = true;
            self.library.notices.push_back(match name {
                Some(name) => texts::deleted_notice(&name),
                None => texts::DELETED_UNNAMED_NOTICE.to_owned(),
            });
        }
    }
}

/// A preset conflict's loser as a visible local preset (`0151` criterion 27, ADR 0105 decision
/// 6): the fresh id `fresh`, named "`<name>` (from your devices)", toggle off (no entry), with the
/// loser's own name for the notice; a loser that does not read is kept as it travelled under the
/// fresh id and lists disabled.
fn preset_conflict_copy(fresh: &str, id: &str, loser: &str) -> (String, Option<String>) {
    match read_preset(&record_file_name(id), loser) {
        Ok(mut preset) => {
            let original = std::mem::take(&mut preset.name);
            preset.name = texts::conflict_copy_name(&original);
            fresh.clone_into(&mut preset.id);
            (write_preset(&preset), Some(original))
        }
        Err(_) => (loser.to_owned(), None),
    }
}
