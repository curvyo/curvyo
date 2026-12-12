//! What a page's job notes for its Lettering (`specs/0160-embroidery` criteria 187, 189, 191,
//! `adrs.md` EM73): the stitch-font texts in no operation, and the characters a Lettering's
//! texts lack, each a pure read of the page (no operation is ever created on read).

use curvyo_document_core::{NodeId, ObjectSnapshot};
use curvyo_embroidery_core::PlanItem;
use curvyo_text_core::FaceKind;
use serde_json::{Value, json};

use super::super::Session;
use super::super::operations::index::IndexedLeaf;
use super::EmbroideryPage;
use super::job::{EmbroideryJob, PlanBuild};

impl Session {
    /// The nodes of the texts in an Ink/Stitch font among `leaves` that no operation holds:
    /// `members` are the leaves each operation holds (criterion 189).
    pub(super) fn unsewn_stitch_texts(
        &self,
        leaves: &[IndexedLeaf],
        members: &[Vec<usize>],
    ) -> Vec<NodeId> {
        let read = self.document_read();
        let mut held = vec![false; leaves.len()];
        for &index in members.iter().flatten() {
            if let Some(h) = held.get_mut(index) {
                *h = true;
            }
        }
        let mut out = Vec::new();
        for (index, leaf) in leaves.iter().enumerate() {
            if held[index] {
                continue;
            }
            let Some(node) = super::super::output::select_id(leaf) else {
                continue;
            };
            let Some(ObjectSnapshot::Text(text)) = read.clones.get(node) else {
                continue;
            };
            let stitch = self
                .stitch_face_of(&text.font)
                .is_some_and(|face| face.kind() == FaceKind::Stitch);
            if stitch && !out.contains(&node) {
                out.push(node);
            }
        }
        out
    }

    /// The output group's Add Lettering (criterion 189): the stitch-font texts of the active
    /// embroidery page that no operation holds go to a Lettering as a Select bar press of its
    /// kind would put them (a new one, or the last), in one step; the selection is kept.
    /// Whether anything changed.
    pub fn add_lettering(&mut self) -> bool {
        let Some(page) = self.active_embroidery() else {
            return false;
        };
        let texts = self.embroidery_job(&page, PlanBuild::Cached).unsewn_texts;
        if texts.is_empty() {
            return false;
        }
        let kept = self.selection.ids().to_vec();
        self.selection.set(&texts);
        let pressed = self.press_operation_kind("lettering", false);
        self.selection.set(&kept);
        pressed.is_some()
    }

    /// The characters the texts `nodes` lack in their fonts, each once in reading order, and the
    /// family of the first text that lacks one (criterion 191).
    pub(super) fn missing_letters(&self, nodes: &[Option<NodeId>]) -> (Vec<char>, String) {
        let read = self.document_read();
        let (mut out, mut family) = (Vec::new(), String::new());
        for node in nodes.iter().flatten() {
            let Some(ObjectSnapshot::Text(text)) = read.clones.get(*node) else {
                continue;
            };
            let Some(face) = self.face_of(&text.font) else {
                continue;
            };
            for c in face.missing_chars(&text.string) {
                if family.is_empty() {
                    family.clone_from(&text.font.family);
                }
                if !out.contains(&c) {
                    out.push(c);
                }
            }
        }
        (out, family)
    }
}

/// How a Lettering sews `items`, the first part of its line 3 (`ux-notes.md` 30.2): "Font's own
/// stitches" when every text is in an Ink/Stitch font, "Fill and satin" in outline fonts,
/// "Running" in single-line fonts, "Mixed" when they mix; empty without a text.
pub(super) fn lettering_look(items: &[PlanItem]) -> &'static str {
    let look = |i: &PlanItem| {
        i.lettering
            .as_ref()
            .map(|l| match (&l.stitch, l.single_line) {
                (Some(_), _) => "Font's own stitches",
                (None, true) => "Running",
                (None, false) => "Fill and satin",
            })
    };
    let mut looks = items.iter().filter_map(look);
    match looks.next() {
        None => "",
        Some(first) if looks.all(|l| l == first) => first,
        Some(_) => "Mixed",
    }
}

/// "Lettering 1: 'ß' and 'Ä' are not in Abril.", past 70 characters "Lettering 1: 6 characters
/// are not in Abril." (`ux-notes.md` 30.3).
fn missing_line(name: &str, (chars, family): &(Vec<char>, String)) -> String {
    let quoted: Vec<String> = chars.iter().map(|c| format!("'{c}'")).collect();
    let list = match quoted.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    };
    let verb = if chars.len() == 1 { "is" } else { "are" };
    let line = format!("{name}: {list} {verb} not in {family}.");
    if line.chars().count() <= 70 {
        line
    } else {
        format!("{name}: {} characters are not in {family}.", chars.len())
    }
}

/// "1 item" or "3 items".
fn items(n: usize) -> String {
    if n == 1 {
        "1 item".to_owned()
    } else {
        format!("{n} items")
    }
}

/// The Lettering lines of the output group (criteria 187, 189, 191; `ux-notes.md` M22): a
/// Lettering's items that are no text, the characters its texts lack, and the stitch-font texts
/// no operation sews with the Add Lettering action. Never a block.
pub(super) fn lettering_checks(page: &EmbroideryPage, job: &EmbroideryJob) -> Vec<Value> {
    let mut out = Vec::new();
    for (index, op) in page.operations.iter().enumerate() {
        let not_text = job.not_text[index];
        if not_text > 0 {
            let verb = if not_text == 1 { "is" } else { "are" };
            out.push(json!({
                "severity": "warn",
                "text": format!("{}: {} {verb} not a text; not sewn.", op.name, items(not_text)),
                "items": [],
            }));
        }
        if !job.missing[index].0.is_empty() {
            out.push(json!({
                "severity": "warn",
                "text": missing_line(&op.name, &job.missing[index]),
                "items": [],
            }));
        }
    }
    let unsewn = job.unsewn_texts.len();
    if unsewn > 0 {
        let noun = if unsewn == 1 { "text is" } else { "texts are" };
        out.push(json!({
            "severity": "warn",
            "text": format!("{unsewn} {noun} not sewn yet."),
            "items": job.unsewn_texts,
            "action": "add_lettering",
        }));
    }
    out
}
