//! The cost of loading the palette store (`specs/0022-color-management` criterion 53, ADR 1v1w
//! Consequences): 100 store files of 512 entries are read at start in at most 200 ms of thread CPU
//! time (not wall time), asserted in release builds and printed in debug builds:
//! `cargo test --release -p curvyo-editor-wasm --test budget palettes_cpu_time:: -- --nocapture`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::Color;
use curvyo_editor_wasm::Session;
use curvyo_ui_core::colour_swatch::Swatch;
use curvyo_ui_core::palette_record::{PaletteEntry, PaletteRecord};
use curvyo_ui_core::palette_store::write_store;

const BUDGET: Duration = Duration::from_millis(200);

fn store_file(n: usize) -> (String, String) {
    let id = format!("00000000-0000-4000-8000-{n:012}");
    let entries = (0..512usize)
        .map(|e| PaletteEntry {
            swatch: Swatch {
                color: Color {
                    r: u8::try_from(e % 256).unwrap(),
                    g: u8::try_from(e / 256).unwrap(),
                    b: u8::try_from(n % 256).unwrap(),
                },
                alpha: if e % 7 == 0 { 128 } else { 255 },
            },
            name: (e % 3 == 0).then(|| format!("Thread {e}")),
            maker: (e % 5 == 0).then(|| "Madeira".to_owned()),
            code: (e % 5 == 0).then(|| format!("{}", 1000 + e)),
        })
        .collect();
    let record = PaletteRecord {
        id: id.clone(),
        created: n as u64,
        modified: n as u64,
        name: format!("Palette {n}"),
        entries,
    };
    (format!("{id}.gpl"), write_store(&record))
}

#[test]
fn a_store_of_100_palettes_of_512_entries_loads_within_the_budget() {
    let files: Vec<(String, String)> = (0..100).map(store_file).collect();
    let mut session = Session::new(1);
    let ((), spent) = cpu_time_of(|| session.load_palettes(&files, &[], true, None));
    println!("100 x 512 entries: {spent:?}");
    let view: serde_json::Value = serde_json::from_str(&session.colour_blocks_json()).unwrap();
    assert_eq!(view["palettes"].as_array().unwrap().len(), 100);
    assert_eq!(view["unreadable"], 0);
    if !cfg!(debug_assertions) {
        assert!(spent <= BUDGET, "loading took {spent:?}, budget {BUDGET:?}");
    }
}
