//! The acknowledgements a workspace link holds that are not in a file yet: per document that is
//! not open, the version the room acknowledged, and the sequences that keep the marker's cursor
//! back until the files say so (`specs/yccg-cloud/adrs.md` note 2026-12-17, decision 1; ADR
//! 0037 note 2026-12-17, second).

use std::collections::BTreeMap;

use curvyo_document_core::DocumentVersion;

/// One document's acknowledged version that its file may lack.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Mark {
    version: DocumentVersion,
    /// The lowest acknowledged sequence not yet written into the file; `None` once written.
    unwritten: Option<u64>,
    /// The version handed out for writing, until the write is reported.
    writing: Option<DocumentVersion>,
    /// The file lacked changes the mark covers: not handed out again until the file is written.
    waits_for_file: bool,
}

/// The stored marks of a workspace link.
#[derive(Debug, Clone, Default)]
pub(super) struct StoredMarks {
    marks: BTreeMap<[u8; 16], Mark>,
    /// Acknowledged sequences of the open document not yet in a saved file, each with the
    /// version it acknowledged.
    open: Vec<(u64, DocumentVersion)>,
    /// The sequences of `open` the last save packed: only those whose version the packed
    /// document held (c1 fix round 8, R1).
    open_packed: Vec<u64>,
}

impl StoredMarks {
    /// The room acknowledged `document` (not open) up to `version`; `seq` is the lowest
    /// sequence of that acknowledgement.
    pub(super) fn acknowledged(&mut self, document: [u8; 16], version: DocumentVersion, seq: u64) {
        let mark = self.marks.entry(document).or_insert_with(|| Mark {
            version: version.clone(),
            unwritten: None,
            writing: None,
            waits_for_file: false,
        });
        mark.version = version;
        mark.waits_for_file = false;
        mark.unwritten = Some(mark.unwritten.map_or(seq, |at| at.min(seq)));
    }

    /// The open document's file lacks the acknowledgement of `version` at `seq` until it is
    /// saved holding it.
    pub(super) fn open_acknowledged(&mut self, seq: u64, version: DocumentVersion) {
        self.open.push((seq, version));
    }

    /// A save packed the open document: the acknowledgements whose version it holds (`holds`)
    /// are released once it is written; one it lacks keeps the cursor (c1 fix round 8, R1).
    pub(super) fn open_packed(&mut self, holds: impl Fn(&DocumentVersion) -> bool) {
        self.open_packed = self
            .open
            .iter()
            .filter(|(_, version)| holds(version))
            .map(|(seq, _)| *seq)
            .collect();
    }

    /// The packed save is written.
    pub(super) fn open_saved(&mut self) {
        let packed = std::mem::take(&mut self.open_packed);
        self.open.retain(|(seq, _)| !packed.contains(seq));
    }

    /// The lowest acknowledged sequence of the open document not yet in a saved file.
    pub(super) fn open_lowest(&self) -> Option<u64> {
        self.open.iter().map(|(seq, _)| *seq).min()
    }

    /// The open document `document` is left at the acknowledged `version`: what its saved file
    /// may lack becomes its mark.
    pub(super) fn open_left(&mut self, document: [u8; 16], version: DocumentVersion) {
        self.open_packed.clear();
        if let Some(seq) = std::mem::take(&mut self.open)
            .into_iter()
            .map(|(seq, _)| seq)
            .min()
        {
            self.acknowledged(document, version, seq);
        }
    }

    /// `document` opens: its mark, if any, goes to the open document. The acknowledged version
    /// and the lowest sequence its file lacks (none when the file holds it).
    pub(super) fn opened(&mut self, document: [u8; 16]) -> Option<(DocumentVersion, Option<u64>)> {
        let mark = self.marks.remove(&document)?;
        if let Some(seq) = mark.unwritten {
            self.open.push((seq, mark.version.clone()));
        }
        Some((mark.version, mark.unwritten))
    }

    /// The acknowledged version of `document` its file may lack.
    pub(super) fn version(&self, document: [u8; 16]) -> Option<&DocumentVersion> {
        self.marks.get(&document).map(|mark| &mark.version)
    }

    /// The lowest acknowledged sequence the file of `document` lacks.
    pub(super) fn lowest_unwritten(&self, document: [u8; 16]) -> Option<u64> {
        self.marks.get(&document).and_then(|mark| mark.unwritten)
    }

