//! The rows of the Layers list: the node read flattened depth first, front-most at the top, with
//! collapsed containers hiding their descendants, and the window of rows the page draws
//! (`specs/0050-layers-and-objects-panel` criteria 5 to 9, 12, 22 and 48 to 52, `adrs.md`
//! decision 7).
//!
//! The flattening is O(n) and is made once per document read, collapse change and selection; a
//! window is a slice of it.

use std::collections::HashSet;

use curvyo_document_core::{NodeId, NodeKind, NodeRead, ObjectSnapshot, Opacity, Shape};

/// What a row stands for, as its glyph and default name say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// A parametric sketch.
    Sketch,
    /// A layer.
    Layer,
    /// A group.
    Group,
    /// A path.
    Path,
    /// A compound path.
    CompoundPath,
    /// An object a generator made (`specs/0141-parametric-generators`); the row's `generator`
    /// names which.
    Generated,
    /// A rectangle.
    Rectangle,
    /// An ellipse.
    Ellipse,
    /// A polygon.
    Polygon,
    /// A star.
    Star,
    /// A linked clone (`specs/0049-linked-clone`).
    Clone,
    /// A text object (`specs/0074-text-objects`).
    Text,
    /// An image object (`specs/0058-bitmap-import`).
    Image,
    /// A dimension object (`specs/0070-measure-and-dimension`).
    Dimension,
    /// A registration mark (`specs/0121-print-and-cut`).
    RegistrationMark,
    /// A marks object: a group of registration marks (`specs/0121` UX notes §3.2).
    RegistrationMarks,
    /// A clip group (`specs/0067-clipping` criterion 12).
    ClipGroup,
    /// The laser page a laser page's tree is rooted at (`specs/0106` criterion 17).
    PageRoot,
    /// A placed page on a laser page (`specs/0106` criterion 18).
    PlacedPage,
    /// The Fixtures row of a laser page's tree (`specs/0106` criterion 17).
    Fixtures,
    /// A fixture under the Fixtures row (`specs/0102` criterion 12).
    Fixture,
    /// A muted line in a laser page's tree: "Empty", "Nothing on this page yet." (`specs/0106`
    /// UX notes §5); not focusable, no node.
    Note,
}

impl RowKind {
    fn of(kind: &NodeKind) -> Self {
        match kind {
            NodeKind::Leaf(ObjectSnapshot::Sketch(_)) => Self::Sketch,
            NodeKind::Layer => Self::Layer,
            NodeKind::Group => Self::Group,
            NodeKind::Leaf(ObjectSnapshot::Path(path)) if path.is_compound() => Self::CompoundPath,
            NodeKind::Leaf(ObjectSnapshot::Path(_)) => Self::Path,
            NodeKind::Leaf(ObjectSnapshot::Clone(_)) => Self::Clone,
            NodeKind::Leaf(ObjectSnapshot::Text(_)) => Self::Text,
            NodeKind::Leaf(ObjectSnapshot::Image(_)) => Self::Image,
            NodeKind::Leaf(ObjectSnapshot::Dimension(_)) => Self::Dimension,
            NodeKind::Leaf(ObjectSnapshot::RegistrationMark(_)) => Self::RegistrationMark,
            NodeKind::Leaf(ObjectSnapshot::Primitive(primitive)) => match primitive.shape {
                Shape::Rect { .. } => Self::Rectangle,
                Shape::Ellipse { .. } => Self::Ellipse,
                Shape::Polygon { .. } => Self::Polygon,
                Shape::Star { .. } => Self::Star,
            },
        }
    }

    /// The word of the kind: "Rectangle", "Compound path", "Layer".
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Sketch => "Sketch",
            Self::Layer => "Layer",
            Self::Group => "Group",
            Self::Path => "Path",
            Self::CompoundPath => "Compound path",
            Self::Generated => "Generated object",
            Self::Rectangle => "Rectangle",
            Self::Ellipse => "Ellipse",
            Self::Polygon => "Polygon",
            Self::Star => "Star",
            Self::Clone => "Clone",
            Self::Text => "Text",
            Self::Image => "Image",
            Self::Dimension => "Dimension",
            Self::RegistrationMark => "Registration mark",
            Self::RegistrationMarks => "Registration marks",
            Self::ClipGroup => "Clip group",
            Self::PageRoot => "Page",
            Self::PlacedPage => "Placed page",
            Self::Fixtures => "Fixtures",
            Self::Fixture => "Fixture",
            Self::Note => "Note",
        }
    }

    /// The code the host keys its glyph on: `"layer"`, `"compound-path"` and so on.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Sketch => "sketch",
            Self::Layer => "layer",
            Self::Group => "group",
            Self::Path => "path",
            Self::CompoundPath => "compound-path",
            Self::Generated => "generated",
            Self::Rectangle => "rectangle",
            Self::Ellipse => "ellipse",
            Self::Polygon => "polygon",
            Self::Star => "star",
            Self::Clone => "clone",
            Self::Text => "text",
            Self::Image => "image",
            Self::Dimension => "dimension",
            Self::RegistrationMark => "registration-mark",
            Self::RegistrationMarks => "registration-marks",
            Self::ClipGroup => "clip-group",
            Self::PageRoot => "page-root",
            Self::PlacedPage => "placed-page",
            Self::Fixtures => "fixtures",
            Self::Fixture => "fixture",
            Self::Note => "note",
        }
    }
}

