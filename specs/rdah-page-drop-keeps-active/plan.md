# Plan: page drop keeps the active page

Crates: `curvyo-editor-wasm` (session, wasm glue), frontend (`libraryDrag.tsx`).

## Tasks
- [x] `session/page_drop_tests.rs`: one table over every landing path, red first - criteria 1-13
- [x] Clone drop (`clone_drop.rs`, `select.rs`, dead `clone_drop_target` removed) - criterion 2
- [x] Sketch row, page row, Place clone on (`row_drag.rs`, `sketch_use.rs`; `place_sketch_clone` loses its target) - criteria 3, 4
- [x] Place on (`place_on.rs`) - criterion 4
- [x] Library slot drop: `set_slot_landing_page` + `landing_on_slot_page` (the put reads the slot's page in place and gives the page back); frontend names the page instead of activating it; wasm `activate_page_in_place` export removed - criterion 5
- [x] Specs 0165, 0098, 0099 amended - "Changes to accepted specs"
