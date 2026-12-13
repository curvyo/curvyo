# ADRs for the CNC 3D preview panel

Architect, 2026-12-13, for slices 1 and 2 (criteria 1 to 17). Everything here is a **(Proposal)**
unless it quotes an ADR, a criterion or a customer answer.

## ADRs this feature depends on

- `specs/0161-cnc-output/adrs.md` CN44 (height map), CN45 (play, scrub, checkpoints), CN47 (3D view
  on `wgpu` 30 / WebGL 2, levels per tile, `orbit_view`): reused; CN47's canvas mode is removed.
- `specs/5mrn-cnc-stock-on-canvas/adrs.md` ST1 and ST6: the stock outline, its cell mask and its
  label corner; until 5mrn lands the panel reads the old rectangle.
- ADR 0097 §8: no `cnc-core` to `connector-core` edge; the segments still come from the session.

No new ADR, crate or dependency. The project format does not change (criteria 10, 17).

## Decisions

**PV1. The panel draws on its own canvas with its own `wgpu` device.** Checked in `wgpu-hal`
30.0.1 `gles/web.rs` and `adapter.rs`: on WebGL an adapter is bound to the WebGL 2 context of the
canvas it was made for, and a surface of another canvas reports no capabilities, so one device
cannot present to two canvases.
- **Chosen:** the panel's `<canvas>` gets a second device through the same
  `create_surface_and_device`, with the same `gpu_mesh3d` pipeline and shader, in
  `curvyo-editor-wasm/src/gpu_panel.rs`. Device and canvas are made on the first open and kept
  for the session (a dropped device leaves its WebGL context to GC, and browsers drop the
  *oldest* context over their cap, which could be the main canvas); closing frees the atlas and
  stops drawing, so a closed panel costs nothing per frame (criterion 11).
- **Rejected: one window-sized canvas with a scissor rectangle for the panel.** The 2D canvas would
  have to span the side panel under the DOM, reworking its size, pixel ratio and hit testing.
- **Rejected: draw offscreen and read back.** A synchronous `readPixels` per frame stalls the GPU
  and does not fit 16 ms.
- **Reused:** `gpu_mesh3d*.rs`, `levels.rs`, `orbit_view.rs` and the `ThreeDView` input layer,
  now inside the panel (criterion 5). The 2D Material map keeps drawing row runs (no atlas).

**PV2. Panel state, its own play position.** Per CNC page, session state:
`CncPanel { open, camera: OrbitView, play: MapPlay, highlight }`.
- One shared `MapBuild` with its checkpoints per job (criterion 112); the play bar and the panel
  each own a `MapPlay` (criterion 3), held only while shown (Material on; panel open), so with both
  shown the core holds two grids.
- The camera orbits about the stock's centre (the work area's without one); the highlight
  (criterion 9) is the selected operation's vertex range as a uniform; drawing is on demand.

**PV3. A closed board** (criterion 6). The surface is the map's heightfield, drawn only where the
stock's cell mask (5mrn ST6) holds material: a quad is drawn when its four cells are on the mask.
- **Walls** are generated per tile from the mask, at the tile's stride: one vertical quad under
  every boundary edge of the drawn top, from the two vertices' heights down to −Thickness. Walls are
  explicit because with a stock the grid ends at the stock (PV4), so no outside cell can form a
  wall. This is the cause of today's open side, which appears where the stock meets the grid's edge.
- **Cuts** lower the wall tops, because a wall vertex *is* the boundary cell's height.
- **The bottom face is not drawn.** The camera stays above Z = 0, so it faces away at every angle.
- **Rejected: prism walls on the exact outline.** They are smooth but leave a seam to the
  cell-centred top unless every fragment is clipped to the outline. The staircase is at most one
  cell (0.05 to 0.25 mm), below a pixel at the panel's overview zoom.
- **Test** (restating criterion 6, as CN47 finding 5 did for 119):
  - the top's boundary edges equal the walls' top edges, edge for edge;
  - each wall's side edges pair with its neighbours' into closed loops;
  - a rectangle mask gives 4 straight walls (runs of collinear quads), a 6-sided outline gives 6.

**PV4. The finer cell: a pure rule.** `curvyo-cnc-core/src/height_map/cell_rule.rs` (table test):
`choose_cell(extent_mm, swept_mm2) -> cell`.
- **Extent:** the stock's bounding box, or the work area without a stock.
- **Swept:** the sum over the job's segments of each segment's bounding box grown by its tool
  radius and clipped to the extent; it is computed once per job from the segment list.
- **Choice:** the finest of 0.05, 0.1, 0.15, 0.2, 0.25 mm with `cells = extent / cell²` at most
  **16 million** and `visits = swept / cell²` at most `VISIT_CAP`. When none fits, 0.5 and 1 mm,
  then doubling, so no page is refused.
- **`VISIT_CAP`** is a constant, never a runtime clock: the visits the reference build sweeps in
  1,500 ms of thread CPU time, measured in this PR, less 20 %, recorded in its doc comment.
