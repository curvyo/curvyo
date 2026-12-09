//! The colour block's memory of colours: the old colours of a selection, the history entries a
//! commit leaves, the swatch click and the restore (`specs/0022-color-management` criteria 5 to
//! 8, 10, 14, 23).
//!
//! "Old" is session state, captured when the style scope changes to a different set of objects;
//! the history and the host queue are `palettes.rs`.

use std::collections::HashMap;
use std::collections::HashSet;

use curvyo_document_core::{Color, NodeId, ObjectSnapshot, StyleEdit};
use curvyo_ui_core::colour_swatch::Swatch;

use super::Session;
use super::palettes::Pending;

/// The paint a colour block edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourSide {
    /// The stroke colour.
    Stroke,
    /// The fill colour.
    Fill,
}

impl ColourSide {
    /// The side named by the host (`"stroke"`, `"fill"`).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "stroke" => Some(Self::Stroke),
            "fill" => Some(Self::Fill),
            _ => None,
        }
    }

    pub(super) const fn paint(self) -> curvyo_document_core::ThreadPaint {
        match self {
            Self::Stroke => curvyo_document_core::ThreadPaint::Stroke,
            Self::Fill => curvyo_document_core::ThreadPaint::Fill,
        }
    }

    pub(super) const fn index(self) -> usize {
        match self {
            Self::Stroke => 0,
            Self::Fill => 1,
        }
    }
}

/// One object's colour: its id, the swatch and whether the paint is on.
pub(super) type Column = Vec<(NodeId, Swatch, bool)>;

/// The shared colour of a column: RGBA when all four bytes agree, `None` when they differ.
pub(super) fn uniform(column: &Column) -> Option<Swatch> {
    let (_, first, _) = column.first()?;
    column
        .iter()
        .all(|(_, swatch, _)| swatch == first)
        .then_some(*first)
}

/// The history entry a commit produced: the shared RGB with the shared alpha, `FF` when the alphas
/// differ; `None` when the objects ended with different RGB (nothing meaningful to record).
fn entry_of(column: &Column) -> Option<Swatch> {
    let (_, first, _) = column.first()?;
    if column
        .iter()
        .any(|(_, swatch, _)| swatch.color != first.color)
    {
        return None;
    }
    let alpha = if column
        .iter()
        .all(|(_, swatch, _)| swatch.alpha == first.alpha)
    {
        first.alpha
    } else {
        255
    };
    Some(Swatch {
        color: first.color,
        alpha,
    })
}

impl Session {
    /// The colours of `side` of the objects the panel edits now.
    pub(super) fn colour_column(&self, side: ColourSide) -> Column {
        self.colour_column_at(side, true)
    }

    /// [`Session::colour_column`], with a drag in flight shown (`previewed`) or the committed
    /// colours: the base an edit of one field of a model starts from.
    pub(super) fn colour_column_at(&self, side: ColourSide, previewed: bool) -> Column {
        let scope = self.style_scope();
        let mut objects = self.objects();
        // A drag in flight shows as if it were committed, so the fields and the pair follow it.
        if previewed && self.style.is_active() {
            let mut shown = objects.to_vec();
            self.style.apply_to(&mut shown);
            objects = shown.into();
        }
        let ids = match side {
            ColourSide::Stroke => scope.ids.clone(),
            ColourSide::Fill => scope.targets(&objects, &StyleEdit::FillColor(Color::BLACK)),
        };
        if ids.is_empty() {
            return Vec::new();
        }
        let by_id: HashMap<NodeId, &ObjectSnapshot> =
            objects.iter().map(|object| (object.id(), object)).collect();
        ids.iter()
            .filter_map(|id| by_id.get(id))
            .map(|object| {
                let style = object.style();
                match side {
                    ColourSide::Stroke => (
                        object.id(),
                        Swatch::of(style.stroke.color, style.stroke.opacity),
                        style.stroke.enabled,
                    ),
                    ColourSide::Fill => (
                        object.id(),
                        Swatch::of(style.fill.color, style.fill.opacity),
                        style.fill.paints(),
                    ),
                }
            })
            .collect()
    }

    /// Captures the old colours when the style scope changed to a different set of objects
    /// (criterion 5): not on an edit, undo, redo or a tab change. Called before every command of
    /// the colour block and by the read of its view.
    pub fn refresh_colour_old(&mut self) {
        let scope: HashSet<NodeId> = self.style_scope().ids.into_iter().collect();
        if scope == self.palettes.old_scope {
            return;
        }
        self.palettes.old = [
            self.colour_column(ColourSide::Stroke),
            self.colour_column(ColourSide::Fill),
        ];
        // The links go with the colours the old button restores (criterion 79).
        self.palettes.old_links = [ColourSide::Stroke, ColourSide::Fill].map(|side| {
            let ids: Vec<NodeId> = self.palettes.old[side.index()]
                .iter()
                .map(|(id, ..)| *id)
                .collect();
            let links = self.document.thread_links(&ids, side.paint());
            ids.into_iter()
                .zip(links)
                .filter_map(|(id, link)| link.map(|link| (id, link)))
                .collect()
        });
        self.palettes.old_scope = scope;
    }

