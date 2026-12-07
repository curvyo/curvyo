//! The one read of every object out of the document that a frame and the events between two
//! frames share, kept for as long as the document version is the one it was read at
//! (`specs/0044-editing-quick-wins/adrs.md`, decision 5) or a write the session knows touches
//! no node moved it on (a CNC page's Material or tool copies, `specs/0161-cnc-output` CN25).

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

use curvyo_document_core::{Document, DocumentVersion, NodeId, NodeRead, ObjectSnapshot};

use super::text_fonts::TextFonts;

/// One read of the document: every node with its effective flags
/// (`specs/0050-layers-and-objects-panel/adrs.md` decision 3) and the lists the session derives
/// from it once, so no consumer filters or walks on its own (decision 4).
#[derive(Debug)]
pub(super) struct DocumentRead {
    /// Every node, pre-order, back to front: what the Layers list shows.
    pub(super) nodes: Arc<[NodeRead]>,
    /// Every leaf in stacking order, hidden and locked ones included: what the tools act on.
    pub(super) leaves: Arc<[ObjectSnapshot]>,
    /// The effectively visible leaves, unfaded: what the eyedropper samples and Fit to content
    /// measures (criterion 19).
    pub(super) visible: Arc<[ObjectSnapshot]>,
    /// The effectively visible leaves with their effective opacity applied to each paint: what
    /// the canvas draws (criteria 24 and 27).
    pub(super) drawn: Arc<[ObjectSnapshot]>,
    /// The nodes, leaves and containers, that are effectively hidden or locked.
    pub(super) inert: Arc<HashSet<NodeId>>,
    /// The leaves drawn and picked as guides: their own flag, or a clone's root's
    /// (`specs/0046-document-shapes` criteria 5, 7 and 34).
    pub(super) guides: Arc<HashSet<NodeId>>,
    /// Every leaf with an index by id and the direct clones of each: what the panel of linked
    /// clones reads (`specs/0049-linked-clone` decision 3).
    pub(super) clones: Arc<curvyo_document_core::ObjectRead>,
    /// The clip groups, outermost first, each with its clip leaf as laid out and the leaves it
    /// clips (`specs/0067-clipping`, ADR 0109 §3).
    pub(super) clips: Arc<[ClipGroupRead]>,
}

/// One clip group of a [`DocumentRead`].
#[derive(Debug, Clone)]
pub(super) struct ClipGroupRead {
    /// The clip group.
    pub(super) group: NodeId,
    /// Its clip leaf, laid out (a text's glyphs attached); `None` when it is not a leaf of the read.
    pub(super) clip: Option<ObjectSnapshot>,
    /// The leaves it clips, every leaf below it but its own clip, in stacking order.
    pub(super) members: Vec<NodeId>,
}

/// The clip groups of `document` with their clips taken from `leaves`.
fn clip_groups_of(document: &Document, leaves: &[ObjectSnapshot]) -> Arc<[ClipGroupRead]> {
    let groups = document.clip_groups();
    if groups.is_empty() {
        return Arc::new([]);
    }
    let by_id: std::collections::HashMap<NodeId, &ObjectSnapshot> =
        leaves.iter().map(|leaf| (leaf.id(), leaf)).collect();
    groups
        .into_iter()
        .map(|(group, clip)| ClipGroupRead {
            group,
            clip: by_id.get(&clip).map(|leaf| (*leaf).clone()),
            members: document
                .leaves_of(group)
                .into_iter()
                .filter(|&leaf| leaf != clip)
                .collect(),
        })
        .collect()
}