- **Examples:** 100 × 100 mm gives 0.05 mm (4 million cells); a 200 × 150 mm stock gives 0.05 mm
  (12 million); 300 × 300 mm without a stock gives 0.1 mm (9 million; 0.05 mm would be 36 million),
  if the visit cap allows each.
- **Changes:** `MAX_CELLS` goes from 4 to 16 million and `BASE_CELL_MM` gives way to the rule. A
  stock move or a job change rebuilds the map time-sliced (CN45), after the step, not per drag frame.

**PV5. Storage and memory: f32, cap 16 million cells confirmed.**
- **f16 is rejected.** Its step is about 0.031 mm at 32 to 64 mm depth, which breaks CN47's "every
  vertex reads one cell's height exactly" and criterion 107's tolerance.
- **Per grid:** 64 MB in core. Worst case is two grids (PV2) plus the checkpoint copies, capped at
  128 MB as CN45 says: about 256 MB.
- **Atlas:** R32F, in layers of 2048 × 2048 cells (`atlas_layers`, 4 layers for 16 million cells,
  64 MB), on the panel's device only.
- **The PR reports** peak wasm memory and atlas bytes on the reference inputs (reported, not a gate).

**PV6. Label projection** (criterion 7). The anchor is the label corner of 5mrn ST6 at Z = 0.
`orbit_view.rs` gains `project(point) -> Option<px>` with the same `f64` matrices the GPU gets as
`f32`; each frame the session hands the label's text and pixel point to the frontend overlay. The
"behind the board" fallback cannot apply (the camera stays above Z = 0, the stock's top is at
Z = 0, so no top corner is ever hidden); an anchor outside the panel hides the label.

**PV7. Budgets** (criteria 11, 16), thread CPU time with `cpu_time_of`
(`curvyo-editor-wasm/tests/cpu_time`, `CURVYO_BUDGET_FACTOR`), never wall time. Tests of 10 s or
more run under `--profile nightly`.
- **Confirmed:** orbit or zoom 16 ms per frame (CPU side), Play frame tile rebuild and draw 16 ms,
  opening 300 ms, scrub 50 ms, golden 300 ms, 1,000 Profile items 1,500 ms. The build holds by
  construction (the rule caps visits). Opening is tested natively as level choice and atlas
  preparation; device creation and shader compile are measured in the browser and reported.
- **Scrub** is not safe by construction: CN45's 128 MB of copies was sized for a 5.8 MB map and
  holds about two 64 MB maps, so a big job doubles the spacing. The cap stays; a full-face Pocket
  on the 200 × 150 stock at 0.05 mm joins the reference inputs and its scrub time is reported.
- **Play frame, 8 ms of sweep:** when a frame's moves need more, the play clock waits for the map,
  so marker, time and map still agree (criterion 112) and Play runs slower on a heavy fine map
  (Frage 24 [w0sd], default A).
- **2D map:** it builds its runs from the cells at a power-of-2 stride, so a drawn cell is at least
  1 device pixel. A held tile is rebuilt only when the stride changes, and the readout reads the
  fine map.
- **The PR reports**, per reference input (golden, 1,000 Profile items, a 100 × 100 area, a
  200 × 150 stock, a 300 × 300 area): the chosen cell, cells and visits, the thread CPU time of
  each budget, core and atlas bytes, drawn triangles. If the finest cell on 300 × 300 is coarser
  than 0.15 mm, Frage 23 is open (default A).

**PV8. Delete in the same PR** (with the spec's Removed list): the play bar's 3D toggle, the canvas
3D state and its swap in `gpu.rs` and the session, the leave-3D-on-tool-press path, the toggle tests.

## Findings for the PO

1. **Criterion 6:** the test is on the wall index generation and edge pairing (PV3), not on a CPU
   mesh. A wall that follows the cuts is a strip of cell-spaced quads, so "4 side quads" reads as
   "4 walls". "Every edge shared by two faces" excludes the walls' bottom loops on purpose (no
   bottom face is drawn); the test checks those loops are closed.
2. **Criterion 7:** drop the "behind the board" fallback; it cannot occur (PV6). Off-panel hides the
   label.
3. **Criterion 16:** "they hold in cells per second" is the wrong model. Sweep cost is visits, which
   grow about 25-fold at 0.05 mm for the same job whatever the area. Read it as: the rule (PV4) picks
   the cell that keeps the build within 1,500 ms. Play may run slower on a fine map (PV7).
4. **Criterion 15:** the 2-million-triangle bound (CN47) coarsens the calmest tiles first. At a fine
   cell it reaches busy tiles too, so the 3D gain shows where the budget leaves full detail and when zoomed in; the 2D map and the
   readouts always use the full cell.

## Question for the customer (for the spec)

Frage 24 [w0sd] (CNC-PLAY-FINE): Play on a fine map
- A: Keep the finest cell; on heavy moves Play runs slower than its speed (the map never lags the tool).
- B: Pick a coarser cell whenever Play could not keep its speed.
- Recommendation: A (the build already holds its budget; only Play slows, and only on heavy moves). Default if unanswered: A.