    /// Records the colour a commit left on `side` when it changed any object (criterion 7):
    /// `before` is the column read before the write.
    pub(super) fn record_colour_commit(&mut self, side: ColourSide, before: &Column) {
        let after = self.colour_column(side);
        if *before == after {
            return;
        }
        if let Some(swatch) = entry_of(&after) {
            self.record_history(swatch);
        }
    }

    fn record_history(&mut self, swatch: Swatch) {
        // The project's own list: kept here while the project is open, written into the file when it
        // is saved, outside undo (ADR pbzb decisions 3 and 4).
        self.record_project_history(swatch);
        if let Some(swatch) = self.palettes.history.record(swatch) {
            self.palettes.outbox.push(Pending::History(swatch));
        }
    }

    /// The column to give [`Session::record_colour_commit`] for the field `name`
    /// (`"stroke-color"`, `"fill-color"`); `None` for any other field, which records nothing.
    pub(super) fn colour_side_of_field(field: curvyo_ui_core::StyleField) -> Option<ColourSide> {
        match field {
            curvyo_ui_core::StyleField::StrokeColor => Some(ColourSide::Stroke),
            curvyo_ui_core::StyleField::FillColor => Some(ColourSide::Fill),
            _ => None,
        }
    }

    pub(super) fn colour_side_of_edit(edit: &StyleEdit) -> Option<ColourSide> {
        match edit {
            StyleEdit::StrokeColor(_) | StyleEdit::StrokeRgba(..) => Some(ColourSide::Stroke),
            StyleEdit::FillColor(_) | StyleEdit::FillRgba(..) => Some(ColourSide::Fill),
            _ => None,
        }
    }

    /// Reads the column of `side` for a commit that follows: also takes the old colours when the
    /// selection changed.
    pub(super) fn column_before_commit(&mut self, side: ColourSide) -> Column {
        self.refresh_colour_old();
        self.colour_column(side)
    }

    /// A click or Enter on a swatch of History or Palette (criteria 10 and 14): the swatch is
    /// applied to the objects of the block as one commit and one undo step, alpha included; the
    /// stroke turns on, a fill never. `false` when there is nothing to edit.
    pub fn apply_colour_swatch(&mut self, side: ColourSide, swatch: Swatch) -> bool {
        self.apply_swatch_linked(side, swatch, None)
    }

    /// [`Session::apply_colour_swatch`] with the thread link of the palette entry the colour comes
    /// from, written in the same commit (criterion 77).
    pub(super) fn apply_swatch_linked(
        &mut self,
        side: ColourSide,
        swatch: Swatch,
        link: Option<&curvyo_document_core::ThreadLink>,
    ) -> bool {
        let before = self.column_before_commit(side);
        let (color, opacity) = (swatch.color, swatch.opacity());
        let edit = match side {
            ColourSide::Stroke => StyleEdit::StrokeRgba(color, opacity),
            ColourSide::Fill => StyleEdit::FillRgba(color, opacity),
        };
        let wrote = self.apply_style_edit_linked(&edit, link.map(|l| (side.paint(), l)));
        self.record_colour_commit(side, &before);
        wrote
    }

    /// The old button (criterion 6): every object takes its own old colour, one commit and one
    /// undo step; the Paint switch stays. `false` when no object differs from its old colour.
    pub fn restore_old_colours(&mut self, side: ColourSide) -> bool {
        self.refresh_colour_old();
        let before = self.colour_column(side);
        let old = self.palettes.old[side.index()].clone();
        let changes: Vec<(NodeId, Swatch, bool)> = before
            .iter()
            .filter_map(|(id, now, enabled)| {
                old.iter()
                    .find(|(old_id, ..)| old_id == id)
                    .filter(|(_, was, _)| was != now)
                    .map(|(_, was, _)| (*id, *was, *enabled))
            })
            .collect();
        if changes.is_empty() {
            return false;
        }
        let wrote = self.recording(|this| -> bool {
            this.flush_style_preview();
            let mut wrote = false;
            for (id, swatch, enabled) in &changes {
                let edit = match side {
                    ColourSide::Stroke => StyleEdit::StrokeRgba(swatch.color, swatch.opacity()),
                    ColourSide::Fill => StyleEdit::FillRgba(swatch.color, swatch.opacity()),
                };
                let link = this.palettes.old_links[side.index()].get(id).cloned();
                wrote |= this
                    .document
                    .edit_style_linked(&[*id], &edit, link.as_ref().map(|l| (side.paint(), l)))
                    .is_ok();
                // The write above turns a stroke on; the Paint switch is not part of a restore.
                if side == ColourSide::Stroke && !enabled {
                    let _ = this
                        .document
                        .edit_style(&[*id], &StyleEdit::StrokeEnabled(false));
                }
            }
            wrote
        });
        self.record_colour_commit(side, &before);
        wrote
    }
}
