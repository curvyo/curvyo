//! The Tool change view's model (`specs/3q0n` slice 9, ADR qyhc decision 5, `ux-notes.md` 13): the
//! top view of the work area with the stock, the page's fixtures with their keep-outs, the
//! magazine pockets, the sensor and the route as numbered legs, the step list of both paths and
//! the check lines of the route check. All positions are machine mm; nothing is drawn from a
//! guess: with no work offset the stock and the fixtures are not placed and the legs say "not
//! checked". The live marks come from the connector's `Status.change` in the frontend.

use curvyo_cnc_core::{
    ChangerPath, ChangerSetup, FlagKind, Leg, LegKind, MachineZ, Obstacle, Pocket, RouteCheck,
    change_legs, raised_safe_z, route_check,
};
use curvyo_document_core::Point;
use serde::Serialize;

use super::CncPage;
use crate::session::Session;

/// The keep-out grows by the tool's radius and this margin (S8-C10).
const MARGIN_MM: f64 = 2.0;

#[derive(Serialize)]
struct RectView {
    min: [f64; 2],
    max: [f64; 2],
}

#[derive(Serialize)]
struct FixtureView {
    name: String,
    /// The keep-out polygon, machine mm.
    outline: Vec<[f64; 2]>,
    /// "Clamp 1 · 20", " default" after a default, "height not set" without one (UX 17.2); the
    /// stock has none.
    label: Option<String>,
}

#[derive(Serialize)]
struct PocketView {
    number: usize,
    tool: u32,
    at: [f64; 2],
    /// One of the two pockets of this change.
    ringed: bool,
}

#[derive(Serialize)]
struct FlagView {
    fixture: String,
    /// The check line: "Leg 8 passes Fixture 5 ...".
    text: String,
}

#[derive(Serialize)]
struct LegView {
    number: usize,
    label: String,
    from: Option<[f64; 2]>,
    to: [f64; 2],
    /// The controller runs it (path 2): dashed, "Controller does this".
    controller: bool,
    /// A leg of the step list; the way back after Release is not.
    row: bool,
    flags: Vec<FlagView>,
}

#[derive(Serialize)]
struct StepView {
    label: String,
    /// `automatic`, `you` or `controller`.
    actor: &'static str,
    /// The guide row whose state this step takes, when it is one.
    row: Option<&'static str>,
    /// The leg disc of the step.
    leg: Option<usize>,
}

/// What the Tool change view draws and lists for one change.
#[derive(Serialize)]
pub struct ToolChangeView {
    /// `written` (Curvyo writes the moves) or `controller` (the controller's macro).
    path: &'static str,
    subject: String,
    area: RectView,
    stock: Option<RectView>,
    fixtures: Vec<FixtureView>,
    pockets: Vec<PocketView>,
    sensor: [f64; 2],
    legs: Vec<LegView>,
    steps: Vec<StepView>,
    /// The route check's lines: flagged legs, or "Legs not checked: no work offset known.".
    checks: Vec<String>,
    /// The safe Z that clears every known top; `None` offers no raise.
    raise_to: Option<f64>,
    /// The safe Z the maker raised this change to, when they did.
    raised: Option<f64>,
}

fn xy(p: curvyo_cnc_core::MachineXy) -> [f64; 2] {
    [p.x(), p.y()]
}

fn leg_label(kind: LegKind, pockets: &[Pocket]) -> String {
    let number = |tool: u32| {
        pockets
            .iter()
            .position(|p| p.tool == tool)
            .map_or(0, |i| i + 1)
    };
    match kind {
        LegKind::BackToPocket(tool) => format!("T{tool} to pocket {}", number(tool)),
        LegKind::ToPocket(tool) => format!("Pick T{tool} from pocket {}", number(tool)),
        LegKind::Waypoint(n) => format!("To waypoint {n}"),
        LegKind::ToSensor => "To the sensor".to_owned(),
        LegKind::Back(n) => format!("Back, leg {n}"),
    }
}

