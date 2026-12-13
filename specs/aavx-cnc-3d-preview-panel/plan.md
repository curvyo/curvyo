# Plan for the CNC 3D preview panel (slices 1 and 2)

Implementer, 2026-12-13. Criteria 1 to 17; decisions from `adrs.md` PV1 to PV8 and `ux-notes.md`
T1 to T5. Branch `story/cnc-stock-on-canvas` (built on top of `5mrn` slice 1, as the lead asked).
Own choices are marked **(Proposal)**. Where the documents disagree the specification wins: the
slab without a stock has walls (criterion 8, not T5), no bottom face is drawn (PV3, not UX §7),
the label has no "nearest visible corner" fallback (PV6, finding 2).

## Affected crates/modules

- `curvyo-cnc-core` `height_map`:
  - `grid.rs`: the grid gets an origin (PV4: the extent is the stock's bounding box), a
    constructor at a given cell (`Grid::over`), `MAX_CELLS` 4 to 16 million; `for_area` stays
    for the goldens (0.25 mm, doubled over the cap).
  - new `cell_rule.rs`: `choose_cell(extent, swept)`, `swept_mm2(segments, tools, extent)`,
    `VISIT_CAP` (calibrated, criterion 14, 16).
  - new `walls.rs`: the drawn top's quads from the cell mask and the closed walls under its
    boundary (PV3, criteria 6, 8).
  - `levels.rs`: the atlas value of a cell off the stock (`OFF_STOCK`), so the shader draws no
    top there.
  - `play.rs`: a sweep budget per Play step (Frage 24 A, PV7).
  - `sweep.rs`, `stock_cells.rs`: the cell spans read through the grid's origin.
- `curvyo-ui-core` `orbit_view.rs`: a camera about a box (`OrbitView::around`), the stock's centre
  (PV2).
- `curvyo-editor-wasm`:
  - new `session/cnc/panel.rs` (state per page: open, camera, play seconds, playing; presence,
    open, close), `session/cnc/panel_frame.rs` (the frame, the lines with the highlight, the
    walls, the label), `session/cnc/panel_play.rs` (its own Play, slider, readouts, markers).
  - `session/cnc/view3d.rs` loses the canvas mode (toggle, `on`, leave on a tool press) and keeps
    the job lines and the tool; `material.rs` keeps one shared build and a `MapPlay` per viewer.
  - `material_markers.rs`: the 2D markers moved out of `material.rs` (size).
  - `map_tiles.rs`: the 2D map's runs at a power-of-2 stride so a drawn cell is at least one
    device pixel (PV7).
  - new `gpu_panel.rs`: the panel's own `wgpu` device on its own canvas (PV1); `gpu_mesh3d*.rs`:
    origin, walls pipeline, off-stock discard, the highlight's dimming; `gpu.rs` loses
    `draw_3d`; `wasm_render.rs` loses the 3D branch; `wasm_output.rs` the panel's bindings.
- `frontend`: `sidePaneStore` kind `cnc-3d`; `CanvasArea` / `fontPreviewLayout` take the pane's
  and the drawing's minimum (360 and 652 px); new `components/cnc3d/` (pane, surface, footer) and
  `hooks/useCncPanel.ts`; the toggle in `OperationsSection`; `PlayBar` loses the 3D toggle and its
  slot (488 px); `PageFrames`, `Rulers`, `rulerBand.ts`, `ThreeDView.tsx` lose the canvas 3D mode.
- Docs: `0161` revision lines (107, 116, 117), `docs/design-system.md` rows "CNC play bar" and
  "3D view", `docs/requirements.md` R-MFG-CNC 3D wording.

## Tasks

- [x] 1. Core: grid origin and `Grid::over`, `MAX_CELLS` 16 million; old c107 test rewritten for
  the rule (c13, c14, c17).
- [x] 2. Core: `cell_rule.rs` table test first, then the rule; `VISIT_CAP` from a thread-CPU
  measurement of the reference build (c13, c14, c16).
- [x] 3. Core: `walls.rs` test first (rectangle 4 walls, L-shaped 6-sided outline 6 walls, top
  edges equal the drawn top's boundary, side edges paired, bottom loops closed; the slab too)
  (c6, c8).
- [x] 4. Core: Play's sweep budget (the clock waits for the map) (c16, Frage 24 A).
- [x] 5. ui-core: `OrbitView::around`; the label projection test (two azimuths, one zoom, within
  1 px of the f32 matrix) (c7).
- [x] 6. Session: panel state per page, presence rule in the CNC view, open/close, hidden on
  another page kind; own play seconds and Play; `cnc_show_move` moves the pane while open; pane
  markers move only the pane; highlight of the selected rows' moves; label text and point;
  removed readout (c1, c2, c3, c5, c7, c9, c10, c12).
- [x] 7. Session: delete the canvas 3D mode (toggle, `cnc_3d_on`, leave on tool press,
  `threeD` in the views, the 3D markers branch) (c4).
- [x] 8. Session: grid per page from the rule (stock box or work area, swept area of the job);
  the 2D map's stride (c13 to c16).
- [x] 9. wasm: `gpu_panel.rs` (second device, kept for the session, atlas freed on close),
  mesh: origin, walls, off-stock discard, dimming; bindings (c1, c2, c6, c8, c11).
- [x] 10. Frontend: pane kind, layout minimums, pane (header, surface with the label overlay and
  markers, footer with Play, slider, readout, Removed, tool line), Operations toggle, deletions
  in PlayBar (488 px), PageFrames, Rulers; canvas kept mounted after the first open (c1 to c5,
  c7, c10).
- [x] 11. Budgets: the 123 timing tests against the panel; build budgets at the chosen cell
  (c11, c16).
- [x] 12. Docs and the measured numbers below (c13, c16).

## Proposals and deviations

- **(Proposal)** The walls are drawn at one cell (stride 1) from a static list per grid; their tops
  read the atlas, so cuts lower them. Where the triangle bound coarsens a board-edge tile, its
  top's edge is a coarser polyline than the wall's top: a sliver at most the cut's detail between
  two stride samples, only where a cut crosses the board's edge (PV3 accepts the staircase).
- **(Proposal)** Without a stock the slab is as deep as the deepest cut, at least 1 mm.
- **(Proposal)** The selected rows' cutting moves at full `--cut`, the others at 35 % (UX §4).
- The map is still built on every CNC page with a job (the warnings of criterion 110 read it);
  only the viewers' maps (`MapPlay`) are held while shown. Criterion 11's "the map is built only as
  the 2D map or the panel needs it" is therefore not narrowed in this PR.
- Not built: the toggle's busy look (`LoaderCircle` after 150 ms, UX §2); closing the pane when
  the last operation is deleted (the pane hides; it shows again on undo).

## Validation

- Unit tests per criterion, named `c<n>_...`; timing tests with `cpu_time_of` (thread CPU time,
  `CURVYO_BUDGET_FACTOR`), never wall time.
- The look (closed board from four sides, label sticking, finer cuts) at the demo; device
  creation and shader compile are measured in the browser and reported there.
- No change to the project format (frozen at 110) or to G-code: the goldens stay byte-identical.

## Measured numbers (criterion 16, PV7)

**Measured in a test build (debug profile, dependencies at `opt-level` 3), thread CPU time**, by
`aavx_c16_the_finer_map_builds_within_its_budget` (editor budget tests). The release build that
PV4 and PV7 name did not fit the build machine's 580 s limit (LTO, one codegen unit); its numbers
are still owed. A debug build asserts no budget (`TIMED`), so these are reported, not gated.

| Input | Cell | Cells | Visits | Full build |
|---|---|---|---|---|
| Golden of criterion 68, 100 x 100 mm | 0.05 mm | 4.0 million | under 0.1 million | 7 ms (300 ms) |
| Golden of criterion 68, 300 x 300 mm | 0.1 mm | 9.0 million | 0.3 million | 23 ms (300 ms) |
| 1,000 Profile items, 100 x 100 mm | 0.05 mm | 4.0 million | 41.8 million | 1,623 ms (1,500 ms) |
| 1,000 Profile items, 300 x 300 mm | 0.25 mm | 1.44 million | 37.7 million | 1,527 ms (1,500 ms) |

- Calibration: 222 million visits (1,000 Profile items at 0.05 mm over 200 x 150 mm) in 8.2 s:
  27 million visits per second, which would set `VISIT_CAP` at 32 million. It stays at 47 million
  (**Proposal**) until the release build is measured; at 32 million the 300 x 300 mm job of
  1,000 items would get 0.5 mm, coarser than today.
- Frage 23 [zqgm] is open by its own rule: the finest cell on 300 x 300 mm with that job is
  0.25 mm (coarser than 0.15 mm). Default A applies.
- Not measured: the panel's opening, orbit, zoom and Play frame (criterion 11) in release; their
  tests (`three_d_frames` of the 115 budget test) run against the panel. Peak wasm memory and atlas
  bytes (PV5) are not measured.

## Review fixes (2026-12-13)

- [x] Architect 1: the panel's device moves to the session New or Open puts in place
  (`cnc_panel_continue`, `frontend/src/lib/cncPanelDevice.ts`), after an attach in flight settles.
  2: WebGL 2 is probed once per app.
- [x] Architect 3: `VISIT_CAP` stays 47 million, unmeasured in release (the workspace release build
  stops at `curvyo-app`); `docs/technical-debt.md` entry.
- [x] UX U2: the start view and Home fit the box across a portrait pane's width too. U3: the
  drawing minimum is 652 px (the play bar's 152 px left edge, 488 and 12). U7: the 3D preview
  toggle turns busy while its map builds.
