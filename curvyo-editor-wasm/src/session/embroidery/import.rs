//! Import of an embroidery file (`specs/0160-embroidery` criteria 134 to 139, `adrs.md` EM45,
//! `ux-notes.md` 25): its colour blocks as groups of open paths through the needle points and,
//! on an embroidery page, one Manual operation per block, all in one step "Import embroidery".

use curvyo_document_core::own_entries::{Direction, Entry, EntryRegister};
use curvyo_document_core::{
    AnchorId, AnchorKind, Color, Document, DrawingAnchor, DrawingNode, DrawingOutline,
    DrawingRegisters, Fill, Length, NewOperation, NodeId, Point, Stroke, Style, Vec2,
    member_key_text,
};
use curvyo_embroidery_core::{
    EmbroideryRead, EmbroiderySettings, OpKind, Order, OutputFormat, ReadBlock, SewingOrder,
    StitchPoint, ThreadColour, file_to_page, read,
};
use curvyo_ui_core::{import_layer_name, nothing_imported_notice};

use super::super::layers::ActiveLayer;
use super::super::{Session, Tool};
use super::item_sewing::entry_write;

/// The commit label of the one step; its history name is "Import embroidery".
pub const IMPORT_EMBROIDERY_COMMIT_LABEL: &str = "import_embroidery";

/// The stroke width of an imported run (criterion 135).
const RUN_STROKE_MM: f64 = 0.3;

/// What an embroidery import did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbroideryImportOutcome {
    /// This many paths came in, in this many groups, selected.
    Imported {
        /// The paths, one per run.
        paths: usize,
        /// The groups, one per colour block.
        groups: usize,
    },
    /// Nothing could be imported: the notice of criterion 139; nothing changed.
    Nothing(String),
}

/// One colour block as it enters the document: its group's name, its operation's name and its
/// thread.
struct BlockNames {
    group: String,
    operation: String,
    thread: ThreadColour,
}

/// The names and thread of each block of `file` (criteria 135, 136): a VP3 thread name names both
/// the group and the operation, else "Colour n" and "`<stem>` n".
fn block_names(file: &EmbroideryRead, blocks: &[ReadBlock], stem: &str) -> Vec<BlockNames> {
    blocks
        .iter()
        .enumerate()
        .map(|(n, block)| {
            let name = file
                .threads
                .get(block.index)
                .and_then(|t| t.name.as_deref())
                .and_then(curvyo_document_core::clean_name);
            BlockNames {
                group: name.clone().unwrap_or_else(|| format!("Colour {}", n + 1)),
                operation: name.unwrap_or_else(|| format!("{stem} {}", n + 1)),
                thread: file.block_colour(block.index),
            }
        })
        .collect()
}

/// The bounding box centre of every needle point of `blocks`, in tenths.
fn needle_centre(blocks: &[ReadBlock]) -> (f64, f64) {
    let points = || blocks.iter().flat_map(|b| b.runs.iter().flatten());
    let span = |f: fn(&StitchPoint) -> i32| {
        let lo = points().map(f).min().unwrap_or(0);
        let hi = points().map(f).max().unwrap_or(0);
        f64::midpoint(f64::from(lo), f64::from(hi))
    };
    (span(|p| p.x.get()), span(|p| p.y.get()))
}

/// The layer's groups: one per block, its runs as open paths of corner nodes placed by `place`
/// (the first run at the bottom), no fill and a 0.3 mm stroke in the block's thread.
fn drawing(
    blocks: &[ReadBlock],
    names: &[BlockNames],
    place: impl Fn(StitchPoint) -> Point,
) -> Vec<DrawingNode> {
    blocks
        .iter()
        .zip(names)
        .map(|(block, names)| {
            let (r, g, b) = names.thread.channels();
            let style = Style {
                stroke: Stroke {
                    width: Length::from_mm(RUN_STROKE_MM),
                    color: Color { r, g, b },
                    ..Stroke::default()
                },
                fill: Fill {
                    enabled: false,
                    ..Fill::default()
                },
            };
            let children = block
                .runs
                .iter()
                .map(|run| DrawingNode::Path {
                    registers: DrawingRegisters::default(),
                    outlines: vec![DrawingOutline {
                        closed: false,
                        anchors: run
                            .iter()
                            .map(|&at| DrawingAnchor {
                                point: place(at),
                                handle_in: Vec2::ZERO,
                                handle_out: Vec2::ZERO,
                                kind: AnchorKind::Corner,
                            })
                            .collect(),
                    }],
                    style: style.clone(),
                })
                .collect();
            DrawingNode::Group {
                registers: DrawingRegisters {
                    name: Some(names.group.clone()),
                    ..DrawingRegisters::default()
                },
                layer: false,
                clip: false,
                children,
            }
        })
        .collect()
}

/// The stored settings of an imported block's Manual operation: its thread and Drawing order
/// (criterion 136).
fn manual_settings(thread: ThreadColour) -> serde_json::Map<String, serde_json::Value> {
    let mut settings = EmbroiderySettings::default().write(OpKind::Manual, thread);
    SewingOrder {
        order: Order::Drawing,
        ..SewingOrder::default()
    }
    .write_into(&mut settings);
    settings
}

/// An embroidery file read and laid out, ready to be written in a batch.
pub(in crate::session) struct EmbroideryPlan {
    /// The new layer's name.
    pub(in crate::session) layer_name: String,
    /// The layer's groups.
    pub(in crate::session) nodes: Vec<DrawingNode>,
    /// The blocks' names and threads, in group order.
    blocks: Vec<BlockNames>,
    /// The embroidery page that gets the operations; `None` on another page.
    page: Option<NodeId>,
    /// The paths, one per run.
    pub(in crate::session) paths: usize,
}

