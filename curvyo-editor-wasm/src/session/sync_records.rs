//! `Session`'s record traffic with its room: local commits exported as updates (images first),
//! remote records imported at the start of a frame, and the room's snapshots adopted or merged.

use std::collections::BTreeSet;

use curvyo_document_core::{AssetHash, DocumentVersion, ObjectSnapshot};
use curvyo_sync_core::{RecordKind, SessionError};

use super::Session;
use super::workspace_channel::{BackgroundItem, BackgroundKind};

impl Session {
    /// Pushes the local commits since the last export as one update, after the bytes of any
    /// image they brought in (so a receiver never meets the reference before its picture).
    pub(super) fn sync_export(&mut self) {
        self.sync_export_held(true);
    }

    /// [`Self::sync_export`]; with `hold`, the edits of a workspace document made while its link
    /// is offline or refused stay in the document, so a Discard can drop them before they ever reach the
    /// outbox (criterion 51 h, c1 fix round 10); they go out when the link is back, or with the
    /// link when the document is left without Discard.
    pub(super) fn sync_export_held(&mut self, hold: bool) {
        if !self.export_may_run(hold) {
            return;
        }
        let version = self.document.version();
        let Some(link) = self.sync.as_ref() else {
            return;
        };
        if version == link.exported {
            return;
        }
        if link.workspace.as_ref().is_some_and(|c| c.stream.is_none()) {
            // A document outside the shared workspace sends nothing on its room.
            return;
        }
        if self.document.has_extended_path_history() {
            if let Some(link) = self.sync.as_mut() {
                link.notice(
                    "Documents with editable curves or width profiles cannot be shared yet."
                        .to_owned(),
                    true,
                );
            }
            return;
        }
        let Some(link) = self.sync.as_ref() else {
            return;
        };
        let Ok(bytes) = self.document.export_updates(&link.exported) else {
            return;
        };
        let Some(bytes) = self.workspace_payload(&bytes) else {
            return;
        };
        // Pictures are only scanned for when the store grew: reading every object per commit
        // would cost a 1,000-object document its frame budget (criterion 13).
        self.embed_used_fonts();
        let asset_total = self.document.asset_bytes();
        let new_assets: Vec<AssetHash> = if asset_total == link.asset_total {
            Vec::new()
        } else {
            self.referenced_assets()
                .into_iter()
                .filter(|hash| !link.assets.contains(hash))
                .collect()
        };
        let pictures: Vec<(AssetHash, Vec<u8>)> = new_assets
            .into_iter()
            .filter_map(|hash| {
                let bytes = self.document.asset(&hash)?.to_vec();
                Some((hash, bytes))
            })
            .collect();
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        link.asset_total = asset_total;
        let stream = link.workspace.as_ref().and_then(|c| c.stream);
        let document = stream.unwrap_or(super::sync_pushes::PLAIN);
        for (hash, picture) in pictures {
            let pushed = match stream {
                Some(stream) => link.client.push_stream(
                    RecordKind::Asset,
                    stream,
                    curvyo_sync_core::encode_inner_record(stream, self.peer, &picture),
                ),
                None => link.client.push(RecordKind::Asset, picture),
            };
            if let Ok(client_id) = pushed {
                link.pushed.asset(client_id, document, hash.clone());
                link.assets.insert(hash);
            }
        }
        let pushed = match stream {
            Some(stream) => link.client.push_stream(RecordKind::Update, stream, bytes),
            None => link.client.push(RecordKind::Update, bytes),
        };
        match pushed {
            Ok(client_id) => {
                link.pushed.update(client_id, document, version.clone());
                link.exported = version;
            }
            Err(SessionError::TooLarge) => {
                link.exported = version;
                link.notice("This change is too large to send.".to_owned(), true);
            }
            Err(_) => {}
        }
        self.sync_pump();
    }

    /// Whether the open document's commits may go out now: a live link that is not view only, a
    /// version no Discard kept back, no hold, and the bind's wait for the catch-up over.
    ///
    /// Edits kept back (a Discard) or held (offline, the room refusing writes) keep the export
    /// waiting, so a record applied meanwhile joins only what it holds into `exported` and never
    /// counts them as gone out (c1 fix round 11, architect review 4 R7). The leave's flush
    /// (`!hold`) of held edits sends what lies past `exported` at once.
    fn export_may_run(&mut self, hold: bool) -> bool {
        // A view-only document sends nothing (ADR dqvc decision 3).
        if self.document.is_view_only() {
            return false;
        }
        let version = self.document.version();
        let Some(link) = self.sync.as_mut() else {
            return false;
        };
        if link.ended.is_some() {
            return false;
        }
        let stream_open = link.workspace.as_ref().is_some_and(|c| c.stream.is_some());
        // Discarded edits never go out; an edit made after the Discard (its action did not leave
        // the document) builds on them, so from then on everything goes out as before.
        let kept_back = link.discarded.as_ref() == Some(&version);
        if !kept_back {
            link.discarded = None;
        }
        // Offline, or the room refuses writes (full, cannot store): the push that met the refusal
        // stays in the outbox and is tried again; later edits wait here.
        let refused = !link.online || link.client.write_blocked().is_some();
        if kept_back || (hold && stream_open && refused) {
            // A bind's wait keeps its own meaning: `exported` is not exact then, and the file
            // or the sweep sends what the room lacks.
            if stream_open && !link.export_wait {
                link.export_wait = true;
                link.held = true;
            }
            return false;
        }
        if !link.export_wait {
            return true;
        }
        // The catch-up's records count first (note 2026-12-17, S4).
        let waiting = !link.online || !link.remote.is_empty();
        if waiting {
            return !hold && link.held;
        }
        let joined = self.document.version_join(&link.exported, &link.synced);
        if let Some(link) = self.sync.as_mut() {
            link.export_wait = false;
            link.held = false;
            link.exported = joined;
        }
        true
    }

