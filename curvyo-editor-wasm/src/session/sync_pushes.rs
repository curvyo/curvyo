//! The pushes of a sync link waiting for the room's answer, by document: an acknowledged run
//! advances a document's acknowledged version only in push order (`specs/yccg-cloud/adrs.md`
//! note 2026-12-17 "c1: stored means acknowledged", decision 1).

use std::collections::{BTreeMap, BTreeSet};

use curvyo_document_core::{AssetHash, DocumentVersion};

/// The document a plain share's pushes belong to (a link without a workspace).
pub(super) const PLAIN: [u8; 16] = [0; 16];

/// One push in flight.
#[derive(Debug, Clone)]
struct Pushed {
    document: [u8; 16],
    /// The version an update brings the room to; `None` for a picture.
    version: Option<DocumentVersion>,
    /// The picture a push carries.
    asset: Option<AssetHash>,
    /// The room sequence of its `Ack`, once acknowledged.
    acked: Option<u64>,
}

/// What an acknowledged run of one document's pushes gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Advance {
    pub(super) document: [u8; 16],
    /// The newest version of the run; `None` when it held pictures only.
    pub(super) version: Option<DocumentVersion>,
    /// The pictures of the run, now in the room.
    pub(super) assets: Vec<AssetHash>,
    /// The lowest room sequence of the run's acknowledgements.
    pub(super) first_seq: u64,
}

/// The pushes waiting for an answer, by client id.
#[derive(Debug, Clone, Default)]
pub(super) struct Pushes(BTreeMap<u64, Pushed>);

impl Pushes {
    /// An update of `document` bringing the room to `version`.
    pub(super) fn update(&mut self, client_id: u64, document: [u8; 16], version: DocumentVersion) {
        self.0.insert(
            client_id,
            Pushed {
                document,
                version: Some(version),
                asset: None,
                acked: None,
            },
        );
    }

    /// A picture of `document`.
    pub(super) fn asset(&mut self, client_id: u64, document: [u8; 16], hash: AssetHash) {
        self.0.insert(
            client_id,
            Pushed {
                document,
                version: None,
                asset: Some(hash),
                acked: None,
            },
        );
    }

    /// Whether `client_id` is a push of a document.
    pub(super) fn contains(&self, client_id: u64) -> bool {
        self.0.contains_key(&client_id)
    }

    /// The room acknowledged `client_id` at `seq`: the leading acknowledged pushes of its
    /// document leave, and what they give is returned; `None` while an older push of the
    /// document has no acknowledgement (refused or unanswered).
    pub(super) fn acked(&mut self, client_id: u64, seq: u64) -> Option<Advance> {
        let pushed = self.0.get_mut(&client_id)?;
        pushed.acked = Some(seq);
        let document = pushed.document;
        let run: Vec<u64> = self
            .0
            .iter()
            .filter(|(_, p)| p.document == document)
            .take_while(|(_, p)| p.acked.is_some())
            .map(|(id, _)| *id)
            .collect();
        let mut advance = Advance {
            document,
            version: None,
            assets: Vec::new(),
            first_seq: u64::MAX,
        };
        for id in run {
            let Some(p) = self.0.remove(&id) else {
                continue;
            };
            advance.first_seq = advance.first_seq.min(p.acked.unwrap_or(u64::MAX));
            if let Some(version) = p.version {
                advance.version = Some(version);
            }
            advance.assets.extend(p.asset);
        }
        (advance.first_seq != u64::MAX).then_some(advance)
    }

    /// The documents with a push waiting.
    pub(super) fn documents(&self) -> BTreeSet<[u8; 16]> {
        self.0.values().map(|p| p.document).collect()
    }

    /// The newest version of `document` in flight.
    pub(super) fn newest(&self, document: [u8; 16]) -> Option<&DocumentVersion> {
        self.0
            .values()
            .rev()
            .filter(|p| p.document == document)
            .find_map(|p| p.version.as_ref())
    }

    /// The pictures of `document` in flight.
    pub(super) fn assets(&self, document: [u8; 16]) -> BTreeSet<AssetHash> {
        self.0
            .values()
            .filter(|p| p.document == document)
            .filter_map(|p| p.asset.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Document, Length, Point, RectBounds};

    use super::*;

    fn versions(n: usize) -> Vec<DocumentVersion> {
        let document = Document::new(5);
        (0..n)
            .map(|i| {
                let _ = document.create_rect(RectBounds {
                    origin: Point::new(f64::from(u32::try_from(i).unwrap()) * 6.0, 0.0),
                    width: Length::from_mm(5.0),
                    height: Length::from_mm(5.0),
                });
                document.version()
            })
            .collect()
    }

    /// Decision 1: a later `Ack` behind a refused push advances nothing past the refused one.
    #[test]
    fn acks_out_of_order_advance_only_the_leading_run() {
        let v = versions(3);
        let mut pushes = Pushes::default();
        pushes.update(4, [1; 16], v[0].clone());
        pushes.update(5, [1; 16], v[1].clone());
        pushes.update(6, [1; 16], v[2].clone());
        pushes.update(7, [2; 16], v[0].clone());
        let first = pushes.acked(4, 40).unwrap();
        assert_eq!(first.version, Some(v[0].clone()));
        // Push 5 is refused (`Nack{full}`): it stays unanswered; 6 is acknowledged.
        assert_eq!(pushes.acked(6, 41), None, "nothing past 4");
        assert_eq!(pushes.newest([1; 16]), Some(&v[2]));
        let rest = pushes.acked(5, 42).unwrap();
        assert_eq!(rest.version, Some(v[2].clone()));
        assert_eq!(rest.first_seq, 41);
        assert_eq!(pushes.documents(), BTreeSet::from([[2; 16]]));
    }

    #[test]
    fn a_run_of_pictures_gives_their_hashes_and_no_version() {
        let mut pushes = Pushes::default();
        let hash = AssetHash::of(b"picture");
        pushes.asset(1, [1; 16], hash.clone());
        assert_eq!(pushes.assets([1; 16]), BTreeSet::from([hash.clone()]));
        let advance = pushes.acked(1, 9).unwrap();
        assert_eq!((advance.version, advance.assets), (None, vec![hash]));
        assert_eq!(pushes.documents(), BTreeSet::new());
    }
}
