//! Builds the job of one page from its input (ADR 0064 §7, §9): each block's numbers, its plan
//! from the cache entered where the previous block left the head, then the moves.

use std::sync::Arc;

use crate::job_anchor::{BurnBox, Placement, anchor_of, burn_box, shift_from};
use crate::job_input::{BlockInput, JobInput, LeafGeometry, PointUm, um_of_mm};
use crate::job_motion::Motion;
use crate::job_moves::{Block, Frame, Job, build_moves, running_z_um};
use crate::job_numbers::{
    BlockNumbers, NumbersContext, NumbersRead, block_numbers, frame_stand_in,
};
use crate::job_plan::{Plan, PlanCache};
use crate::job_reference_marks::marks_of;
use crate::machine_profile::ProfileValues;
use crate::material_record::MaterialRead;
use crate::output_settings::Start;
use crate::start_place::StartPoint;

/// The job and what the gate reads besides it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    /// The job.
    pub job: Job,
    /// The numbers of each input block, in input order.
    pub numbers: Vec<NumbersRead>,
    /// Whether each input block has a run (items and readable settings), in input order.
    pub runs: Vec<bool>,
    /// The index in [`Job::blocks`] of each input block that runs, in input order.
    pub job_block: Vec<Option<usize>>,
    /// The plan of each input block that runs, in input order.
    pub plans: Vec<Option<Arc<Plan>>>,
}

impl Built {
    /// Whether a fixture block with items has no numbers for want of a material pick or set
    /// (4 a): its geometry is missing from [`Built::job`] and only [`build_frame_job`] holds it.
    #[must_use]
    pub fn unpriced(&self) -> bool {
        self.numbers
            .iter()
            .zip(&self.runs)
            .any(|(read, &run)| run && read.blocks())
    }
}

/// The job of `input` with the library `materials`, plans reused from `cache`.
#[must_use]
pub fn build_job(input: &JobInput, materials: &[MaterialRead], cache: &mut PlanCache) -> Built {
    build_with(input, materials, cache, |_, read| read.numbers().copied())
}

/// The job a frame of `input` traces (`specs/0118` Frage 335 B): [`build_job`]'s, and a fixture
/// block with items and no material numbers runs its geometry at stand-in numbers, since a frame
/// never burns. Export and Send never read it. An operation-only job equals [`build_job`]'s
/// (`specs/0150` criterion 25).
#[must_use]
pub fn build_frame_job(
    input: &JobInput,
    materials: &[MaterialRead],
    cache: &mut PlanCache,
) -> Built {
    let max_feed = input.machine.values.max_feed;
    build_with(input, materials, cache, |block, read| {
        read.numbers()
            .copied()
            .or_else(|| frame_stand_in(block, read, max_feed))
    })
}

/// The job of `input` whose blocks run with the numbers `numbers` gives for their read.
fn build_with(
    input: &JobInput,
    materials: &[MaterialRead],
    cache: &mut PlanCache,
    numbers: impl Fn(&BlockInput, &NumbersRead) -> Option<BlockNumbers>,
) -> Built {
    // Clipped leaves burn only inside their clip (ADR 0109 §7).
    let input = &*crate::job_clip::clipped_input(input);
    let values = &input.machine.values;
    let motion = Motion::of_profile(values);
    let frame = frame_of(input);
    let context = numbers_context(input, materials);
    let mut built = empty_built(input, frame);
    let mut entry: PointUm = frame.origin();
    for block in &input.blocks {
        let read = block_numbers(block, context);
        let run = block.has_items() && !matches!(read, NumbersRead::Damaged);
        let (job_block, plan) = match (run, numbers(block, &read)) {
            (true, Some(numbers)) => {
                let plan = cache.plan(block, &numbers, entry, &motion);
                entry = plan.exit;
                built.job.blocks.push(job_block_of(block, &numbers, values));
                (Some(built.job.blocks.len() - 1), Some(plan))
            }
            _ => (None, None),
        };
        built.numbers.push(read);
        built.runs.push(run);
        built.job_block.push(job_block);
        built.plans.push(plan);
    }
    add_moves(&mut built, frame, input);
    let ids: Vec<_> = input.blocks.iter().map(|b| b.id).collect();
    // The pictures and the stored AI results they read (ADR 0077 §3).
    let assets: Vec<curvyo_document_core::AssetHash> = input
        .blocks
        .iter()
        .flat_map(|b| &b.leaves)
        .flat_map(|leaf| match &leaf.geometry {
            LeafGeometry::Image { asset, adjust, .. } => std::iter::once(asset.clone())
                .chain(
                    adjust
                        .stored_results()
                        .iter()
                        .map(crate::adjust::ResultRef::asset_hash),
                )
                .collect(),
            LeafGeometry::Outlines(_) | LeafGeometry::Gradient { .. } => Vec::new(),
        })
        .collect();
    let assets: Vec<&curvyo_document_core::AssetHash> = assets.iter().collect();
    let items: Vec<_> = input
        .blocks
        .iter()
        .flat_map(|b| &b.leaves)
        .map(|leaf| leaf.node)
        .collect();
    cache.retain(&ids, &assets, &items);
    built
}

