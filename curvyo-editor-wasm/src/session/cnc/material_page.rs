//! A CNC page's stored material and how its tools run on it (`specs/hhhm-cnc-materials`
//! criteria 5, 8, 9, 13, 14, 16, 20, `adrs.md` MR6, MR8, MR11): the register
//! `x.curvyo.cnc.material_copy`, the live-first resolution and the refresh of the copies, and the
//! output group's lines.

use curvyo_cnc_core::{
    CncMaterial, MATERIAL_COPY_FIELD, MATERIAL_FIELD, MachineLimits, OperationSettings, PROCESS_ID,
    PageMaterial, Reason, SAFE_RANGE_FIELD, SafeRange, ToolNumbers, centre_cut_line,
    cutting_length_line, flute_form_line, no_feeds_text, numbers_for, operation_numbers,
    reason_text, spindle_range_line,
};
use curvyo_document_core::{ManufacturingSnapshot, NodeId};
use serde_json::Value;

use super::super::Session;
use super::CncPage;
use super::tool_page::page_tools;

/// The material copy the page stores, with how many values were damaged: none without the
/// register, and a copy without an id, a name or valid ranges is ignored and counted (`adrs.md`
/// MR11), so the page runs on its Default numbers.
pub(in crate::session) fn stored_material_copy(
    manufacturing: &ManufacturingSnapshot,
) -> (Option<Box<CncMaterial>>, usize) {
    let key = format!("x.{PROCESS_ID}.{MATERIAL_COPY_FIELD}");
    let Some(stored) = manufacturing.process_values.get(&key) else {
        return (None, 0);
    };
    CncMaterial::of_copy_json(stored).map_or((None, 1), |copy| (Some(Box::new(copy)), 0))
}

/// The page's safe-range position (`x.curvyo.cnc.safe_range`, criterion 12): 25 without the
/// register; a value that is no whole percent from 0 to 100 reads 25 and is counted (MR11).
pub(in crate::session) fn stored_safe_range(
    manufacturing: &ManufacturingSnapshot,
) -> (SafeRange, usize) {
    let key = format!("x.{PROCESS_ID}.{SAFE_RANGE_FIELD}");
    let Some(stored) = manufacturing.process_values.get(&key) else {
        return (SafeRange::DEFAULT, 0);
    };
    stored
        .as_u64()
        .and_then(SafeRange::new)
        .map_or((SafeRange::DEFAULT, 1), |p| (p, 0))
}

impl CncPage {
    /// The name the page's tools look their own rows up by: the attached material's, else the
    /// page's Material as typed.
    fn row_name(&self) -> Option<String> {
        self.cnc_material
            .as_ref()
            .map(|m| m.name.clone())
            .or_else(|| self.material.clone())
    }

    /// The numbers operation `s` runs with (criteria 12, 16, 19): its tool at the operation's own
    /// safe-range position (else the page's), a V-carve's one pass, and a typed spindle speed over
    /// all of them.
    pub(in crate::session) fn operation_numbers(&self, s: &OperationSettings) -> ToolNumbers {
        let mut out = self.operation_base(s);
        if let Some(rpm) = s.rpm {
            out.tool.rpm = rpm;
        }
        out
    }

    /// [`Self::operation_numbers`] without the typed spindle speed: what the source behind it gives.
    pub(in crate::session) fn operation_base(&self, s: &OperationSettings) -> ToolNumbers {
        let name = self.row_name();
        let on = PageMaterial {
            name: name.as_deref(),
            material: self.cnc_material.as_deref(),
            safe_range: self.safe_range,
        };
        operation_numbers(self.tool(&s.tool), &on, &self.copy.values, s)
    }

