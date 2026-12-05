//! The running fixture jobs of a laser page as job blocks, one per kind (`specs/0103`; ADR 0064
//! §1), their parts mapped into page mm.

use curvyo_document_core::{Affine, NodeId};
use curvyo_laser_core::job::{
    BlockInput, BlockSource, CutOutItem, LeafGeometry, LeafInput, LeafOutline, Ring,
};
use curvyo_laser_core::operations::{KindRead, OperationKind};

use super::super::fixtures::FixtureRun;

/// The fixture runs as blocks, each part mapped by `to_page` (document to page mm).
pub(super) fn fixture_blocks(runs: &[FixtureRun], to_page: Option<Affine>) -> Vec<BlockInput> {
    let Some(map) = to_page else {
        return Vec::new();
    };
    runs.iter()
        .filter_map(|run| {
            let id = *run.jobs.first()?;
            let part_outlines: Vec<(NodeId, Vec<LeafOutline>)> = run
                .parts
                .iter()
                .map(|(fixture, outlines)| {
                    let mapped = outlines
                        .iter()
                        .map(|o| LeafOutline {
                            anchors: o
                                .anchors
                                .iter()
                                .map(|&(p, i, out)| {
                                    (
                                        map.apply_point(p),
                                        map.apply_vector(i),
                                        map.apply_vector(out),
                                    )
                                })
                                .collect(),
                            closed: o.closed,
                        })
                        .collect();
                    (*fixture, mapped)
                })
                .collect();
            let mut block = BlockInput {
                id,
                ring: Ring::Fixture,
                name: format!("Fixture jobs · {}", run.kind.label()),
                kind: KindRead::Known(run.kind),
                source: BlockSource::Fixture {
                    jobs: run.jobs.clone(),
                },
                leaves: Vec::new(),
                cut_out: Vec::new(),
            };
            for (at, (fixture, parts)) in part_outlines.into_iter().enumerate() {
                let stacking = u32::try_from(at).unwrap_or(u32::MAX);
                if run.kind == OperationKind::CutOut {
                    block.cut_out.push(CutOutItem {
                        item: fixture,
                        stacking,
                        leaves: vec![parts],
                        cut: curvyo_laser_core::tabs::LeafTabs::default(),
                        path: curvyo_laser_core::tabs::LeafPath::default(),
                    });
                } else {
                    block.leaves.push(LeafInput {
                        node: fixture,
                        stacking,
                        geometry: LeafGeometry::Outlines(parts),
                        cut: curvyo_laser_core::tabs::LeafTabs::default(),
                        path: curvyo_laser_core::tabs::LeafPath::default(),
                        stroke: curvyo_laser_core::job::LeafStroke::default(),
                        clip: None,
                    });
                }
            }
            Some(block)
        })
        .collect()
}