/// Works up to about `dots` dots of the raster sweeps the job of `input` needs that `cache` does
/// not hold yet, in run order (ADR 0069 §12); whether all of them are held, so [`build_job`]
/// builds no dot. Building in steps gives the same job as building at once.
#[must_use]
pub fn prepare_job(
    input: &JobInput,
    materials: &[MaterialRead],
    cache: &mut PlanCache,
    mut dots: u64,
) -> bool {
    let input = &*crate::job_clip::clipped_input(input);
    let context = numbers_context(input, materials);
    let motion = Motion::of_profile(&input.machine.values);
    input.blocks.iter().all(|block| {
        let read = block_numbers(block, context);
        match read.numbers() {
            Some(numbers) if block.has_items() && !matches!(read, NumbersRead::Damaged) => {
                cache.prepare(block, numbers, &motion, &mut dots)
            }
            _ => true,
        }
    })
}

/// What the numbers of the blocks of `input` are read with.
fn numbers_context<'a>(input: &'a JobInput, materials: &'a [MaterialRead]) -> NumbersContext<'a> {
    let values = &input.machine.values;
    NumbersContext {
        materials,
        profile_id: &input.machine.profile_id,
        fixture_material: input.fixture_material.as_deref(),
        max_feed: values.max_feed,
    }
}

/// The bed of `input` in µm with its origin corner.
fn frame_of(input: &JobInput) -> Frame {
    Frame {
        corner: input.machine.values.origin,
        width: um_of_mm(input.machine.bed.width.as_mm()),
        height: um_of_mm(input.machine.bed.height.as_mm()),
    }
}

/// The job of `input` with no block and no move yet.
fn empty_built(input: &JobInput, frame: Frame) -> Built {
    let capacity = input.blocks.len();
    Built {
        job: Job {
            name: input.name.clone(),
            machine: input.machine.values.clone(),
            frame,
            start: input.start,
            home: frame.origin(),
            shift: PointUm::default(),
            blocks: Vec::new(),
            moves: Vec::new(),
            marks: None,
            sweeps: Vec::new(),
            air: crate::job_write_addon::AirOut::for_export(&input.machine.values),
        },
        numbers: Vec::with_capacity(capacity),
        runs: Vec::with_capacity(capacity),
        job_block: Vec::with_capacity(capacity),
        plans: Vec::with_capacity(capacity),
    }
}

/// The job block of the input `block` that runs with `numbers` on a machine of `values` (its
/// motorised Z, air assist and Air pump).
fn job_block_of(block: &BlockInput, numbers: &BlockNumbers, values: &ProfileValues) -> Block {
    Block {
        id: block.id,
        ring: block.ring,
        name: block.name.clone(),
        kind: numbers.kind,
        numbers: *numbers,
        z: running_z_um(numbers, values.motorised_z),
        air: numbers.options.running_air(values.air_assist),
        flow: crate::job_write_addon::block_flow(block, values),
    }
}

/// Fills the moves, the home and the shift of `built` from its blocks and plans.
fn add_moves(built: &mut Built, frame: Frame, input: &JobInput) {
    let pairs: Vec<(Block, &Plan)> = built
        .job
        .blocks
        .iter()
        .cloned()
        .zip(built.plans.iter().flatten().map(AsRef::as_ref))
        .collect();
    let place = placement(frame, input, &pairs);
    let marks = (!input.start.relative())
        .then(|| {
            let blocks: Vec<Block> = pairs.iter().map(|(b, _)| b.clone()).collect();
            let boxed = plan_box(&pairs).map(|b| (b.lo, b.hi));
            marks_of(input.reference_marks, boxed, &blocks, frame, place.shift)
        })
        .flatten();
    let moves = build_moves(frame, input.start, place, &pairs, marks.as_ref());
    built.job.marks = marks.map(|m| m.centres);
    built.job.moves = moves.moves;
    built.job.home = moves.home;
    built.job.shift = place.shift;
    built.job.sweeps = moves.sweeps;
}

/// Where the job of `pairs` stands (`specs/0118` O5, `specs/0140` criteria 11, 12): planned as
/// for Machine origin; with User origin or Stored point and a place for it, the box of every
/// burn path point and sweep end is moved so its anchor (the pressed one, else the origin
/// corner) lands on the point, and the job starts and ends there; with Head position and a
/// pressed anchor the job starts and ends at that point of its box.
fn placement(frame: Frame, input: &JobInput, pairs: &[(Block, &Plan)]) -> Placement {
    let at_origin = Placement::at_origin(frame);
    let target = match input.start {
        Start::UserOrigin => input.user_origin,
        Start::StoredPoint => match input.start_point {
            StartPoint::At(at) => Some(at),
            StartPoint::None | StartPoint::Missing => None,
        },
        _ => None,
    };
    let Some(b) = plan_box(pairs) else {
        return at_origin;
    };
    let from = anchor_of(b, input.anchor, frame.corner);
    match (input.start, target) {
        (Start::HeadPosition, _) if input.anchor.is_some() => Placement {
            home: from,
            shift: PointUm::default(),
            head_anchored: true,
        },
        (_, Some(origin)) => Placement {
            home: from,
            shift: shift_from(frame, from, origin),
            head_anchored: false,
        },
        _ => at_origin,
    }
}

/// The box of the burn points of `pairs`: the points of every path that burns and both ends of
/// every sweep (the set the frame outline and the bed check read from the moves).
fn plan_box(pairs: &[(Block, &Plan)]) -> Option<BurnBox> {
    let runs = pairs.iter().flat_map(|(_, plan)| &plan.runs);
    let paths = runs
        .clone()
        .flat_map(|run| &run.paths)
        .filter(|path| path.points.len() > 1)
        .flat_map(|path| path.points.iter().copied());
    let sweeps = runs
        .flat_map(|run| &run.sweeps)
        .flat_map(|planned| [planned.sweep.start, planned.sweep.end]);
    burn_box(paths.chain(sweeps))
}