    /// The warn lines of the page's numbers with the operation each belongs to (criteria 8, 9,
    /// 13, 14, `adrs.md` MR8), each once, none longer than 70 characters: the material a used
    /// tool has no row of, per operation the cutter lines (no centre cut, flute form), the
    /// spindle and rubbing lines of a calculated number and the spindle range line of any other.
    pub(in crate::session) fn numbers_checks(&self) -> Vec<(String, Option<String>)> {
        let mut out: Vec<(String, Option<String>)> = Vec::new();
        let mut push = |line: String, operation: Option<String>| {
            if !out.iter().any(|(text, _)| *text == line) {
                out.push((line, operation));
            }
        };
        for id in self.used_tool_ids() {
            if self.cnc_material.is_none()
                && let Some(material) = &self.material
                && self.tool(&id).for_material(Some(material)).1
            {
                push(no_feeds_text(&self.tool(&id).name(), material), None);
            }
        }
        let thickness = self.stock.as_ref().map(|s| s.thickness.as_mm());
        for op in &self.operations {
            let Some(kind) = Self::kind_of(op) else {
                continue;
            };
            let settings = self.settings_of(op).0;
            let numbers = self.operation_numbers(&settings);
            let tool = &numbers.tool;
            let at = Some(op.id.full_id());
            for line in [
                centre_cut_line(tool, settings.enters_by_plunge()),
                flute_form_line(tool, kind, settings.depth.get(), thickness),
                cutting_length_line(tool, kind, settings.depth.get()),
            ]
            .into_iter()
            .flatten()
            {
                push(line, at.clone());
            }
            if let Some(calc) = &numbers.calc {
                // A typed spindle speed or feed is never second-guessed (criterion 14).
                for reason in &calc.reasons {
                    let shown = match reason {
                        Reason::SpindleLimited { .. } => settings.rpm.is_none(),
                        Reason::Rubbing { .. } => settings.rpm.is_none() && settings.feed.is_none(),
                        _ => false,
                    };
                    if shown {
                        push(reason_text(reason), at.clone());
                    }
                }
            }
            if (numbers.calc.is_none() || settings.rpm.is_some())
                && let Some(line) = spindle_range_line(tool, tool.rpm, &self.copy.values)
            {
                push(line, at.clone());
            }
        }
        out
    }
}

impl Session {
    /// Resolves the page's material and sets its tools to the ones its operations run with
    /// (criteria 5, 7, 64, 65): the library's, the stored copies and the built-ins, each with its
    /// row of the page's Material, else the material's row of its kind, else its own numbers.
    pub(in crate::session) fn resolve_cnc_tools(&self, page: &mut CncPage) {
        let library = &self.manufacturing.cnc.materials;
        let live = page.material.as_ref().and_then(|_| {
            page.material_copy
                .as_ref()
                .and_then(|copy| library.find_or_starter(&copy.id))
        });
        page.material_in_library = live.is_some();
        page.cnc_material = live.map(Box::new).or_else(|| {
            page.material
                .as_ref()
                .and_then(|_| page.material_copy.clone())
        });
        let name = page.row_name();
        let material = page.cnc_material.clone();
        let limits = MachineLimits::of(&page.copy.values, false);
        let on = PageMaterial {
            name: name.as_deref(),
            material: material.as_deref(),
            safe_range: page.safe_range,
        };
        let numbers: Vec<ToolNumbers> = page_tools(&self.manufacturing.cnc.tools, &page.copies)
            .iter()
            .map(|t| numbers_for(t, &on, &limits))
            .collect();
        page.tools = numbers.iter().map(|n| n.tool.clone()).collect();
        page.numbers = numbers;
    }

    /// The stored material copies of every CNC page follow the library (`adrs.md` CM5): a copy
    /// whose record the library holds takes its name and rows, and the page's name register the
    /// new name; a copy the library lacks stays (it keeps the page running). One reserved commit,
    /// no step; at a material step and at a save.
    pub(in crate::session) fn refresh_cnc_material_copies(&mut self) {
        let library = &self.manufacturing.cnc.materials;
        let mut writes: Vec<(NodeId, &str, Value)> = Vec::new();
        for m in self.document.manufacturings() {
            if m.process != PROCESS_ID {
                continue;
            }
            let (Some(copy), _) = stored_material_copy(&m) else {
                continue;
            };
            let Some(live) = library.find_or_starter(&copy.id) else {
                continue;
            };
            if live != *copy {
                writes.push((m.id, MATERIAL_COPY_FIELD, live.copy_json()));
            }
            let page_name = super::tool_page::page_material(&m);
            if page_name.as_deref().is_some_and(|n| n != live.name) {
                writes.push((m.id, MATERIAL_FIELD, Value::from(live.name.as_str())));
            }
        }
        if !writes.is_empty() {
            let _ = self.document.refresh_process_registers(&writes);
        }
    }
}