/// The ancestor that hides or locks a row, by its kind and name ("layer Cut").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cause {
    /// The ancestor.
    pub id: NodeId,
    /// "layer" or "group".
    pub kind: &'static str,
    /// Its name as the list shows it.
    pub name: String,
}

/// A node's visible and locked flags, its own or the effective ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flags {
    /// Shown.
    pub visible: bool,
    /// Locked.
    pub locked: bool,
}

/// What a container row adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Container {
    /// How many children it has.
    pub children: usize,
    /// Whether it shows its children.
    pub expanded: bool,
    /// Collapsed, with a selected descendant (criterion 8).
    pub contains_selection: bool,
}

/// The one mark a row can carry: selected (an object or group of the canvas selection,
/// criterion 12), the active layer (criterion 35) or the entered group (`0023`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowMark {
    /// None of them.
    None,
    /// A selected object of the canvas.
    Selected,
    /// The active layer, while no group is entered.
    ActiveLayer,
    /// The entered group.
    Entered,
}

/// One row of the Layers list.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // independent facts of one row
pub struct LayerRow {
    /// The node.
    pub id: NodeId,
    /// The node that holds it; `None` at the top level.
    pub parent: Option<NodeId>,
    /// 0 at the top level (`aria-level` is one more).
    pub depth: usize,
    /// What it is.
    pub kind: RowKind,
    /// The name the row shows: its own, or `"<Kind> <id>"` (criterion 7).
    pub name: String,
    /// Whether the name is the node's own.
    pub named: bool,
    /// The text the row shows: the name, except for a dimension without a name of its own, whose
    /// Ruler glyph names the kind: "⌀ 26.458 mm", "90° · not linked" (`0070` UI review item 1).
    pub text: String,
    /// The node's own flags.
    pub own: Flags,
    /// The flags through its ancestors.
    pub effective: Flags,
    /// The nearest ancestor that hides it.
    pub hidden_by: Option<Cause>,
    /// The nearest ancestor that locks it.
    pub locked_by: Option<Cause>,
    /// The node's own opacity.
    pub opacity: Opacity,
    /// `Some` for a layer or a group.
    pub container: Option<Container>,
    /// Selected, active layer or entered group.
    pub mark: RowMark,
    /// Its place among its siblings, front-most first, from 1 (`aria-posinset`).
    pub position: usize,
    /// How many siblings it has, itself included (`aria-setsize`).
    pub siblings: usize,
    /// For a linked clone, the muted second line of its tooltip: "Linked clone", or from depth 2
    /// "Linked clone, chain of 3. Root: Path 3f9a1c" (`0049` UX notes "The Layers list"); for a
    /// text on path "On path: Circle 3f9a1c" or "On a deleted path" (`0080` criteria 25, 33);
    /// empty for every other row.
    pub chain_line: String,
    /// For a linked clone with overrides, the next muted line: "Own placement, own style", only
    /// the parts that apply (`specs/0057-clone-overrides` criterion 28); empty otherwise.
    pub overrides_line: String,
    /// The placed page a row inside an expanded placed page is shown through, so one source
    /// placed twice has distinct rows (`specs/0106` criterion 18); `None` elsewhere.
    pub via: Option<NodeId>,
    /// A row inside a placed page: live and read-only (no eye, lock, drag or rename).
    pub read_only: bool,
    /// A row of a laser page's own tree (`specs/0106` criteria 17 to 19): named as there.
    pub page_tree: bool,
    /// The clip of the clip group that holds it (`specs/0067-clipping` criterion 12): the clip
    /// glyph, and "Clip" as its tooltip's muted line.
    pub clip: bool,
    /// For a generated object, the label of its generator ("Gear"): the row's name and glyph.
    pub generator: Option<String>,
    /// A fixture row's kind word and Active state (`specs/0102` criterion 12); `None` elsewhere.
    pub fixture: Option<FixtureLine>,
}

