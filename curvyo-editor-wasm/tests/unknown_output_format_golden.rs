//! A project file whose laser page names an output format no build knows (a newer Curvyo's): the golden
//! `laser_output_unknown_format_v110.curvyo` of `curvyo-document-core` opens, the page blocks and names the machine, and
//! Export writes nothing, never GRBL (`specs/bkdk-canonical-machine-interface` S4-C8).

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use curvyo_document_core::unpack;
use curvyo_editor_wasm::Session;
use serde_json::Value;

#[test]
fn a_project_file_with_an_unknown_output_format_blocks_and_writes_nothing() {
    let bytes = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-document-core/tests/fixtures/laser_output_unknown_format_v110.curvyo"),
    )
    .unwrap();
    let page = unpack(3, &bytes)
        .unwrap()
        .pages()
        .into_iter()
        .find(|p| p.kind.manufacturing().is_some())
        .unwrap();
    let mut s = Session::open(3, &bytes).unwrap();
    s.load_machine_profiles_json("[]");
    s.resize_viewport(1600.0, 1000.0);
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.output_group_json()).unwrap();
    assert_eq!(view["export"]["enabled"], false, "{view}");
    let blocks = view["checks"]
        .as_array()
        .map(|checks| {
            checks
                .iter()
                .filter(|c| c["severity"] == "block")
                .filter_map(|c| c["text"].as_str().map(str::to_lowercase))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    assert!(blocks.iter().any(|t| t.contains("machine")), "{view}");
    assert!(s.export_job("Untitled.curvyo").is_none());
}