impl EmbroideryPlan {
    /// Writes the plan inside the caller's batch with the anchor ids `anchors`: the layer, its
    /// groups and paths and, on an embroidery page, the Manual operations appended to its list,
    /// each with Direction As drawn on its group. The new layer and its groups.
    pub(in crate::session) fn write(
        &self,
        document: &Document,
        anchors: &[AnchorId],
    ) -> Option<(NodeId, Vec<NodeId>)> {
        let (layer, groups) = document
            .insert_drawing(&self.layer_name, &self.nodes, anchors, &[])
            .ok()?;
        let Some(page) = self.page else {
            return Some((layer, groups));
        };
        let first = document.operations(page).ok()?.len();
        let mut as_drawn = EntryRegister::default();
        as_drawn.set("0".to_owned(), Entry::new(None, Some(Direction::AsDrawn)));
        for (index, (group, names)) in (first..).zip(groups.iter().zip(&self.blocks)) {
            let settings = manual_settings(names.thread);
            let new = NewOperation {
                kind: OpKind::Manual.key(),
                name: &names.operation,
                settings: Some(&settings),
            };
            let op = document
                .add_operation(page, &new, index, &[vec![*group]])
                .ok()?;
            let write = entry_write(member_key_text(&[*group]), &as_drawn);
            document
                .write_operation_records(op, &[write], IMPORT_EMBROIDERY_COMMIT_LABEL)
                .ok()?;
        }
        Some((layer, groups))
    }
}

impl Session {
    /// The embroidery file `bytes` named `file_name` read as `format` and laid out (criteria 135
    /// to 138): on an embroidery page the file's origin on the work-area centre, elsewhere the
    /// needle points centred on `target` (document mm).
    ///
    /// # Errors
    /// The notice of criterion 139 when the file gives no needle point.
    pub(in crate::session) fn plan_embroidery(
        &self,
        format: OutputFormat,
        bytes: &[u8],
        file_name: &str,
        target: Point,
    ) -> Result<EmbroideryPlan, String> {
        let file = read(format, bytes);
        let blocks = file.blocks();
        if blocks.is_empty() {
            return Err(nothing_imported_notice(file_name));
        }
        let layer_name = import_layer_name(file_name);
        let names = block_names(&file, &blocks, &layer_name);
        let page = self.active_embroidery();
        let nodes = if let Some(page) = &page {
            let centre = page.centre();
            drawing(&blocks, &names, |at| file_to_page(centre, at))
        } else {
            let (cx, cy) = needle_centre(&blocks);
            drawing(&blocks, &names, |at| {
                Point::new(
                    target.x + (f64::from(at.x.get()) - cx) / 10.0,
                    target.y - (f64::from(at.y.get()) - cy) / 10.0,
                )
            })
        };
        Ok(EmbroideryPlan {
            layer_name,
            nodes,
            blocks: names,
            page: page.map(|p| p.id),
            paths: blocks.iter().map(|b| b.runs.len()).sum(),
        })
    }

    /// Import of an embroidery file `bytes` named `file_name` (criteria 134 to 139): one new top
    /// layer named after the file with one group per colour block and one open path per run; on
    /// an embroidery page the file's origin lies on the work-area centre and each block gets a
    /// Manual operation appended to the page's list, elsewhere the needle points are centred on
    /// the visible canvas. One step "Import embroidery"; the layer becomes active and its groups
    /// are selected. The Import button reaches the same through [`Session::import_add`].
    ///
    /// # Errors
    /// The file's extension names no embroidery format: nothing changed.
    pub fn import_embroidery(
        &mut self,
        bytes: &[u8],
        file_name: &str,
    ) -> Result<EmbroideryImportOutcome, String> {
        let format = OutputFormat::of_file_name(file_name)
            .ok_or_else(|| format!("{file_name} is no embroidery file."))?;
        if self.in_read_only_group() {
            return Ok(EmbroideryImportOutcome::Nothing(
                super::super::image_import::READ_ONLY_IMPORT_NOTICE.to_owned(),
            ));
        }
        let plan = match self.plan_embroidery(format, bytes, file_name, self.import_centre()) {
            Ok(plan) => plan,
            Err(notice) => return Ok(EmbroideryImportOutcome::Nothing(notice)),
        };
        let ids: Vec<_> = (0..DrawingNode::anchor_count(&plan.nodes))
            .map(|_| self.minter.mint())
            .collect();
        if self.tool != Tool::Select {
            self.set_tool(Tool::Select);
        }
        self.select.cancel_entry();
        let written = self.recording_unguarded(|this| {
            this.document
                .batch(IMPORT_EMBROIDERY_COMMIT_LABEL, |document| {
                    plan.write(document, &ids)
                })
        });
        let Some((layer, groups)) = written else {
            return Ok(EmbroideryImportOutcome::Nothing(nothing_imported_notice(
                file_name,
            )));
        };
        self.selection.set(&groups);
        // The groups are new in a new visible, unlocked layer: none is inert, so the selection
        // needs no read of the whole document here; the next frame makes that read (criterion 145).
        self.layers.active = ActiveLayer::Chosen(Some(layer));
        Ok(EmbroideryImportOutcome::Imported {
            paths: plan.paths,
            groups: groups.len(),
        })
    }
}