/// A fixture row's kind word and whether it lies on the bed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixtureLine {
    /// "Grid", "Holder", "Clamp", "Stop" or "Unknown fixture".
    pub word: &'static str,
    /// The Active check box: on the bed.
    pub active: bool,
    /// Whether its set is on this page (`specs/0113` criterion 2): muted and not pressed when not.
    pub on_page: bool,
}

impl LayerRow {
    /// Whether it is a container that shows its children.
    #[must_use]
    pub fn expanded(&self) -> bool {
        self.container.is_some_and(|container| container.expanded)
    }

    /// Whether it is the row of its node itself: not shown through a placed page, not the root or
    /// Fixtures row of a laser page's tree.
    #[must_use]
    pub fn is_own(&self) -> bool {
        self.via.is_none()
            && !matches!(
                self.kind,
                RowKind::PageRoot | RowKind::Fixtures | RowKind::Fixture | RowKind::Note
            )
    }

    /// The opacity readout ("60%"), shown only when it is not 100 % (criterion 6).
    #[must_use]
    pub fn opacity_readout(&self) -> Option<String> {
        let percent = percent(self.opacity);
        (percent < 100).then(|| format!("{percent}%"))
    }
}

/// `opacity` as a whole percentage.
#[must_use]
pub fn percent(opacity: Opacity) -> u8 {
    // invariant: an opacity lies in 0..=1, so the rounded percentage fits a u8.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let value = (opacity.get() * 100.0).round() as u8;
    value
}

/// Which containers are expanded. View state: not saved, no step, dropped by New and Open
/// (criterion 8). Layers start expanded and groups collapsed; the set holds the nodes whose
/// state differs from that default.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expansion {
    flipped: HashSet<NodeId>,
}

impl Expansion {
    /// Whether the container `id` of kind `kind` shows its children.
    #[must_use]
    pub fn is_expanded(&self, id: NodeId, kind: RowKind) -> bool {
        (kind == RowKind::Layer) != self.flipped.contains(&id)
    }

    /// Sets whether the container `id` of kind `kind` shows its children; returns whether that
    /// changed anything.
    pub fn set(&mut self, id: NodeId, kind: RowKind, expanded: bool) -> bool {
        if self.is_expanded(id, kind) == expanded {
            return false;
        }
        if !self.flipped.remove(&id) {
            self.flipped.insert(id);
        }
        true
    }
}

/// The facts of the session the rows show besides the document.
#[derive(Debug, Clone, Copy)]
pub struct RowFacts<'a> {
    /// The selected objects of the context: leaves and groups.
    pub selected: &'a HashSet<NodeId>,
    /// The active layer.
    pub active_layer: Option<NodeId>,
    /// The entered group.
    pub entered: Option<NodeId>,
}

/// The mark of the row of `id`: entered beats selected beats active layer.
fn row_mark(facts: RowFacts<'_>, id: NodeId, kind: RowKind) -> RowMark {
    if facts.entered == Some(id) {
        RowMark::Entered
    } else if facts.selected.contains(&id) {
        RowMark::Selected
    } else if kind == RowKind::Layer && facts.entered.is_none() && facts.active_layer == Some(id) {
        RowMark::ActiveLayer
    } else {
        RowMark::None
    }
}

/// The name each node of `document` shows in the Layers list, by id: its own, or
/// `<Kind> <six-character id>` (the Library's preview announces picks by it, `specs/0137` UX
/// notes 6.4).
#[must_use]
pub fn shown_names(
    document: &curvyo_document_core::Document,
) -> std::collections::HashMap<NodeId, String> {
    document
        .read_nodes()
        .iter()
        .map(|read| (read.id, shown_name(read, RowKind::of(&read.kind)).0))
        .collect()
}

/// The name a node shows: its own, or "<Kind> <six-character id>" (criterion 7).
fn shown_name(read: &NodeRead, kind: RowKind) -> (String, bool) {
    match &read.registers.name {
        Some(name) => (name.clone(), true),
        // A text without a name of its own shows its first 24 characters
        // (`specs/0074-text-objects` criterion 27).
        None => match &read.kind {
            curvyo_document_core::NodeKind::Leaf(ObjectSnapshot::Text(text)) => {
                (text.default_name(), false)
            }
            // "Mark 3": a mark shows its number (`specs/0121` UX notes §3.2).
            curvyo_document_core::NodeKind::Leaf(ObjectSnapshot::RegistrationMark(mark)) => {
                (format!("Mark {}", mark.number), false)
            }
            // "Dimension 12.5 mm", "not linked" appended (`0070` criterion 17); in millimetres
            // (Proposal: the row has no display unit at hand).
            curvyo_document_core::NodeKind::Leaf(ObjectSnapshot::Dimension(dimension)) => (
                dimension_row_name(dimension, curvyo_document_core::DisplayUnit::Mm),
                false,
            ),
            _ => (format!("{} {}", kind.word(), read.id.short_id()), false),
        },
    }
}