    /// The documents whose file lacks its mark.
    pub(super) fn unwritten(&self) -> Vec<[u8; 16]> {
        self.marks
            .iter()
            .filter(|(_, mark)| mark.unwritten.is_some() && !mark.waits_for_file)
            .map(|(document, _)| *document)
            .collect()
    }

    /// The acknowledged version of `document` to write into its file, remembered as being
    /// written.
    pub(super) fn hand_out(&mut self, document: [u8; 16]) -> Option<DocumentVersion> {
        let mark = self.marks.get_mut(&document)?;
        mark.writing = Some(mark.version.clone());
        Some(mark.version.clone())
    }

    /// The file of `document` cannot hold the mark handed out yet: it stays unwritten, and is
    /// handed out again once the file was written ([`StoredMarks::file_written`]).
    pub(super) fn not_written(&mut self, document: [u8; 16]) {
        if let Some(mark) = self.marks.get_mut(&document) {
            mark.writing = None;
            mark.waits_for_file = true;
        }
    }

    /// The writer wrote `document`'s file: a mark that waited for it is tried again.
    pub(super) fn file_written(&mut self, document: [u8; 16]) {
        if let Some(mark) = self.marks.get_mut(&document) {
            mark.waits_for_file = false;
        }
    }

    /// The file of `document` holds the mark handed out; a newer acknowledgement meanwhile keeps
    /// it waiting.
    pub(super) fn written(&mut self, document: [u8; 16]) {
        if let Some(mark) = self.marks.get_mut(&document)
            && mark.writing.take().as_ref() == Some(&mark.version)
        {
            mark.unwritten = None;
        }
    }

    /// The lowest acknowledged sequence some file lacks: the marker's cursor stays below it.
    pub(super) fn hold(&self) -> Option<u64> {
        self.marks
            .values()
            .filter_map(|mark| mark.unwritten)
            .chain(self.open.iter().map(|(seq, _)| *seq))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_holds_the_cursor_until_written_and_a_newer_one_waits() {
        let mut marks = StoredMarks::default();
        let v = DocumentVersion::never();
        marks.acknowledged([1; 16], v.clone(), 7);
        marks.acknowledged([1; 16], v.clone(), 9);
        assert_eq!(marks.hold(), Some(7));
        assert_eq!(marks.unwritten(), vec![[1; 16]]);
        assert_eq!(marks.hand_out([1; 16]), Some(v.clone()));
        marks.written([1; 16]);
        assert_eq!(marks.hold(), None);
        assert_eq!(marks.unwritten(), Vec::<[u8; 16]>::new());
        marks.open_acknowledged(11, v.clone());
        marks.open_packed(|_| true);
        marks.open_acknowledged(12, v.clone());
        marks.open_saved();
        assert_eq!(marks.hold(), Some(12), "acknowledged after the pack");
        marks.open_left([2; 16], v);
        assert_eq!(marks.unwritten(), vec![[2; 16]]);
        assert!(marks.opened([2; 16]).is_some());
        assert_eq!(marks.hold(), Some(12));
    }

    /// c1 fix round 6, N22: a mark its file cannot hold yet keeps the cursor and is not handed out
    /// again until the writer wrote that file.
    #[test]
    fn a_mark_the_file_lacks_waits_for_the_next_write_of_the_file() {
        let mut marks = StoredMarks::default();
        marks.acknowledged([3; 16], DocumentVersion::never(), 5);
        assert!(marks.hand_out([3; 16]).is_some());
        marks.not_written([3; 16]);
        marks.written([3; 16]);
        assert_eq!(marks.hold(), Some(5), "the cursor stays before it");
        assert!(marks.unwritten().is_empty(), "not read again every tick");
        marks.file_written([3; 16]);
        assert_eq!(marks.unwritten(), vec![[3; 16]]);
    }

    /// c1 fix round 8, R1: a save of the open document releases only the acknowledgements whose
    /// version it held; one it lacks keeps the cursor through any number of saves.
    #[test]
    fn a_save_releases_only_what_the_packed_document_held() {
        let mut marks = StoredMarks::default();
        let held = DocumentVersion::never();
        marks.acknowledged([4; 16], held.clone(), 39);
        assert_eq!(marks.opened([4; 16]), Some((held.clone(), Some(39))));
        marks.open_acknowledged(41, held);
        marks.open_packed(|_| false);
        marks.open_saved();
        assert_eq!(marks.hold(), Some(39), "the packed document lacked both");
        marks.open_packed(|_| true);
        marks.open_saved();
        assert_eq!(marks.hold(), None);
    }
}