/// The written path's steps: the guide's rows with the legs between them (13.5).
fn written_steps(legs: &[Leg], pockets: &[Pocket]) -> Vec<StepView> {
    use curvyo_connector_core::change_guide::Row;
    let label = |i: usize| leg_label(legs[i].kind, pockets);
    let leg = |i: usize, row: Option<Row>| StepView {
        label: label(i),
        actor: "automatic",
        row: row.map(Row::key),
        leg: Some(i + 1),
    };
    let row = |r: Row| StepView {
        label: super::tool_change::row_label(r).to_owned(),
        actor: if r.actor() == curvyo_connector_core::change_guide::Actor::You {
            "you"
        } else {
            "automatic"
        },
        row: Some(r.key()),
        leg: None,
    };
    let mut steps = vec![
        row(Row::Stopped),
        leg(0, Some(Row::AtPocketOut)),
        row(Row::ToolOutOfHolder),
        leg(1, Some(Row::AtPocketIn)),
        row(Row::ToolInHolder),
    ];
    let to_sensor = legs.iter().position(|l| l.kind == LegKind::ToSensor);
    for (i, l) in legs.iter().enumerate().skip(2) {
        if l.is_row() && to_sensor.is_some_and(|s| i <= s) {
            steps.push(leg(i, None));
        }
    }
    steps.extend([
        row(Row::ProbeTouched),
        row(Row::LengthStored),
        row(Row::Release),
    ]);
    steps
}

/// The controller's sequence as configured: every step carries the chip Controller (S9-C16).
fn controller_steps(legs: &[Leg], pockets: &[Pocket]) -> Vec<StepView> {
    let mut steps: Vec<StepView> = Vec::new();
    for (i, l) in legs.iter().enumerate().filter(|(_, l)| l.is_row()) {
        steps.push(StepView {
            label: leg_label(l.kind, pockets),
            actor: "controller",
            row: None,
            leg: Some(i + 1),
        });
    }
    for label in ["Probe touched", "Length stored"] {
        steps.push(StepView {
            label: label.to_owned(),
            actor: "controller",
            row: None,
            leg: None,
        });
    }
    steps
}

fn flag_text(number: usize, flag: &curvyo_cnc_core::LegFlag) -> String {
    match flag.kind {
        FlagKind::HeightUnknown => format!(
            "Leg {number} passes {}; its height is not known.",
            flag.fixture
        ),
        // The stock keeps slice 9's words; a fixture's known height says it as UX 17.5 does.
        FlagKind::TooLow { .. } if flag.fixture == "Stock" => format!(
            "Leg {number} passes {} less than 5 mm above its top.",
            flag.fixture
        ),
        FlagKind::TooLow { .. } => {
            format!("Leg {number} passes {} below the safe Z.", flag.fixture)
        }
    }
}

fn leg_views(
    legs: &[Leg],
    pockets: &[Pocket],
    flags: &[curvyo_cnc_core::LegFlag],
    controller: bool,
) -> Vec<LegView> {
    legs.iter()
        .enumerate()
        .map(|(i, l)| LegView {
            number: i + 1,
            label: leg_label(l.kind, pockets),
            from: l.from.map(xy),
            to: xy(l.to),
            controller,
            row: l.is_row(),
            flags: flags
                .iter()
                .filter(|f| f.leg == i)
                .map(|f| FlagView {
                    fixture: f.fixture.clone(),
                    text: flag_text(i + 1, f),
                })
                .collect(),
        })
        .collect()
}

/// The stock's top face placed by the work offset `offset`.
fn stock_view(page: &CncPage, offset: [f64; 2]) -> Option<RectView> {
    let (lo, hi) = page.stock.as_deref()?.region.bounds();
    Some(RectView {
        min: [lo.x + offset[0], lo.y + offset[1]],
        max: [hi.x + offset[0], hi.y + offset[1]],
    })
}

/// The magazine's pockets, those of the two tools `ringed` marked.
fn pocket_views(pockets: &[Pocket], ringed: [u32; 2]) -> Vec<PocketView> {
    pockets
        .iter()
        .enumerate()
        .map(|(i, p)| PocketView {
            number: i + 1,
            tool: p.tool,
            at: xy(p.at),
            ringed: ringed.contains(&p.tool),
        })
        .collect()
}

/// The stock's keep-out when the work offset's Z places its top: work zero is the stock's top.
fn stock_obstacle(
    page: &CncPage,
    offset: [f64; 2],
    offset_z: Option<f64>,
    grow: f64,
) -> Option<Obstacle> {
    let top = MachineZ::new(offset_z?)?;
    let (lo, hi) = page.stock.as_deref()?.region.bounds();
    Some(Obstacle::boxed(
        "Stock",
        [lo.x + offset[0], lo.y + offset[1]],
        [hi.x + offset[0], hi.y + offset[1]],
        grow,
        Some(top),
    ))
}

