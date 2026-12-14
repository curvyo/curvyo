//! The CNC 3D preview panel's own Play (`specs/aavx-cnc-3d-preview-panel` criteria 3, 7, 16,
//! `adrs.md` PV2, PV6, PV7): its play position apart from the play bar's, its clock that waits
//! for the map, and what its pane shows (readouts, the label at the stock's corner, markers).

use curvyo_cnc_core::WorkPoint;
use curvyo_cnc_core::height_map::{MapAt, MapJob, VISIT_CAP};
use serde_json::{Value, json};

use super::super::Session;
use super::super::output::PLAY_WHOLE_MS;
use super::CncPage;
use super::job::CncJobView;
use super::material::{Viewer, map_extent};
use super::tool_order::{change_times, tool_line};
use super::view_text::play_readout;

/// The cell visits one Play frame of the panel may sweep: 8 ms at the build's calibrated rate
/// (PV7; a heavier step makes the clock wait, Frage 24 A).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a positive constant
pub(in crate::session) const PLAY_VISITS: usize = (VISIT_CAP * 8.0 / 1_500.0) as usize;

/// The narrowest board in px that carries its label (criterion 7).
const LABEL_MIN_PX: f64 = 80.0;

/// The time in seconds where the map stands at `at` of `job`: the start of its move plus the
/// part of the move it reached, by length.
fn time_of(view: &CncJobView, job: &MapJob, at: MapAt) -> Option<f64> {
    let segments = job.segments();
    let s = segments.get(at.segment)?;
    let index = s.move_index;
    let start = index
        .checked_sub(1)
        .and_then(|k| view.move_end.get(k).copied())
        .unwrap_or(0.0);
    let end = view.move_end.get(index).copied().unwrap_or(start);
    let of_move: Vec<_> = segments.iter().filter(|g| g.move_index == index).collect();
    let total: f64 = of_move.iter().map(|g| g.from.distance(g.to)).sum();
    let before: f64 = segments[..at.segment]
        .iter()
        .filter(|g| g.move_index == index)
        .map(|g| g.from.distance(g.to))
        .sum::<f64>()
        + at.fraction * s.from.distance(s.to);
    let f = if total > 0.0 { before / total } else { 0.0 };
    Some(start + f * (end - start))
}

impl Session {
    /// The play time of `page`'s panel; `None` shows the whole job.
    pub(in crate::session) fn cnc_panel_play_time(&self, page: &CncPage) -> Option<f64> {
        self.manufacturing
            .cnc
            .panels
            .pages
            .get(&page.id)
            .and_then(|s| s.play)
    }

    /// Moves the panel's position to `seconds` of the active page's job (a check's "line n" while
    /// the pane is open, criterion 3); Play pauses.
    pub(in crate::session) fn cnc_panel_go_to(&mut self, seconds: f64) {
        let Some(page) = self.cnc_panel_page() else {
            return;
        };
        let total = self.held_cnc_job(&page).total.get();
        let state = self.cnc_panel_state(&page);
        state.play = Some(seconds.clamp(0.0, total));
        state.playing = None;
    }

    /// The panel's slider moved to `fraction` (0 to 1) of the job's time; never the play bar's
    /// (criterion 3).
    pub fn set_cnc_panel_position(&mut self, fraction: f64) {
        let Some(page) = self.cnc_panel_page() else {
            return;
        };
        let total = self.held_cnc_job(&page).total.get();
        let f = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.cnc_panel_state(&page).play = Some(f * total);
    }

    /// The arrows and page keys of the panel's slider: `percent` of the run.
    pub fn step_cnc_panel_position(&mut self, percent: f64) {
        let Some(page) = self.cnc_panel_page() else {
            return;
        };
        let total = self.held_cnc_job(&page).total.get();
        if total <= 0.0 {
            return;
        }
        let at = self.cnc_panel_play_time(&page).unwrap_or(total);
        self.set_cnc_panel_position(at / total + percent / 100.0);
    }

    /// The panel's Play or Pause at the clock `now_ms`: from the slider, or from 0 at the end.
    /// Whether it plays now.
    pub fn toggle_cnc_panel_play(&mut self, now_ms: f64) -> bool {
        let Some(page) = self.cnc_panel_page() else {
            return false;
        };
        let total = self.held_cnc_job(&page).total.get();
        let state = self.cnc_panel_state(&page);
        if state.playing.take().is_some() || total <= 0.0 || !state.open {
            return false;
        }
        if state.play.is_none_or(|t| t >= total) {
            state.play = Some(0.0);
        }
        state.playing = Some(now_ms);
        true
    }

    /// One animation frame of the panel's Play at `now_ms`: the clock runs the job in
    /// `PLAY_WHOLE_MS`, stops at each tool change and at the end, and waits for the map when a
    /// step would sweep more than `PLAY_VISITS` visits (Frage 24 A). Whether it still plays.
    pub fn cnc_panel_play_tick(&mut self, now_ms: f64) -> bool {
        let Some(page) = self.cnc_panel_page() else {
            return false;
        };
        let Some(state) = self.manufacturing.cnc.panels.pages.get(&page.id).cloned() else {
            return false;
        };
        let (Some(last), true) = (state.playing, state.open) else {
            return false;
        };
        let view = self.held_cnc_job(&page);
        let total = view.total.get();
        let before = state.play.unwrap_or(0.0);
        let mut t = (before + (now_ms - last).max(0.0) / PLAY_WHOLE_MS * total).min(total);
        let stop = change_times(&view)
            .into_iter()
            .find(|&c| before < c && c <= t);
        if let Some(stop) = stop {
            t = stop;
        }
        // The map sweeps at most a frame's visits; the clock stays where the map stands.
        let reached = self.with_cnc_map_of(
            &view,
            Viewer::Panel,
            Some(t),
            PLAY_VISITS,
            |_, job, _, at| at.and_then(|at| time_of(&view, job, at)),
        );
        let waited = reached.flatten().filter(|&r| r < t);
        if let Some(r) = waited {
            t = r.max(before);
        }
        let done = waited.is_none() && (t >= total || stop.is_some());
        let state = self.cnc_panel_state(&page);
        state.play = Some(t);
        state.playing = (!done).then_some(now_ms);
        !done
    }

