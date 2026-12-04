//! The Depth and Weeding parts of a plotter row (`specs/0159-cutting-plotter` criteria 104, 108,
//! `ux-notes.md` 26.1): the Depth strip with Through pressure per page format, the Weeding group's
//! Direction strip, and line 3's "Through" and weeding words.

use curvyo_cutter_core::{
    CutterSettings, Depth, KEY_DEPTH, KEY_WEEDING_DIRECTION, OpKind, OutputFormat, PathOptions,
    WeedDirection,
};
use serde_json::{Map, Value, json};

/// The numbers a row shows as written: on Cut through, the Through pressure for Pressure
/// (criterion 108).
pub(super) fn written(kind: OpKind, s: CutterSettings, o: &PathOptions) -> CutterSettings {
    if kind == OpKind::Cut {
        CutterSettings {
            pressure: o.depth.pressure(s.pressure),
            ..s
        }
    } else {
        s
    }
}

/// Adds the row's Depth strip (Cut, not on a DXF page) with whether Through pressure shows (Cut
/// through on a page that writes Pressure), and its Weeding group's Direction strip (Cut and
/// Wavy), to `map` (UX 26.1, C46).
pub(super) fn add_parts(
    map: &mut Map<String, Value>,
    kind: OpKind,
    o: &PathOptions,
    format: OutputFormat,
) {
    if kind == OpKind::Cut && format != OutputFormat::Dxf {
        map.insert(
            "depthStrip".to_owned(),
            json!({
                "field": KEY_DEPTH,
                "label": "Depth",
                "value": o.depth.depth.key(),
                "cells": Depth::ALL.iter().map(|d| json!({"id": d.key(), "label": d.label()})).collect::<Vec<_>>(),
                "breakAfter": [],
            }),
        );
        map.insert(
            "throughPressure".to_owned(),
            Value::from(o.depth.depth == Depth::Through && format.writes_pressure()),
        );
    }
    if kind.has_weeding() {
        map.insert(
            "weedDirection".to_owned(),
            json!({
                "field": KEY_WEEDING_DIRECTION,
                "label": "Direction",
                "value": o.weeding.direction.key(),
                "cells": WeedDirection::ALL.iter().map(|d| json!({"id": d.key(), "label": d.label()})).collect::<Vec<_>>(),
                "breakAfter": [],
            }),
        );
    }
}

/// Line 3 with Cut through's word and the weeding words (UX 26.1, C48): "Through 90 %, ..." where
/// the page writes Pressure, " - Cut through" where the machine sets the numbers, then ", box",
/// ", weed lines" or ", box, weed lines".
pub(super) fn line3_with(
    line: String,
    kind: OpKind,
    o: &PathOptions,
    format: OutputFormat,
) -> String {
    let mut line = line;
    if kind == OpKind::Cut && o.depth.depth == Depth::Through && format != OutputFormat::Dxf {
        line = if format.writes_pressure() {
            format!("Through {line}")
        } else if format.sets_numbers() {
            format!("{line} - Cut through")
        } else {
            // `CutcutGo` (Proposal): no Pressure to name, its depth is Z.
            format!("Through, {line}")
        };
    }
    if kind.has_weeding() {
        if o.weeding.boxed {
            line.push_str(", box");
        }
        if o.weeding.lines {
            line.push_str(", weed lines");
        }
    }
    line
}