impl DocumentRead {
    fn of(document: &Document, fonts: &TextFonts) -> Self {
        let mut nodes = document.read_nodes();
        let unsupported_texts = resolve_extended_text_carriers(&mut nodes);
        // Each text is laid out once per read: drawing, hit tests and bounds read the outline
        // (`specs/0074-text-objects`, ADR 0020 §2).
        for read in &mut nodes {
            match &mut read.kind {
                curvyo_document_core::NodeKind::Leaf(ObjectSnapshot::Text(text)) => {
                    text.outline = if unsupported_texts.contains(&text.id) {
                        None
                    } else {
                        fonts.lay_out(text).map(Arc::new)
                    };
                }
                // The texts a clone of a group or text draws are laid out under its matrix.
                curvyo_document_core::NodeKind::Leaf(ObjectSnapshot::Clone(clone)) => {
                    lay_out_picture(clone, fonts);
                }
                _ => {}
            }
        }
        let nodes: Arc<[NodeRead]> = nodes.into();
        let leaves: Arc<[ObjectSnapshot]> = nodes
            .iter()
            .filter_map(|read| read.object().cloned())
            .collect();
        let plain = nodes
            .iter()
            .all(|read| read.visible && read.opacity == curvyo_document_core::Opacity::OPAQUE);
        let (visible, drawn) = if plain {
            (Arc::clone(&leaves), Arc::clone(&leaves))
        } else {
            let visible: Arc<[ObjectSnapshot]> = nodes
                .iter()
                .filter(|read| read.visible)
                .filter_map(|read| read.object().cloned())
                .collect();
            (visible, curvyo_render_core::drawn_leaves(&nodes).into())
        };
        let inert: HashSet<NodeId> = nodes
            .iter()
            .filter(|read| !read.visible || read.locked)
            .map(|read| read.id)
            .collect();
        let guides: HashSet<NodeId> = nodes
            .iter()
            .filter(|read| read.guide && read.object().is_some())
            .map(|read| read.id)
            .collect();
        let clones = Arc::new(curvyo_document_core::ObjectRead::from_objects(Arc::clone(
            &leaves,
        )));
        let clips = clip_groups_of(document, &leaves);
        Self {
            clips,
            clones,
            nodes,
            leaves,
            visible,
            drawn,
            inert: Arc::new(inert),
            guides: Arc::new(guides),
        }
    }
}

/// Lays out every text leaf of `clone`'s picture that has no outline yet.
fn lay_out_picture(clone: &mut curvyo_document_core::CloneSnapshot, fonts: &TextFonts) {
    let Some(picture) = &clone.chain.picture else {
        return;
    };
    if !picture
        .iter()
        .any(|leaf| matches!(leaf, ObjectSnapshot::Text(text) if text.outline.is_none()))
    {
        return;
    }
    let laid: Arc<[ObjectSnapshot]> = picture
        .iter()
        .map(|leaf| match leaf {
            ObjectSnapshot::Text(text) if text.outline.is_none() => {
                let mut text = text.clone();
                text.outline = fonts.lay_out(&text).map(Arc::new);
                ObjectSnapshot::Text(text)
            }
            other => other.clone(),
        })
        .collect();
    clone.chain.picture = Some(laid);
}

/// Resolves historical text carriers from evaluated artwork before text layout.
fn resolve_extended_text_carriers(nodes: &mut [NodeRead]) -> HashSet<NodeId> {
    let mut unsupported = HashSet::new();
    let mut carriers = std::collections::HashMap::new();
    for node in nodes.iter() {
        if let Some(object) = node.object()
            && object
                .drawn_path()
                .is_some_and(|path| !path.curve_kind.is_bezier())
        {
            let curve = curvyo_ui_core::evaluate_object(object)
                .ok()
                .and_then(|evaluated| curvyo_document_core::carrier_curve(&evaluated, 0))
                .map(Arc::new);
            carriers.insert(node.id, curve);
        }
    }
    for node in nodes {
        if let curvyo_document_core::NodeKind::Leaf(ObjectSnapshot::Text(text)) = &mut node.kind
            && let Some(on_path) = &mut text.on_path
            && let Some(curve) = carriers.get(&on_path.carrier.node)
        {
            on_path.curve.clone_from(curve);
            if curve.is_none() {
                unsupported.insert(text.id);
            }
        }
    }
    unsupported
}

/// The cached read and whether a drag holds it.
#[derive(Debug, Default)]
struct Held {
    read: Option<((DocumentVersion, u64), Arc<DocumentRead>)>,
    /// A Select or Node-tool drag keeps its first read for its whole life, whatever the document
    /// does: it writes nothing until its release, so only a merge could change the document
    /// under it, and that is seen by the first read after the drag (`0031` criterion 17).
    pinned: bool,
}

/// The document read once per document version.
#[derive(Debug, Default)]
pub(super) struct ObjectCache {
    held: RefCell<Held>,
}

