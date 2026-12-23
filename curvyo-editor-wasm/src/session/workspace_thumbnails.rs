//! The thumbnails of a cloud workspace's document rows (`specs/yccg-cloud` criteria 46 and 48,
//! plan C2.3, Frage 1hhm B): which ones this device holds, which to ask for after the list
//! arrived or changed, which arrived for the host to store, and which picture a row shows.
//!
//! The host holds the pictures (the browser's `<id>|t|<doc>`) and tells the session their hashes
//! at the link's start; the session asks for every document whose list `thumb` differs from the
//! held hash, never by the rows shown. A held picture stays shown while a newer one is asked for
//! (criterion 46 c); an answer that is absent, refused by the session's checks or whose hash is
//! not the list's leaves the placeholder and is not asked again on this link (46 d).

use std::collections::BTreeMap;

use curvyo_document_core::DocumentVersion;
use curvyo_sync_core::thumbnail_hash;

use super::Session;
use super::workspace_tree::file_path;

/// One document's thumbnail as this link knows it: the held hash and what is pending.
#[derive(Debug, Default)]
pub(super) struct ThumbBook {
    /// The hash of the picture the host holds, by document.
    held: BTreeMap<[u8; 16], [u8; 16]>,
    /// The register asked for and not answered, by document.
    asked: BTreeMap<[u8; 16], [u8; 16]>,
    /// The register whose answer was unusable, by document: not asked again on this link.
    failed: BTreeMap<[u8; 16], [u8; 16]>,
    /// Pictures that arrived for the host to store: document, hash, PNG.
    arrived: Vec<([u8; 16], [u8; 16], Vec<u8>)>,
    /// The list version last looked at, `None` to look again.
    checked: Option<DocumentVersion>,
}

impl ThumbBook {
    /// The host's held pictures at the link's start.
    pub(super) fn hold(&mut self, held: impl IntoIterator<Item = ([u8; 16], [u8; 16])>) {
        self.held.extend(held);
        self.checked = None;
    }

    /// The documents of `registers` (document, its list `thumb`) to ask for: held under another
    /// hash or not at all, and neither asked nor failed for this register.
    pub(super) fn wanted(&self, registers: &[([u8; 16], [u8; 16])]) -> Vec<[u8; 16]> {
        registers
            .iter()
            .filter(|(document, hash)| {
                self.held.get(document) != Some(hash)
                    && self.asked.get(document) != Some(hash)
                    && self.failed.get(document) != Some(hash)
            })
            .map(|(document, _)| *document)
            .collect()
    }

    /// The documents of `registers` named by `asked` were asked for (only those the session
    /// sent: one it still waits for keeps its earlier register here).
    pub(super) fn asked(&mut self, registers: &[([u8; 16], [u8; 16])], asked: &[[u8; 16]]) {
        for (document, hash) in registers {
            if asked.contains(document) {
                self.asked.insert(*document, *hash);
            }
        }
    }

    /// The answer for `document`: kept when it is a picture whose hash is `register`, else the
    /// register is marked failed.
    pub(super) fn answered(
        &mut self,
        document: [u8; 16],
        png: Option<Vec<u8>>,
        register: Option<[u8; 16]>,
    ) {
        let Some(asked) = self.asked.remove(&document) else {
            return;
        };
        let hash = png.as_deref().map(thumbnail_hash);
        match (png, hash, register) {
            (Some(png), Some(hash), Some(register)) if hash == register => {
                self.held.insert(document, hash);
                self.failed.remove(&document);
                self.arrived.push((document, hash, png));
            }
            _ => {
                self.failed.insert(document, asked);
            }
        }
        // The register may have moved on meanwhile: the next look decides again.
        self.checked = None;
    }

    /// The hash of the held picture `document`'s row shows under its list `thumb` `register`:
    /// the held one when it is current, or while a newer one is asked for; else none.
    pub(super) fn shown(&self, document: [u8; 16], register: Option<[u8; 16]>) -> Option<[u8; 16]> {
        let register = register?;
        let held = *self.held.get(&document)?;
        (held == register || self.asked.get(&document) == Some(&register)).then_some(held)
    }

    /// The link went offline: the questions are dropped and asked again once online.
    pub(super) fn lost(&mut self) {
        self.asked.clear();
        self.checked = None;
    }
}

impl Session {
    /// The pictures the host holds for the open link's workspace: (document, hash). Called at
    /// the link's start (the browser's `<id>|t|<doc>` keys).
    pub fn workspace_hold_thumbnails(&mut self, held: &[([u8; 16], [u8; 16])]) {
        if let Some(channel) = self.workspace_channel_mut() {
            channel.thumbs.hold(held.iter().copied());
        }
    }

    /// Asks for the thumbnails the workspace's list names and this device does not hold under
    /// that hash, once the list changed since the last look (the browser calls this on its pump;
    /// a desktop shows pictures from its files and never does). Returns how many were asked.
    pub fn workspace_ask_thumbnails(&mut self) -> usize {
        let Some(link) = self.sync.as_mut() else {
            return 0;
        };
        let Some(channel) = link.workspace.as_mut().filter(|c| !c.joining) else {
            return 0;
        };
        if !link.client.is_online() {
            channel.thumbs.lost();
            return 0;
        }
        let version = channel.list.version();
        if channel.thumbs.checked.as_ref() == Some(&version) {
            return 0;
        }
        let registers: Vec<([u8; 16], [u8; 16])> = channel
            .list
            .entries()
            .into_iter()
            .filter_map(|entry| Some((entry.document?, entry.thumb?)))
            .collect();
        let wanted = channel.thumbs.wanted(&registers);
        if wanted.is_empty() {
            channel.thumbs.checked = Some(version);
            return 0;
        }
        let Ok(asked) = link.client.fetch_thumbnails(&wanted) else {
            return 0;
        };
        channel.thumbs.asked(&registers, &asked);
        channel.thumbs.checked = Some(version);
        asked.len()
    }