/// The default name of a dimension's row and of its announcement.
#[must_use]
pub fn dimension_row_name(
    dimension: &curvyo_document_core::DimensionSnapshot,
    unit: curvyo_document_core::DisplayUnit,
) -> String {
    format!(
        "Dimension {}{}",
        dimension_value_text(dimension, unit),
        if dimension.linked { "" } else { " not linked" }
    )
}

/// The text the row of a dimension without a name of its own shows: its value, "· not linked"
/// appended when unlinked.
fn dimension_row_text(
    dimension: &curvyo_document_core::DimensionSnapshot,
    unit: curvyo_document_core::DisplayUnit,
) -> String {
    format!(
        "{}{}",
        dimension_value_text(dimension, unit),
        if dimension.linked {
            ""
        } else {
            " · not linked"
        }
    )
}

/// A dimension's value as its text shows it: "⌀ 26.458 mm".
fn dimension_value_text(
    dimension: &curvyo_document_core::DimensionSnapshot,
    unit: curvyo_document_core::DisplayUnit,
) -> String {
    crate::dimension_text(
        dimension.kind,
        dimension.shown.value,
        unit,
        crate::VECTOR_DECIMALS,
    )
}

/// "Clone of " and the name of the clone's direct original: its own name, or for a clone without
/// one "Clone of " again, at most eight times.
fn clone_row_name(
    nodes: &[NodeRead],
    index: &std::collections::HashMap<NodeId, usize>,
    names: &[(String, bool)],
    at: usize,
) -> String {
    let mut prefix = String::new();
    let mut current = at;
    for _ in 0..curvyo_document_core::MAX_CLONE_DEPTH {
        let NodeKind::Leaf(ObjectSnapshot::Clone(clone)) = &nodes[current].kind else {
            break;
        };
        prefix.push_str("Clone of ");
        match index.get(&clone.chain.origin) {
            Some(&origin) if names[origin].1 => return format!("{prefix}{}", names[origin].0),
            Some(&origin) => current = origin,
            None => return format!("{prefix}Object {}", clone.chain.origin.short_id()),
        }
    }
    format!("{prefix}{}", names[current].0)
}

/// The row kind of every node: a group of registration marks is a marks object and a clip group
/// a clip group (`specs/0067-clipping` criterion 12), each with its own glyph.
fn row_kinds(nodes: &[NodeRead], index: &std::collections::HashMap<NodeId, usize>) -> Vec<RowKind> {
    let mut kinds: Vec<RowKind> = nodes.iter().map(|read| RowKind::of(&read.kind)).collect();
    for (at, read) in nodes.iter().enumerate() {
        if let Some(&parent) = read.parent.and_then(|p| index.get(&p))
            && kinds[parent] == RowKind::Group
            && kinds[at] == RowKind::RegistrationMark
        {
            kinds[parent] = RowKind::RegistrationMarks;
        }
    }
    for (at, read) in nodes.iter().enumerate() {
        if read.clip.is_some() {
            kinds[at] = RowKind::ClipGroup;
        }
    }
    kinds
}

/// The node read as a tree, made once per build: the children of each node, the top level, and
/// what each node shows.
struct Tree<'a> {
    nodes: &'a [NodeRead],
    index: std::collections::HashMap<NodeId, usize>,
    children: Vec<Vec<usize>>,
    top: Vec<usize>,
    /// A container holds a selected node somewhere below it.
    below_selected: Vec<bool>,
    kinds: Vec<RowKind>,
    names: Vec<(String, bool)>,
}