    /// Imports every waiting remote record in order; `true` when the document changed.
    pub(super) fn sync_apply_remote(&mut self) -> bool {
        let Some(link) = self.sync.as_mut() else {
            return false;
        };
        if link.remote.is_empty() {
            return false;
        }
        let records: Vec<(u64, RecordKind, Vec<u8>)> = link.remote.drain(..).collect();
        // A workspace document's received records wait for its file in the channel (they go
        // there when it is left or saved): they are no unsaved change of this device (c1 UX
        // pass 5, N21). A plain shared document's file has no such way, so they stay unsaved.
        // The same holds while a save's bytes are written and nothing changed here since its
        // pack: the save, once written, leaves no change of this device (c1 UX pass 6, N28).
        let version = self.document.version();
        let clean = link.workspace.is_some() && version == self.saved;
        let packed_clean = link.workspace.is_some() && self.packed.as_ref() == Some(&version);
        let mut changed = false;
        let mut rejected: Option<u64> = None;
        let mut missing: Option<u64> = None;
        for (seq, kind, bytes) in records {
            match self.apply_record_checked(kind, &bytes) {
                Ok(applied) => {
                    changed |= applied;
                    self.held_by_record(kind, &bytes);
                    self.workspace_applied((seq, false), true);
                }
                Err(pending) => {
                    if pending && self.workspace_channel().is_some() {
                        missing = missing.or(Some(seq));
                    } else {
                        rejected = rejected.or(Some(seq));
                    }
                    self.workspace_applied((seq, false), false);
                }
            }
        }
        if changed {
            changed |= self.retry_unapplied();
        }
        if let Some(seq) = rejected {
            // A refused record is never merged (criterion 25); the room is read again.
            self.record_rejected(seq);
        }
        if let Some(seq) = missing {
            // A workspace record that builds on history this device lacks is fetched again with
            // what it builds on (c1 fix round 7), without the rejection notice (round 8, S2).
            self.refetch(seq);
        }
        if changed {
            self.refresh_document_fonts();
        }
        if changed {
            self.drop_gone_from_selection();
        }
        if clean && changed {
            self.saved = self.document.version();
        }
        if packed_clean && changed {
            self.packed = Some(self.document.version());
        }
        self.discard_follows(&version);
        if let Some(link) = self.sync.as_mut() {
            if !link.export_wait {
                link.exported = self.document.version();
            }
            link.changed |= changed;
            if changed {
                link.revision = link.revision.wrapping_add(1);
            }
        }
        changed
    }

    /// Notes whether the open workspace document now holds the routed record `item` (its
    /// sequence, and whether it is an own sent edit, whose sequence is the cursor at its leave):
    /// one it does not hold keeps the marker's cursor before it and the workspace from "Synced",
    /// and is tried again when other records arrive (`specs/yccg-cloud` c1 fix round 7).
    pub(super) fn workspace_applied(&mut self, item: (u64, bool), applied: bool) {
        let Some(channel) = self.sync.as_mut().and_then(|l| l.workspace.as_mut()) else {
            return;
        };
        if channel.stream.is_none() {
            return;
        }
        if applied {
            channel.unapplied.remove(&item);
        } else {
            channel.unapplied.insert(item);
        }
    }

    /// Tries the routed records the open document does not hold again, oldest first, as long
    /// as one of them goes in (a record that waited for one that came later); `true` when the
    /// document changed.
    pub(super) fn retry_unapplied(&mut self) -> bool {
        let mut changed = false;
        loop {
            let Some(channel) = self.sync.as_ref().and_then(|l| l.workspace.as_ref()) else {
                return changed;
            };
            let mut waiting: Vec<BackgroundItem> = channel
                .unsaved
                .iter()
                .filter(|item| {
                    channel
                        .unapplied
                        .contains(&(item.seq, item.kind == BackgroundKind::Sent))
                })
                .cloned()
                .collect();
            if waiting.is_empty() {
                return changed;
            }
            waiting.sort_by_key(|item| item.seq);
            let mut progress = false;
            for item in waiting {
                let kind = match item.kind {
                    BackgroundKind::Update | BackgroundKind::Sent => RecordKind::Update,
                    BackgroundKind::Container => RecordKind::Snapshot,
                    BackgroundKind::Asset => RecordKind::Asset,
                };
                if self.apply_record(kind, &item.bytes).is_some() {
                    if item.kind != BackgroundKind::Sent {
                        self.held_by_record(kind, &item.bytes);
                    }
                    self.workspace_applied((item.seq, item.kind == BackgroundKind::Sent), true);
                    progress = true;
                    changed = true;
                }
            }
            if !progress {
                return changed;
            }
        }
    }