    /// A marker pressed inside the pane: moves only the pane's position to the start of move
    /// `index` (criterion 3, T2). Whether the pane took it.
    pub fn cnc_panel_show_move(&mut self, index: usize) -> bool {
        let Some(page) = self.cnc_panel_page() else {
            return false;
        };
        let view = self.held_cnc_job(&page);
        if index >= view.job.moves.len() {
            return false;
        }
        let start = index
            .checked_sub(1)
            .and_then(|k| view.move_end.get(k).copied())
            .unwrap_or(0.0);
        self.cnc_panel_go_to(start);
        true
    }

    /// The label of `page`'s stock in the panel (criterion 7): its text and the surface px of its
    /// anchor, the stock's front-left top corner (5mrn S8) projected by the panel camera; `None`
    /// without a stock, while the board is under 80 px wide or the anchor lies outside the pane.
    pub(in crate::session) fn cnc_panel_label(&self, page: &CncPage) -> Option<(String, f64, f64)> {
        let stock = page.stock.as_ref()?;
        let (w, h) = self.cnc_panel_size();
        let (lo, hi) = stock.region.bounds();
        let xs: Vec<f64> = [(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)]
            .iter()
            .filter_map(|&(x, y)| self.cnc_panel_project(page, WorkPoint::mm(x, y, 0.0)))
            .map(|p| p.0)
            .collect();
        let width = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - xs.iter().copied().fold(f64::INFINITY, f64::min);
        if xs.len() < 4 || width < LABEL_MIN_PX {
            return None;
        }
        let anchor = stock.region.label_anchor();
        let (x, y) = self.cnc_panel_project(page, WorkPoint::mm(anchor.x, anchor.y, 0.0))?;
        let inside = (0.0..=w).contains(&x) && (0.0..=h).contains(&y);
        inside.then(|| (stock.label(page.material.as_deref()), x, y))
    }

    /// The pane's view as JSON (criteria 1, 3, 7, 9): whether the toggle shows and the pane is
    /// open, the subject line, the slider, Play, the readouts, the label and the markers; `null`
    /// on a page without the toggle.
    #[must_use]
    pub fn cnc_panel_view_json(&self) -> String {
        self.cnc_panel_view()
            .map_or_else(|| "null".to_owned(), |v| v.to_string())
    }

    /// [`Session::cnc_panel_view_json`] as a value.
    pub(in crate::session) fn cnc_panel_view(&self) -> Option<Value> {
        let page = self.cnc_panel_page()?;
        let open = self.cnc_panel_open();
        let count = page.operations.len();
        let subject = format!(
            "{} · {count} {}",
            page.page.name,
            if count == 1 {
                "operation"
            } else {
                "operations"
            }
        );
        if !open {
            return Some(json!({"open": false, "subject": subject}));
        }
        let view = self.held_cnc_job(&page);
        let total = view.total.get();
        let t = self.cnc_panel_play_time(&page);
        let state = self.manufacturing.cnc.panels.pages.get(&page.id);
        let removed = self.with_cnc_map_of(&view, Viewer::Panel, t, usize::MAX, |map, _, _, _| {
            format!("Removed: {:.1} cm³", map.removed().cm3())
        });
        let enabled = !view.job.moves.is_empty() && total > 0.0;
        let label = self.cnc_panel_label(&page);
        Some(json!({
            "open": true,
            "subject": subject,
            "fraction": if total > 0.0 { t.unwrap_or(total) / total } else { 1.0 },
            "playing": state.is_some_and(|s| s.playing.is_some()),
            "enabled": enabled,
            "readout": if enabled { play_readout(&view, t)["text"].clone() } else { Value::Null },
            "toolLine": tool_line(&page, &view, t, || self.cnc_change_views()),
            "removed": removed,
            "building": self.cnc_material_building(),
            "label": label.as_ref().map(|(text, x, y)| json!({"text": text, "x": x, "y": y})),
            "description": label.map(|(text, _, _)| text),
            "markers": self.cnc_panel_markers(&page, &view),
            "stock": map_extent(&page).stock.is_some(),
        }))
    }

    /// The warnings' markers projected by the panel camera (criterion 2).
    fn cnc_panel_markers(&self, page: &CncPage, view: &CncJobView) -> Vec<Value> {
        let (w, h) = self.cnc_panel_size();
        self.cnc_material_warnings(page, view)
            .into_iter()
            .filter_map(|(warning, line)| {
                let (x, y) = self.cnc_panel_project(page, warning.at)?;
                ((0.0..=w).contains(&x) && (0.0..=h).contains(&y)).then(|| {
                    json!({"x": x, "y": y, "text": warning.text(line), "move": warning.move_index})
                })
            })
            .collect()
    }
}