impl ObjectCache {
    /// The read of `document`. With `pin` (a drag is in flight) the read already held is
    /// returned unchanged, so a frame of a drag never reads the document; without it the read is
    /// returned only if the document is still at the version it was made at. Everything else
    /// (`New`, `Open`) builds a new `Session` and with it an empty cache.
    pub(super) fn read(
        &self,
        document: &Document,
        pin: bool,
        fonts: &TextFonts,
    ) -> Arc<DocumentRead> {
        let mut held = self.held.borrow_mut();
        if pin
            && held.pinned
            && let Some((_, read)) = &held.read
        {
            return Arc::clone(read);
        }
        held.pinned = pin;
        let version = (document.version(), fonts.generation());
        let read = match &held.read {
            Some((read_at, read)) if *read_at == version => Arc::clone(read),
            _ => {
                let read = Arc::new(DocumentRead::of(document, fonts));
                held.read = Some((version, Arc::clone(&read)));
                read
            }
        };
        // A kept read (`Self::keep_across`) must still be the document's: its nodes (layers,
        // groups, flags) as well as its leaves.
        #[cfg(test)]
        {
            let fresh = DocumentRead::of(document, fonts);
            assert_eq!(
                format!("{:?}", read.nodes),
                format!("{:?}", fresh.nodes),
                "the cached read's nodes differ from the document: a write did not change its version"
            );
            assert_eq!(
                format!("{:?}", read.leaves),
                format!("{:?}", fresh.leaves),
                "the cached read differs from the document: a write did not change its version"
            );
        }
        read
    }