impl<'a> Tree<'a> {
    fn of(nodes: &'a [NodeRead], selected: &HashSet<NodeId>) -> Self {
        let index: std::collections::HashMap<NodeId, usize> = nodes
            .iter()
            .enumerate()
            .map(|(at, read)| (read.id, at))
            .collect();
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        let mut top: Vec<usize> = Vec::new();
        for (at, read) in nodes.iter().enumerate() {
            match read.parent.and_then(|parent| index.get(&parent)) {
                Some(&parent) => children[parent].push(at),
                None => top.push(at),
            }
        }
        let mut below_selected = vec![false; nodes.len()];
        for at in (0..nodes.len()).rev() {
            let here = below_selected[at] || selected.contains(&nodes[at].id);
            if here && let Some(&parent) = nodes[at].parent.and_then(|p| index.get(&p)) {
                below_selected[parent] = true;
            }
        }
        let kinds = row_kinds(nodes, &index);
        let mut names: Vec<(String, bool)> = nodes
            .iter()
            .zip(&kinds)
            .map(|(read, &kind)| shown_name(read, kind))
            .collect();
        // A clone without a name of its own is "Clone of <its direct original's name>"
        // (`0050` criterion 7, `0049` UX notes "The Layers list").
        for at in 0..nodes.len() {
            if !names[at].1
                && let NodeKind::Leaf(ObjectSnapshot::Clone(_)) = &nodes[at].kind
            {
                names[at].0 = clone_row_name(nodes, &index, &names, at);
            }
        }
        Self {
            nodes,
            index,
            children,
            top,
            below_selected,
            kinds,
            names,
        }
    }

    /// The opacity a row reads: its own, or for a linked clone its style source's (itself with
    /// own style, else the nearest own-style clone on its chain, else the root; `0050` criterion
    /// 28, `0057` criterion 16).
    fn shown_opacity(&self, at: usize) -> Opacity {
        match &self.nodes[at].kind {
            NodeKind::Leaf(ObjectSnapshot::Clone(clone)) => self
                .index
                .get(&clone.chain.style_source)
                .map_or(self.nodes[at].registers.opacity, |&root| {
                    self.nodes[root].registers.opacity
                }),
            _ => self.nodes[at].registers.opacity,
        }
    }

    /// The chain line of a clone row's tooltip, empty for other rows.
    fn chain_line(&self, at: usize) -> String {
        // A text on path names its carrier (`specs/0080-text-on-path` criteria 25, 33).
        if let NodeKind::Leaf(ObjectSnapshot::Text(text)) = &self.nodes[at].kind
            && let Some(on_path) = &text.on_path
            && on_path.curve.is_some()
        {
            if on_path.kept {
                return "On a deleted path".to_owned();
            }
            let carrier = self.index.get(&on_path.carrier.node).map_or_else(
                || format!("Object {}", on_path.carrier.node.short_id()),
                |&carrier| self.names[carrier].0.clone(),
            );
            return format!("On path: {carrier}");
        }
        let NodeKind::Leaf(ObjectSnapshot::Clone(clone)) = &self.nodes[at].kind else {
            return String::new();
        };
        if clone.chain.depth < 2 {
            return "Linked clone".to_owned();
        }
        let root = self.index.get(&clone.chain.root).map_or_else(
            || format!("Object {}", clone.chain.root.short_id()),
            |&root| self.names[root].0.clone(),
        );
        format!("Linked clone, chain of {}. Root: {root}", clone.chain.depth)
    }

    /// The ancestor `id` as a cause of an inherited state.
    fn cause(&self, id: Option<NodeId>) -> Option<Cause> {
        id.and_then(|id| self.index.get(&id)).map(|&at| Cause {
            id: self.nodes[at].id,
            kind: if self.kinds[at] == RowKind::Layer {
                "layer"
            } else {
                "group"
            },
            name: self.names[at].0.clone(),
        })
    }