    /// Applies one remote record: `Some(true)` when the document changed, `None` when the record
    /// did not import and is rejected (criterion 25).
    fn apply_record(&mut self, kind: RecordKind, bytes: &[u8]) -> Option<bool> {
        self.apply_record_checked(kind, bytes).ok()
    }

    /// [`Session::apply_record`] that tells why a record did not import: `Err(true)` when it
    /// builds on history this document lacks, `Err(false)` when it is refused.
    fn apply_record_checked(&mut self, kind: RecordKind, bytes: &[u8]) -> Result<bool, bool> {
        match kind {
            RecordKind::Update => match self.document.import_shared_updates(bytes) {
                Ok(()) => Ok(true),
                Err(error) => Err(error == curvyo_document_core::SyncError::Pending),
            },
            RecordKind::Asset => {
                let Ok(hash) = self.document.insert_asset(bytes) else {
                    return Ok(false);
                };
                if let Some(link) = self.sync.as_mut() {
                    link.assets.insert(hash);
                }
                Ok(true)
            }
            RecordKind::Snapshot => self.merge_snapshot(bytes).then_some(true).ok_or(false),
        }
    }

    /// What a remote delete took from the selection leaves it (lazy resolve, ADR 0009 §2).
    pub(super) fn drop_gone_from_selection(&mut self) {
        let ids = self.selection.ids();
        if ids.iter().all(|id| self.document.object(*id).is_some()) {
            return;
        }
        let kept: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| self.document.object(*id).is_some())
            .collect();
        self.selection.set(&kept);
    }

    /// A member's snapshot (its cursor lay before the room's snapshot, or it resyncs) merges
    /// into the replica. `false` when it does not open or merge.
    pub(super) fn merge_snapshot(&mut self, bytes: &[u8]) -> bool {
        let received = match curvyo_document_core::unpack(self.peer.wrapping_add(1), bytes) {
            Ok(received) => received,
            // A snapshot of a peer that now uses a feature this build cannot work with: not merged,
            // the session pauses (ADR dqvc, Sync). Not a rejection, which would resync forever.
            Err(curvyo_document_core::OpenError::FeatureRequired { feature, since }) => {
                self.go_view_only_for_peer_feature(curvyo_document_core::ReadOnlyNotice {
                    feature,
                    since,
                });
                return true;
            }
            Err(_) => return false,
        };
        if let Some(notice) = received.read_only_notice() {
            self.go_view_only_for_peer_feature(notice);
        }
        if received.has_extended_path_history() {
            return false;
        }
        let Ok(all) = received.export_updates(&DocumentVersion::never()) else {
            return false;
        };
        for hash in received_assets(&received) {
            if let Some(picture) = received.asset(&hash) {
                let _ = self.document.insert_asset(&picture);
            }
        }
        self.document.import_updates(&all).is_ok()
    }

    /// The assets the document's images reference.
    pub(super) fn referenced_assets(&self) -> BTreeSet<AssetHash> {
        received_assets(&self.document)
    }

    /// A record of the open workspace document's stream, applied: the room holds it, so the
    /// acknowledged version advances when the record starts inside it, and a picture is the
    /// room's (note 2026-12-17, S4 and S5). An export still waiting takes it as gone out too.
    fn held_by_record(&mut self, kind: RecordKind, bytes: &[u8]) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        let Some(channel) = link.workspace.as_mut() else {
            return;
        };
        let Some(stream) = channel.stream else {
            return;
        };
        let held = match kind {
            RecordKind::Update => self.document.held_after(&link.synced, bytes),
            RecordKind::Asset => {
                channel.room_holds(stream, &[AssetHash::of(bytes)]);
                return;
            }
            RecordKind::Snapshot => {
                let Ok(received) = curvyo_document_core::unpack(self.peer.wrapping_add(3), bytes)
                else {
                    return;
                };
                self.document
                    .version_join(&link.synced, &received.version())
            }
        };
        if link.export_wait {
            link.exported = self.document.version_join(&link.exported, &held);
        }
        link.synced = held;
    }
}

/// The assets the images of `document` reference, with its fonts and tables.
pub(super) fn received_assets(document: &curvyo_document_core::Document) -> BTreeSet<AssetHash> {
    document
        .read_objects()
        .objects
        .iter()
        .filter_map(|o| match o {
            ObjectSnapshot::Image(image) => Some(image.asset.clone()),
            _ => None,
        })
        .chain(document.used_font_hashes())
        .chain(document.used_table_hashes())
        .collect()
}