    /// Keeps the read held at `before` for the document at `after`: the commits in between wrote
    /// only what no read holds, a manufacturing's process registers or operations or the root's
    /// edit marker (manufacturings are no nodes of the read, `group_tree::children_of`).
    pub(super) fn keep_across(&self, before: &DocumentVersion, after: DocumentVersion) {
        if let Some(((at, _), _)) = self.held.borrow_mut().read.as_mut()
            && at == before
        {
            *at = after;
        }
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{AnchorId, NewAnchor, Point};

    use super::*;

    fn add_path(document: &Document, n: u64) {
        let _ = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, n), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, n + 1), Point::new(10.0, 0.0)),
            ],
            false,
        );
    }

    #[test]
    fn a_second_read_at_the_same_version_is_the_same_allocation() {
        let document = Document::new(1);
        add_path(&document, 1);
        let cache = ObjectCache::default();
        let first = Arc::clone(&cache.read(&document, false, &TextFonts::default()).leaves);
        let second = Arc::clone(&cache.read(&document, false, &TextFonts::default()).leaves);
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(first.len(), 1);
    }

    #[test]
    fn a_commit_makes_the_next_read_fresh() {
        let document = Document::new(1);
        add_path(&document, 1);
        let cache = ObjectCache::default();
        let before = Arc::clone(&cache.read(&document, false, &TextFonts::default()).leaves);
        add_path(&document, 3);
        let after = Arc::clone(&cache.read(&document, false, &TextFonts::default()).leaves);
        assert!(!Arc::ptr_eq(&before, &after));
        assert_eq!((before.len(), after.len()), (1, 2));
    }

    /// The held read of a drag survives a commit and is dropped by the first read after it.
    #[test]
    fn a_pinned_read_survives_a_commit_until_the_drag_ends() {
        let document = Document::new(1);
        add_path(&document, 1);
        let cache = ObjectCache::default();
        let start = Arc::clone(&cache.read(&document, true, &TextFonts::default()).leaves);
        let during = Arc::clone(&cache.read(&document, true, &TextFonts::default()).leaves);
        assert!(Arc::ptr_eq(&start, &during));
        let ids = document.object_ids();
        let _ = document.translate_objects(&ids, curvyo_document_core::Vec2::new(5.0, 0.0));
        assert!(
            Arc::ptr_eq(
                &start,
                &cache.read(&document, true, &TextFonts::default()).leaves
            ),
            "a drag keeps its read"
        );
        let after = Arc::clone(&cache.read(&document, false, &TextFonts::default()).leaves);
        assert!(!Arc::ptr_eq(&start, &after));
        assert_ne!(
            &start[..],
            &after[..],
            "the read after the drag sees the move"
        );
    }

    /// A linked clone is in the read resolved, and follows its original on the next read.
    #[test]
    fn the_read_holds_clones_resolved() {
        let document = Document::new(1);
        add_path(&document, 1);
        let original = document.object_ids()[0];
        let clone = document.linked_clone(&[original], &[]).unwrap()[0];
        let cache = ObjectCache::default();
        let read = cache
            .read(&document, false, &TextFonts::default())
            .leaves
            .clone();
        assert!(
            matches!(&read[1], ObjectSnapshot::Clone(c) if c.id() == clone && c.chain.origin == original)
        );
        let _ = document.translate_objects(&[original], curvyo_document_core::Vec2::new(5.0, 0.0));
        let after = cache
            .read(&document, false, &TextFonts::default())
            .leaves
            .clone();
        let ObjectSnapshot::Clone(moved) = &after[1] else {
            panic!("a clone")
        };
        assert_eq!(moved.resolved.anchors[0].point, Point::new(5.0, 0.0));
    }

    /// A read kept across a write that changes a node but no leaf (an empty layer's name) is
    /// caught by the check of every read against a fresh one in tests: it compares the nodes.
    #[test]
    #[should_panic(expected = "the cached read's nodes differ")]
    fn a_read_kept_across_a_node_write_fails_the_check() {
        let document = Document::new(1);
        add_path(&document, 1);
        let layer = document.new_layer(None);
        let cache = ObjectCache::default();
        let _ = cache.read(&document, false, &TextFonts::default());
        let before = document.version();
        document.rename_node(layer, "Renamed").unwrap();
        cache.keep_across(&before, document.version());
        let _ = cache.read(&document, false, &TextFonts::default());
    }

    /// The read the session holds equals the read of a copy of its document that has never been
    /// read, so nothing it reuses across a commit is stale (`specs/0176-performance-interaction`
    /// criterion 6).
    #[track_caller]
    fn assert_fresh(session: &super::super::Session, after: &str) {
        let read = session.document_read();
        let copy = curvyo_document_core::unpack(
            77,
            &curvyo_document_core::pack(&session.document, "0.1.0").unwrap(),
        )
        .unwrap();
        let fresh = DocumentRead::of(&copy, &session.fonts);
        assert_eq!(
            format!("{:?}", read.nodes),
            format!("{:?}", fresh.nodes),
            "the nodes after {after}"
        );
        assert_eq!(
            format!(
                "{:?}",
                (&read.leaves, &read.visible, &read.drawn, &read.clips)
            ),
            format!(
                "{:?}",
                (&fresh.leaves, &fresh.visible, &fresh.drawn, &fresh.clips)
            ),
            "the leaves after {after}"
        );
        assert_eq!(
            (&read.inert, &read.guides),
            (&fresh.inert, &fresh.guides),
            "the flags after {after}"
        );
    }

    /// Group, Ungroup, a move, a text edit, Undo and Redo through the session's own commands,
    /// each followed by the read the next frame uses.
    #[test]
    fn the_read_after_each_commit_equals_a_fresh_read() {
        use super::super::keys::KeyInput;
        use super::super::text_tests::{type_text, with_text};
        let key = |session: &mut super::super::Session, key: &str, ctrl: bool, shift: bool| {
            let _ = session.key_down(KeyInput {
                key,
                shift,
                ctrl,
                ..KeyInput::default()
            });
        };
        let mut session = with_text("Label");
        session.set_tool(super::super::Tool::Select);
        for n in 0..4 {
            add_path(&session.document, 1000 + 10 * n);
        }
        assert_fresh(&session, "the drawing");
        key(&mut session, "a", true, false);
        key(&mut session, "g", true, false);
        assert_eq!(
            session
                .document
                .read_nodes()
                .iter()
                .filter(|n| n.is_container())
                .count(),
            1
        );
        assert_fresh(&session, "Group");
        key(&mut session, "ArrowRight", false, false);
        assert_fresh(&session, "a move");
        key(&mut session, "g", true, true);
        assert_fresh(&session, "Ungroup");
        session.escape();
        key(&mut session, "a", true, false);
        let text = session
            .objects()
            .iter()
            .find(|o| matches!(o, ObjectSnapshot::Text(_)))
            .map(ObjectSnapshot::id)
            .unwrap();
        session.selection.set(&[text]);
        key(&mut session, "Enter", false, false);
        assert!(session.text_editing());
        type_text(&mut session, "s");
        session.escape();
        assert!(
            session
                .objects()
                .iter()
                .any(|o| matches!(o, ObjectSnapshot::Text(t) if t.string == "Labels"))
        );
        assert_fresh(&session, "a text edit");
        let _ = session.set_text_size(12.0);
        assert_fresh(&session, "a text size");
        let _ = session.undo();
        assert_fresh(&session, "Undo");
        let _ = session.undo();
        assert_fresh(&session, "a second Undo");
        let _ = session.redo();
        assert_fresh(&session, "Redo");
    }

    #[test]
    fn a_session_can_move_to_another_thread() {
        fn assert_send<T: Send>() {}
        assert_send::<super::super::Session>();
    }
}