    /// The muted tooltip line of a clip row (UX notes 2.7 and 3.4, P18), `None` when the node at
    /// `at` is not the clip of its group.
    fn clip_line(&self, at: usize) -> Option<&'static str> {
        let read = &self.nodes[at];
        let is_clip = read
            .parent
            .and_then(|parent| self.index.get(&parent))
            .is_some_and(|&parent| self.nodes[parent].clip == Some(read.id));
        is_clip.then_some(
            if matches!(read.kind, NodeKind::Leaf(ObjectSnapshot::Text(_))) {
                "Clip · text. Object to path to edit its nodes."
            } else {
                "Clip"
            },
        )
    }

    /// The text a row shows: its name, or a dimension's measured text when it has none.
    fn row_text(&self, at: usize) -> String {
        match &self.nodes[at].kind {
            NodeKind::Leaf(ObjectSnapshot::Dimension(dimension)) if !self.names[at].1 => {
                dimension_row_text(dimension, curvyo_document_core::DisplayUnit::Mm)
            }
            _ => self.names[at].0.clone(),
        }
    }

    /// The row of the node at `at`, `position` of `siblings` among its siblings.
    fn row(
        &self,
        at: usize,
        position: usize,
        siblings: usize,
        expansion: &Expansion,
        facts: RowFacts<'_>,
    ) -> LayerRow {
        let read = &self.nodes[at];
        let kind = self.kinds[at];
        let expanded = read.is_container() && expansion.is_expanded(read.id, kind);
        let container = read.is_container().then_some(Container {
            children: self.children[at].len(),
            expanded,
            contains_selection: !expanded && self.below_selected[at],
        });
        let clip_line = self.clip_line(at);
        LayerRow {
            id: read.id,
            parent: read.parent,
            depth: read.depth,
            kind,
            name: self.names[at].0.clone(),
            named: self.names[at].1,
            text: self.row_text(at),
            own: Flags {
                visible: read.registers.visible,
                locked: read.registers.locked,
            },
            effective: Flags {
                visible: read.visible,
                locked: read.locked,
            },
            hidden_by: self.cause(read.hidden_by),
            locked_by: self.cause(read.locked_by),
            opacity: self.shown_opacity(at),
            container,
            mark: row_mark(facts, read.id, kind),
            position,
            siblings,
            chain_line: clip_line.map_or_else(|| self.chain_line(at), str::to_owned),
            clip: clip_line.is_some(),
            overrides_line: match &self.nodes[at].kind {
                NodeKind::Leaf(ObjectSnapshot::Clone(clone)) => {
                    crate::clone_panel::overrides_line(clone)
                }
                _ => String::new(),
            },
            via: None,
            read_only: false,
            page_tree: false,
            generator: None,
            fixture: None,
        }
    }
}

/// The flattened list of every visible row and the counts the panel needs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayerRows {
    rows: Vec<LayerRow>,
    objects: usize,
}

impl LayerRows {
    /// Names the rows of dimensions without a name of their own in `unit` (`0070` criterion 17):
    /// the rows are built without the document's display unit.
    #[must_use]
    pub fn with_dimension_unit(
        mut self,
        nodes: &[NodeRead],
        unit: curvyo_document_core::DisplayUnit,
    ) -> Self {
        for row in self
            .rows
            .iter_mut()
            .filter(|r| r.kind == RowKind::Dimension && !r.named)
        {
            if let Some(NodeKind::Leaf(ObjectSnapshot::Dimension(dimension))) =
                nodes.iter().find(|n| n.id == row.id).map(|n| &n.kind)
            {
                row.name = dimension_row_name(dimension, unit);
                row.text = dimension_row_text(dimension, unit);
            }
        }
        self
    }

    /// Shows the rows of generated objects as what they are (`specs/0141` UX notes §3): `label_of`
    /// answers the generator's label for a generated object and `None` for any other node. A row
    /// without a name of its own is named `"<Label> <id>"`.
    #[must_use]
    pub fn with_generated(mut self, label_of: impl Fn(NodeId) -> Option<String>) -> Self {
        for row in self
            .rows
            .iter_mut()
            .filter(|r| matches!(r.kind, RowKind::Path | RowKind::CompoundPath))
        {
            if let Some(label) = label_of(row.id) {
                row.kind = RowKind::Generated;
                if !row.named {
                    row.name = format!("{label} {}", row.id.short_id());
                    row.text.clone_from(&row.name);
                }
                row.generator = Some(label);
            }
        }
        self
    }

    /// The rows of `nodes` (a pre-order read, back to front) under `expansion` and `facts`.
    #[must_use]
    pub fn build(nodes: &[NodeRead], expansion: &Expansion, facts: RowFacts<'_>) -> Self {
        let tree = Tree::of(nodes, facts.selected);
        let mut rows = Vec::new();
        // Depth first, the front-most (last) child first.
        let mut stack: Vec<(usize, usize, usize)> = tree
            .top
            .iter()
            .enumerate()
            .map(|(place, &at)| (at, tree.top.len() - place, tree.top.len()))
            .collect();
        while let Some((at, position, siblings)) = stack.pop() {
            let row = tree.row(at, position, siblings, expansion, facts);
            if row.expanded() {
                let below = &tree.children[at];
                stack.extend(
                    below
                        .iter()
                        .enumerate()
                        .map(|(place, &child)| (child, below.len() - place, below.len())),
                );
            }
            rows.push(row);
        }
        let objects = nodes
            .iter()
            .filter(|read| read.kind != NodeKind::Layer)
            .count();
        Self { rows, objects }
    }