impl Session {
    /// The label of each fixture on the bed, in the order of [`Self::change_obstacles`].
    fn keep_out_labels(&self) -> Vec<String> {
        use super::workholding::{Height, height_of};
        let number = curvyo_cnc_core::number;
        self.active_fixture_boxes()
            .into_iter()
            .map(|f| {
                let height = self
                    .document
                    .fixture(f.id)
                    .map_or(Height::Unset, |s| height_of(&s.kind, &s.params));
                match height {
                    Height::Typed(mm) => format!("{} · {}", f.name, number(mm)),
                    Height::Default(mm) => format!("{} · {} default", f.name, number(mm)),
                    Height::Unset => format!("{} · height not set", f.name),
                }
            })
            .collect()
    }

    /// The obstacles of the active page in machine mm: its fixtures' rotated footprints grown by
    /// `grow` mm, placed with the work offset `offset` (`MPos = WPos + WCO`). A fixture's top is
    /// known only when its height was typed, in machine Z with the work offset's Z (work zero is
    /// the stock's top, S15-C11); a default or missing height stays unknown.
    fn change_obstacles(
        &self,
        page: &CncPage,
        offset: [f64; 2],
        offset_z: Option<f64>,
        grow: f64,
    ) -> Vec<Obstacle> {
        let height = page.page.size.height.as_mm();
        let to_machine = |p: Point| [p.x + offset[0], (height - p.y) + offset[1]];
        self.active_fixture_boxes()
            .into_iter()
            .map(|f| {
                let top = self
                    .document
                    .fixture(f.id)
                    .and_then(
                        |s| match super::workholding::height_of(&s.kind, &s.params) {
                            super::workholding::Height::Typed(mm) => Some(mm),
                            _ => None,
                        },
                    )
                    .zip(offset_z)
                    .and_then(|(mm, z)| MachineZ::new(z + mm));
                Obstacle::polygon(&f.name, f.corners.map(to_machine).to_vec(), grow, top)
            })
            .collect()
    }

    /// The view of the change from the job's run `change` to the next (0-based) of the active
    /// CNC page, with the work offset `offset` when the controller reported one. `offset_z` is its
    /// Z: work zero is the stock's top, so it places the stock's top in machine Z (a known top, so
    /// a raise can be offered); without it the stock is no obstacle. `None` without a changer,
    /// with a changer that is refused, or beyond the job's last change.
    #[must_use]
    pub fn cnc_tool_change_view(
        &self,
        change: usize,
        offset: Option<[f64; 2]>,
        offset_z: Option<f64>,
    ) -> Option<ToolChangeView> {
        let page = self.active_cnc()?;
        let changer: &ChangerSetup = super::changer::of(&page)?;
        let travel = self.cnc_travel(&page);
        let job = self.cnc_job(&page, super::job::CncBuild::Cached);
        if super::changer::refusal(&page, &travel, &job.job).is_some() {
            return None;
        }
        let (from, to) = (job.job.runs.get(change)?, job.job.runs.get(change + 1)?);
        let (old, new) = (
            changer.pocket_of(u32::try_from(from.number).ok()?)?,
            changer.pocket_of(u32::try_from(to.number).ok()?)?,
        );
        let legs = change_legs(changer, old.1, new.1);
        let radius = from.tool.diameter.get().max(to.tool.diameter.get()) / 2.0;
        let labels = self.keep_out_labels();
        let obstacles = offset.map(|o| {
            let mut all = self.change_obstacles(&page, o, offset_z, radius + MARGIN_MM);
            all.extend(stock_obstacle(&page, o, offset_z, radius + MARGIN_MM));
            all
        });
        // The safe Z this change is written at: raised by the maker's press, else the machine's.
        let raised = self.raised_safe_z_of(&page, change);
        let safe_z = raised.unwrap_or(changer.safe_z);
        let check = route_check(&legs, safe_z, obstacles.as_deref());
        let (flags, checks) = match &check {
            RouteCheck::NotChecked => (
                Vec::new(),
                vec!["Legs not checked: no work offset known.".to_owned()],
            ),
            RouteCheck::Checked(flags) => (
                flags.clone(),
                flags.iter().map(|f| flag_text(f.leg + 1, f)).collect(),
            ),
        };
        let controller = changer.path == ChangerPath::ControllerMacro;
        let leg_views = leg_views(&legs, &changer.pockets, &flags, controller);
        let steps = if controller {
            controller_steps(&legs, &changer.pockets)
        } else {
            written_steps(&legs, &changer.pockets)
        };
        let path = if controller { "controller" } else { "written" };
        let words = if controller {
            "controller's macro"
        } else {
            "written moves"
        };
        Some(ToolChangeView {
            path,
            subject: format!(
                "T{} → T{} · {words} · {} legs",
                from.number,
                to.number,
                legs.len()
            ),
            area: RectView {
                min: [travel.min[0], travel.min[1]],
                max: [travel.max[0], travel.max[1]],
            },
            stock: offset.and_then(|o| stock_view(&page, o)),
            fixtures: obstacles
                .iter()
                .flatten()
                .enumerate()
                .map(|(i, o)| FixtureView {
                    name: o.name.clone(),
                    outline: o.grown_outline(),
                    label: labels.get(i).cloned(),
                })
                .collect(),
            pockets: pocket_views(&changer.pockets, [old.1.tool, new.1.tool]),
            sensor: xy(changer.sensor.at),
            legs: leg_views,
            steps,
            checks,
            // Offered only inside the Z travel; GRBL's machine Z ends at 0.
            raise_to: raised_safe_z(&flags).filter(|z| *z <= travel.max[2] + 1e-9),
            raised: raised.map(MachineZ::get),
        })
    }