#[cfg(test)]
mod extended_text_tests {
    use super::*;
    use curvyo_document_core::{
        Affine, AnchorId, AnchorKind, CarrierRef, CurveKind, FontKind, FontRef, Length, NewAnchor,
        NodeKind, OnPathValues, Point, TextLayoutValues,
    };

    #[test]
    fn historical_text_uses_evaluated_carrier_and_refuses_unknown_curve() {
        let d = Document::new(200);
        let controls = [(0., 0.), (10., 0.), (10., 10.), (0., 10.)]
            .into_iter()
            .enumerate()
            .map(|(i, (x, y))| {
                let mut a = NewAnchor::corner(AnchorId::new(200, i as u64), Point::new(x, y));
                a.kind = AnchorKind::Symmetric;
                a
            })
            .collect::<Vec<_>>();
        let path = d.create_path(&controls, false);
        let font = FontRef {
            family: "Example".into(),
            style: "Regular".into(),
            face_hash: "c".repeat(64),
            face_index: 0,
            kind: FontKind::Outline,
        };
        let text = d
            .create_text(
                "Text",
                &font,
                Length::from_mm(10.),
                Affine::IDENTITY,
                &TextLayoutValues::DEFAULT,
            )
            .unwrap();
        d.put_text_on_path(
            text,
            CarrierRef {
                node: path,
                outline: 0,
            },
            &OnPathValues::at(Length::from_mm(0.)),
            false,
        )
        .unwrap();
        let mut nodes = d.read_nodes();
        for node in &mut nodes {
            if let NodeKind::Leaf(ObjectSnapshot::Path(p)) = &mut node.kind
                && p.id == path
            {
                p.curve_kind = CurveKind::BSpline;
            }
        }
        let object = nodes
            .iter()
            .find_map(|node| node.object().filter(|o| o.id() == path))
            .unwrap();
        let expected = curvyo_document_core::carrier_curve(
            &curvyo_ui_core::evaluate_object(object).unwrap(),
            0,
        )
        .unwrap();
        assert!(resolve_extended_text_carriers(&mut nodes).is_empty());
        let actual = nodes
            .iter()
            .find_map(|node| match &node.kind {
                NodeKind::Leaf(ObjectSnapshot::Text(t)) if t.id == text => {
                    t.on_path.as_ref()?.curve.as_deref()
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(actual, &expected);
        for node in &mut nodes {
            if let NodeKind::Leaf(ObjectSnapshot::Path(p)) = &mut node.kind
                && p.id == path
            {
                // A Spiro too far out to be drawn at any tolerance has no curve to carry the
                // text (since `specs/0115` a Spiro through one point is that point).
                p.curve_kind = CurveKind::Spiro;
                for (anchor, sign) in p.anchors.iter_mut().zip([1.0, -1.0].iter().cycle()) {
                    anchor.point = curvyo_document_core::Point::new(sign * 1e300, anchor.point.y);
                }
            }
        }
        assert!(resolve_extended_text_carriers(&mut nodes).contains(&text));
        let actual = nodes
            .iter()
            .find_map(|node| match &node.kind {
                NodeKind::Leaf(ObjectSnapshot::Text(t)) if t.id == text => t.on_path.as_ref(),
                _ => None,
            })
            .unwrap();
        assert!(actual.curve.is_none());
    }
}