    /// How many rows the list has (`aria-rowcount`): the scrollbar is exact from it.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the list has no row (criterion 9).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// How many nodes are not layers: the subject line's count (criterion 4).
    #[must_use]
    pub const fn objects(&self) -> usize {
        self.objects
    }

    /// The rows from `first` on, at most `count`: what the page draws. O(count).
    #[must_use]
    pub fn window(&self, first: usize, count: usize) -> &[LayerRow] {
        let start = first.min(self.rows.len());
        let end = start.saturating_add(count).min(self.rows.len());
        &self.rows[start..end]
    }

    /// The row index of `id`, if its row is shown: its own row, not one inside a placed page
    /// and not the root or Fixtures row of a laser page's tree.
    #[must_use]
    pub fn index_of(&self, id: NodeId) -> Option<usize> {
        self.rows
            .iter()
            .position(|row| row.id == id && row.is_own())
    }

    /// The row of `id`, if it is shown (as [`LayerRows::index_of`]).
    #[must_use]
    pub fn row(&self, id: NodeId) -> Option<&LayerRow> {
        self.rows.iter().find(|row| row.id == id && row.is_own())
    }

    /// The rows in order, for a builder that adds to them.
    pub(crate) fn from_rows(rows: Vec<LayerRow>, objects: usize) -> Self {
        Self { rows, objects }
    }

    /// The rows, for a builder that takes them apart.
    pub(crate) fn into_rows(self) -> Vec<LayerRow> {
        self.rows
    }