    /// A `Thumbnail` answer: checked against the list's `thumb` of `document` now.
    pub(super) fn workspace_thumbnail_arrived(&mut self, document: [u8; 16], png: Option<Vec<u8>>) {
        let Some(channel) = self.workspace_channel_mut() else {
            return;
        };
        let register = channel
            .list
            .entries()
            .into_iter()
            .find(|entry| entry.document == Some(document))
            .and_then(|entry| entry.thumb);
        channel.thumbs.answered(document, png, register);
    }

    /// One picture that arrived, for the host to store (and keep: thumbnails are never evicted):
    /// `document [16] ‖ hash [16] ‖ png`; `None` when none waits.
    pub fn workspace_take_thumbnail(&mut self) -> Option<Vec<u8>> {
        let channel = self.workspace_channel_mut()?;
        if channel.thumbs.arrived.is_empty() {
            return None;
        }
        let (document, hash, png) = channel.thumbs.arrived.remove(0);
        let mut out = Vec::with_capacity(32 + png.len());
        out.extend_from_slice(&document);
        out.extend_from_slice(&hash);
        out.extend_from_slice(&png);
        Some(out)
    }

    /// Each document row with a held picture to show: its row's file path (with `.curvyo`), document and the picture's
    /// hash (`ThumbBook::shown`).
    #[must_use]
    pub fn workspace_shown_thumbnails(&self) -> Vec<(Vec<String>, [u8; 16], [u8; 16])> {
        let Some(channel) = self.workspace_channel().filter(|c| !c.joining) else {
            return Vec::new();
        };
        channel
            .list
            .entries()
            .into_iter()
            .filter_map(|entry| {
                let document = entry.document?;
                let hash = channel.thumbs.shown(document, entry.thumb)?;
                Some((file_path(&entry.path), document, hash))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D1: [u8; 16] = [1; 16];
    const D2: [u8; 16] = [2; 16];

    fn png(fill: u8) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.resize(64, fill);
        bytes
    }

    #[test]
    fn only_documents_not_held_under_their_register_are_asked_once() {
        let mut book = ThumbBook::default();
        let h1 = thumbnail_hash(&png(1));
        book.hold([(D1, h1)]);
        let registers = [(D1, h1), (D2, thumbnail_hash(&png(2)))];
        assert_eq!(book.wanted(&registers), vec![D2]);
        book.asked(&registers, &[D2]);
        assert!(book.wanted(&registers).is_empty(), "asked once");
        book.lost();
        assert_eq!(book.wanted(&registers), vec![D2], "again after a lost link");
    }

    #[test]
    fn a_matching_answer_is_held_and_handed_out_a_mismatch_fails_once() {
        let mut book = ThumbBook::default();
        let h2 = thumbnail_hash(&png(2));
        book.asked(&[(D2, h2)], &[D2]);
        book.answered(D2, Some(png(2)), Some(h2));
        assert_eq!(book.shown(D2, Some(h2)), Some(h2));
        assert_eq!(book.arrived.len(), 1);
        // Another picture than the list names: the placeholder, not asked again.
        let h1 = [9; 16];
        book.asked(&[(D1, h1)], &[D1]);
        book.answered(D1, Some(png(1)), Some(h1));
        assert_eq!(book.shown(D1, Some(h1)), None);
        assert_eq!(book.wanted(&[(D1, h1)]), Vec::<[u8; 16]>::new());
        // No blob at all: the same.
        let mut none = ThumbBook::default();
        none.asked(&[(D1, h1)], &[D1]);
        none.answered(D1, None, Some(h1));
        assert_eq!(none.shown(D1, Some(h1)), None);
        assert_eq!(none.wanted(&[(D1, h1)]), Vec::<[u8; 16]>::new());
    }

    #[test]
    fn the_old_picture_stays_while_the_newer_is_asked_and_goes_when_it_fails() {
        let mut book = ThumbBook::default();
        let old = thumbnail_hash(&png(1));
        let new = thumbnail_hash(&png(3));
        book.hold([(D1, old)]);
        assert_eq!(book.shown(D1, Some(new)), None, "not asked yet");
        book.asked(&[(D1, new)], &[D1]);
        assert_eq!(
            book.shown(D1, Some(new)),
            Some(old),
            "no flash to the placeholder"
        );
        book.answered(D1, Some(png(3)), Some(new));
        assert_eq!(book.shown(D1, Some(new)), Some(new));
        let newer = [7; 16];
        book.asked(&[(D1, newer)], &[D1]);
        book.answered(D1, None, Some(newer));
        assert_eq!(book.shown(D1, Some(newer)), None, "a failed newer one");
        assert_eq!(book.shown(D1, None), None, "no register, no picture");
    }
}
