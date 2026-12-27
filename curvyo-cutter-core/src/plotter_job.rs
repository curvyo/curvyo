//! The conversion from the builder's job to the formats crate's plotter job: every profile rule
//! (force range, speed level, carriage, clamp) is applied here, so the writers read none.

use curvyo_document_core::DocumentSize;
use machine_formats_core::plotter as out;
use machine_formats_core::units::{Length, MmPerMin};

use crate::cut_depth::Depth;
use crate::job::{CutterJob, OperationRun};
use crate::operation::OpKind;
use crate::picks::{Blade, Carriage};
use crate::profile::{CutterValues, OriginCorner};
use crate::tools::Tool;
use crate::{Clamp, CutcutgoSettings};

/// The crate's plotter job of `job` on a page of `size` named `name`, for the machine `values`
/// describes.
#[must_use]
pub fn plotter_job(
    job: &CutterJob,
    values: &CutterValues,
    size: DocumentSize,
    name: &str,
) -> out::PlotterJob {
    out::PlotterJob {
        title: format!("Curvyo CutcutGo job: {name}"),
        size: out::Size {
            width: out::Mm(size.width.as_mm()),
            height: out::Mm(size.height.as_mm()),
        },
        operations: job
            .operations
            .iter()
            .map(|run| operation(run, values))
            .collect(),
    }
}

/// What the writers read of the machine `values` describes.
#[must_use]
pub fn plotter_machine(values: &CutterValues) -> out::PlotterMachine {
    let z: CutcutgoSettings = values.cutcutgo;
    out::PlotterMachine {
        name: values.name.clone(),
        origin: match values.origin {
            OriginCorner::TopLeft => out::Origin::TopLeft,
            OriginCorner::BottomLeft => out::Origin::BottomLeft,
        },
        gpgl_step_um: Length(i64::from(values.gpgl.step_um())),
        cutcutgo: out::Cutcutgo {
            tool_up_um: Length(z.tool_up_um()),
            tool_down_um: Length(z.tool_down_um()),
            z_feed: MmPerMin(u32::from(z.z_feed())),
            left_margin_um: Length(z.left_margin_um()),
            through_um: Length(crate::THROUGH_Z_UM),
        },
    }
}

fn operation(run: &OperationRun, values: &CutterValues) -> out::PlotterOperation {
    let carriage = if values.two_carriages() {
        run.options.carriage_of(run.kind, values.cut_carriage)
    } else {
        Carriage::Tool1
    };
    out::PlotterOperation {
        name: run.name.clone(),
        kind: kind(run.kind),
        speed: out::Speed(run.settings.speed.get()),
        level: out::SpeedLevel(
            values
                .gpgl
                .speed_level(run.settings.speed, values.max_speed),
        ),
        force: out::Force(values.force.force_of(run.pressure())),
        // invariant: passes() is the 1 to 255 of `Passes`, or 1
        passes: out::Passes(u8::try_from(run.passes()).unwrap_or(u8::MAX)),
        cut_through: run.cuts_through(),
        tool: tool_of(run),
        material: run.material.clone().filter(|setting| !setting.is_empty()),
        depth: run
            .cuts_through()
            .then(|| Depth::Through.label().to_owned()),
        carriage: match carriage {
            Carriage::Tool1 => out::Carriage::One,
            Carriage::Tool2 => out::Carriage::Two,
        },
        clamp: match Clamp::cutcutgo(run.kind) {
            Clamp::A => out::Clamp::A,
            // invariant: `Clamp::cutcutgo` yields only A or B, never a carriage
            Clamp::B | Clamp::Carriage(_) => out::Clamp::B,
        },
        paths: run
            .paths
            .iter()
            .map(|path| out::PlotterPath {
                pieces: path
                    .pieces
                    .iter()
                    .map(|piece| {
                        piece
                            .iter()
                            .map(|p| out::PointUm { x: p.x, y: p.y })
                            .collect()
                    })
                    .collect(),
            })
            .collect(),
    }
}

const fn kind(kind: OpKind) -> out::Kind {
    match kind {
        OpKind::Cut => out::Kind::Cut,
        OpKind::Perforate => out::Kind::Perforate,
        OpKind::Score => out::Kind::Score,
        OpKind::Draw => out::Kind::Draw,
        OpKind::Wavy => out::Kind::Wavy,
        OpKind::Deboss => out::Kind::Deboss,
        OpKind::EngraveLine => out::Kind::EngraveLine,
        OpKind::Foil => out::Kind::Foil,
    }
}

/// The tool the maker sets in Design Space (criteria 40, 49): a Fine-point Cut, a Perforate and a
/// Draw need none.
fn tool_of(run: &OperationRun) -> Option<String> {
    match run.kind {
        OpKind::Score => Some(run.options.tool.label().to_owned()),
        OpKind::Cut if run.options.blade != Blade::FinePoint => {
            Some(run.options.blade.tool_name().to_owned())
        }
        OpKind::Deboss => Some(Tool::DebossingTip.label().to_owned()),
        OpKind::EngraveLine => Some(Tool::EngravingTip.label().to_owned()),
        OpKind::Wavy => Some(Tool::WavyBlade.label().to_owned()),
        OpKind::Foil => Some(format!("Foil {}", run.options.size.label().to_lowercase())),
        OpKind::Cut | OpKind::Perforate | OpKind::Draw => None,
    }
}