    /// [`Self::cnc_tool_change_view`] as JSON; `null` without one. `offset` is the work offset's
    /// X and Y, and its Z when it has three numbers.
    #[must_use]
    pub fn cnc_tool_change_view_json(&self, change: u32, offset: Option<Vec<f64>>) -> String {
        let z = offset.as_ref().and_then(|o| o.get(2).copied());
        let xy = offset.and_then(|o| Some([*o.first()?, *o.get(1)?]));
        let view = self.cnc_tool_change_view(usize::try_from(change).unwrap_or(usize::MAX), xy, z);
        serde_json::to_string(&view).unwrap_or_else(|_| "null".to_owned())
    }

    /// The change the Play bar stands at (0-based), when the page has a changer and the position
    /// is at a change's start: the Tool change view plays that change (S9-C17). The Toolpath
    /// view's Play position, else the 3D panel's.
    #[must_use]
    pub fn cnc_play_change(&self) -> Option<u32> {
        let page = self.active_cnc()?;
        super::changer::of(&page)?;
        let t = self
            .manufacturing
            .cnc
            .play
            .or_else(|| self.cnc_panel_play_time(&page))?;
        let job = self.cnc_job(&page, super::job::CncBuild::Cached);
        u32::try_from(super::tool_order::change_at(&job, t)?).ok()
    }

    /// The safe Z the maker raised `change` of `page` to.
    fn raised_safe_z_of(&self, page: &CncPage, change: usize) -> Option<MachineZ> {
        self.manufacturing
            .cnc
            .raised
            .get(&page.id)?
            .get(&change)
            .copied()
    }

    /// "Raise safe Z" of the pane (S9-C4): the safe Z of change `change` of the active page's job
    /// becomes the top plus 5 mm that the route check offered, for the files written from now on.
    /// Session state only, never the project or the machine; whether anything was raised.
    pub fn cnc_raise_safe_z(&mut self, change: u32, offset: Option<Vec<f64>>) -> bool {
        let index = usize::try_from(change).unwrap_or(usize::MAX);
        let z = offset.as_ref().and_then(|o| o.get(2).copied());
        let xy = offset.and_then(|o| Some([*o.first()?, *o.get(1)?]));
        let Some(page) = self.active_cnc() else {
            return false;
        };
        let Some(raise) = self
            .cnc_tool_change_view(index, xy, z)
            .and_then(|v| v.raise_to)
            .and_then(MachineZ::new)
        else {
            return false;
        };
        self.manufacturing
            .cnc
            .raised
            .entry(page.id)
            .or_default()
            .insert(index, raise);
        true
    }
}