    /// The rows from the row of `anchor` to the row of `clicked`, either way round, that share
    /// `clicked`'s parent, in stacking order (back to front): the range of a Shift-click
    /// (criterion 11). Only `clicked` when the anchor is not shown or has another parent.
    #[must_use]
    pub fn sibling_range(&self, anchor: NodeId, clicked: NodeId) -> Vec<NodeId> {
        let (Some(from), Some(to)) = (self.index_of(anchor), self.index_of(clicked)) else {
            return vec![clicked];
        };
        let parent = self.rows[to].parent;
        if self.rows[from].parent != parent {
            return vec![clicked];
        }
        let (low, high) = (from.min(to), from.max(to));
        self.rows[low..=high]
            .iter()
            .rev()
            .filter(|row| row.parent == parent)
            .map(|row| row.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Document, MovePlan, MoveTarget, Point, RectBounds};

    use super::*;

    fn rect(document: &Document, x: f64) -> NodeId {
        document.create_rect(RectBounds::from_corners(
            Point::new(x, 0.0),
            Point::new(x + 10.0, 10.0),
        ))
    }

    fn into(document: &Document, nodes: &[NodeId], layer: NodeId) {
        document
            .move_nodes(&MovePlan {
                nodes: nodes.to_vec(),
                target: MoveTarget::FrontOf(Some(layer)),
            })
            .unwrap();
    }

    fn rows(document: &Document, expansion: &Expansion, selected: &HashSet<NodeId>) -> LayerRows {
        LayerRows::build(
            &document.read_nodes(),
            expansion,
            RowFacts {
                selected,
                active_layer: None,
                entered: None,
            },
        )
    }

    fn ids(rows: &LayerRows) -> Vec<NodeId> {
        rows.window(0, usize::MAX)
            .iter()
            .map(|row| row.id)
            .collect()
    }

    /// Criterion 5's test: A, B, C gives C, B, A; a layer between B and C gives C, the layer
    /// (with its children), B, A.
    #[test]
    #[allow(clippy::many_single_char_names)]
    fn the_front_most_node_is_the_first_row() {
        let document = Document::new(1);
        let (a, b, c) = (
            rect(&document, 0.0),
            rect(&document, 20.0),
            rect(&document, 40.0),
        );
        let none = HashSet::new();
        assert_eq!(
            ids(&rows(&document, &Expansion::default(), &none)),
            vec![c, b, a]
        );
        let layer = document.new_layer(None);
        let (x, y) = (rect(&document, 60.0), rect(&document, 80.0));
        into(&document, &[x, y], layer);
        document
            .move_nodes(&MovePlan {
                nodes: vec![layer],
                target: MoveTarget::Below(c),
            })
            .unwrap();
        let list = rows(&document, &Expansion::default(), &none);
        assert_eq!(ids(&list), vec![c, layer, y, x, b, a]);
        let layer_row = list.row(layer).unwrap();
        assert_eq!((layer_row.position, layer_row.siblings), (2, 4));
        let y_row = list.row(y).unwrap();
        assert_eq!((y_row.depth, y_row.position, y_row.siblings), (1, 1, 2));
        assert_eq!(list.objects(), 5);
    }

    #[test]
    fn groups_start_collapsed_and_layers_expanded_and_collapsing_hides_descendants() {
        let document = Document::new(1);
        let (a, b) = (rect(&document, 0.0), rect(&document, 20.0));
        let group = document.group_objects(&[a, b]).unwrap();
        let layer = document.new_layer(None);
        into(&document, &[group], layer);
        let none = HashSet::new();
        let mut expansion = Expansion::default();
        assert_eq!(ids(&rows(&document, &expansion, &none)), vec![layer, group]);
        assert!(expansion.set(group, RowKind::Group, true));
        assert_eq!(
            ids(&rows(&document, &expansion, &none)),
            vec![layer, group, b, a]
        );
        assert!(expansion.set(layer, RowKind::Layer, false));
        assert_eq!(ids(&rows(&document, &expansion, &none)), vec![layer]);
        assert!(
            !expansion.set(layer, RowKind::Layer, false),
            "already collapsed"
        );
    }

    #[test]
    fn a_collapsed_container_with_a_selected_descendant_carries_the_mark() {
        let document = Document::new(1);
        let (a, b) = (rect(&document, 0.0), rect(&document, 20.0));
        let group = document.group_objects(&[a, b]).unwrap();
        let selected: HashSet<NodeId> = [a].into_iter().collect();
        let list = rows(&document, &Expansion::default(), &selected);
        assert!(
            list.row(group)
                .unwrap()
                .container
                .unwrap()
                .contains_selection
        );
        let mut open = Expansion::default();
        open.set(group, RowKind::Group, true);
        let list = rows(&document, &open, &selected);
        assert!(
            !list
                .row(group)
                .unwrap()
                .container
                .unwrap()
                .contains_selection
        );
        assert_eq!(list.row(a).unwrap().mark, RowMark::Selected);
    }

    #[test]
    fn default_names_and_the_opacity_readout() {
        let document = Document::new(1);
        let a = rect(&document, 0.0);
        let layer = document.new_layer(None);
        into(&document, &[a], layer);
        document
            .set_node_opacity(&[a], Opacity::new(0.6).unwrap())
            .unwrap();
        let list = rows(&document, &Expansion::default(), &HashSet::new());
        let row = list.row(a).unwrap();
        assert_eq!(row.name, format!("Rectangle {}", a.short_id()));
        assert!(!row.named);
        assert_eq!(row.opacity_readout().as_deref(), Some("60%"));
        let layer_row = list.row(layer).unwrap();
        assert_eq!(layer_row.name, "Layer 1");
        assert!(layer_row.named);
        assert_eq!(layer_row.opacity_readout(), None);
    }

    #[test]
    fn an_inherited_state_names_the_nearest_ancestor() {
        let document = Document::new(1);
        let a = rect(&document, 0.0);
        let layer = document.new_layer(None);
        document.rename_node(layer, "Cut").unwrap();
        into(&document, &[a], layer);
        document.set_node_visible(&[layer], false).unwrap();
        let list = rows(&document, &Expansion::default(), &HashSet::new());
        let row = list.row(a).unwrap();
        assert!(row.own.visible && !row.effective.visible);
        let cause = row.hidden_by.clone().unwrap();
        assert_eq!((cause.kind, cause.name.as_str()), ("layer", "Cut"));
    }

    #[test]
    #[allow(clippy::many_single_char_names)]
    fn a_shift_range_holds_only_siblings_of_the_clicked_row() {
        let document = Document::new(1);
        let ids_: Vec<NodeId> = (0..4).map(|i| rect(&document, f64::from(i))).collect();
        let layer = document.new_layer(None);
        let inner = rect(&document, 9.0);
        into(&document, &[inner], layer);
        let list = rows(&document, &Expansion::default(), &HashSet::new());
        assert_eq!(
            list.sibling_range(ids_[3], ids_[1]),
            vec![ids_[1], ids_[2], ids_[3]]
        );
        assert_eq!(list.sibling_range(inner, ids_[1]), vec![ids_[1]]);
    }

    #[test]
    fn a_window_is_a_slice_and_an_empty_document_has_no_rows() {
        let document = Document::new(1);
        let list = rows(&document, &Expansion::default(), &HashSet::new());
        assert!(list.is_empty());
        for i in 0..100 {
            rect(&document, f64::from(i));
        }
        let list = rows(&document, &Expansion::default(), &HashSet::new());
        assert_eq!(list.len(), 100);
        assert_eq!(list.window(90, 60).len(), 10);
        assert_eq!(list.window(500, 60).len(), 0);
    }
}
