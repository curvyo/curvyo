# Plan for CNC stock on the canvas (slice 1)

Implementer, 2026-12-13. Slice 1 only (criteria 1 to 11); slice 2 (camera) is not built.
Branch `story/cnc-stock-on-canvas`. Decisions from `adrs.md` ST1 to ST7 and `ux-notes.md` S1 to
S10; own choices are marked **(Proposal)**.

## Affected crates/modules

- `curvyo-document-core`: `features.rs` (feature `cnc.stock_object` v1 `optional`, its `used`
  and key constant), `path_model.rs` (`NodeId` text form `<peer>:<counter>`, public, **(Proposal)**:
  cnc-core and the session must read the register's `node`), a public `migrate_format` entry
  point beside `commit_migration`.
- `curvyo-cnc-core`: `stock.rs` rewritten (the register `{node, thickness_mm?, into_bed_mm?}`,
  the stock region in work mm, its disc and move tests, depth limit, label and label anchor),
  new `stock_legacy.rs` (today's `Stock::read` of the old record, the migration's rectangle),
  `checks.rs` (`outside_stock` against the region), `height_map/grid.rs` (`with_stock` takes the
  region; a cell holds material when its centre is inside).
- `curvyo-render-core`: the board look along a free outline (fill by `fill_rings`, ink ring over
  its casing).
- `curvyo-ui-core`: `history_names.rs`, `step_scope.rs` (four new labels; the two old ones stay).
- `curvyo-editor-wasm`: `session/cnc/stock.rs` rewritten (resolving the stock per document
  version, board, label), new `session/cnc/stock_commands.rs` (Convert, Release, Edit thickness,
  Edit into the bed, the toggle's state, the Style block's view), new
  `session/cnc/stock_migration.rs` (the open-time migration), the leaf index (`operations/index.rs`:
  the stock is no item), picking (`context.rs`: outline only, hit last), Ctrl+A (`nudge.rs`), the
  drawing (the node's own look suppressed, the board under everything), snapping (old stock snap
  points removed), the Machine block (`cncStock` removed), wasm bindings (old two removed, new
  ones added), tests and goldens.
- `frontend`: Select bar Stock toggle (last group), Select tool context-menu item, Style tab Stock
  block, Layers row " · Stock", `StockBlock` / `editCncStock` / `CncStock` deleted.
- Docs: `docs/design-system.md` row "CNC stock", `docs/requirements.md` R-MFG-CNC-004 wording,
  `specs/0161-cnc-output/specification.md` revision line.

## Tasks

- [x] 1. cnc-core region: register read/write with damage (thickness out of range reads 10 mm,
  into the bed 0.3 mm), region from rings, `holds_disc`, move check with an edge grid, label
  anchor (fulfils AC 4, 5, 7, 10).
- [x] 2. cnc-core legacy reader and rectangle (fulfils AC 10).
- [x] 3. cnc-core checks and height map on the region (fulfils AC 4, 6).
- [x] 4. document-core feature, `NodeId` text form, migration entry point (fulfils AC 10).
- [x] 5. Session: resolve the stock (live, own item of the page, closed) per document version;
  depth limit, checks, map from it (fulfils AC 5, 6).
- [x] 6. Session commands: Convert (register, members removed, back of its layer out of any
  group, previous stock released, one step), Release, Edit thickness, Edit into the bed; the
  toggle's state (fulfils AC 1, 2, 3, 5, 8).
- [x] 7. Session canvas: no item of any operation, picked on its outline and last, Ctrl+A leaves
  it out, drawn as the board under everything, label at the anchor (fulfils AC 2, 4, 7).
- [x] 8. Migration of the old register at open, goldens `cnc_stock_object_v1.curvyo` and
  `cnc_stock_object_damaged_v1.curvyo`, the older-reading test (fulfils AC 10).
- [x] 9. Delete the Machines tab Stock block and its session, wasm and frontend code (fulfils
  AC 9).
- [x] 10. Frontend: toggle, context-menu item, Style Stock block, Layers suffix (fulfils AC 1, 5,
  8).
- [x] 11. Docs rows (Removed list).

## Tests (one focused test per criterion)

`c1_` to `c11_` in `curvyo-editor-wasm/src/session/cnc/stock_tests.rs` and
`curvyo-editor-wasm/tests/cnc_stock_object.rs`; region and legacy tests in cnc-core; the
`0161` slice 11 tests move onto the converted stock (`c131` budgets kept in
`family_effect_budgets.rs`).

## Validation

- Goldens: the two new feature goldens, `cnc_page_v100.curvyo` kept as the migration input.
- Criterion 6/11: every earlier CNC golden exports the same G-code with a converted 200 x 150
  stock as without one.
- Gate per `CLAUDE.md` §7.

## Notes from the build

- Criterion 5's example: `into_bed_mm` is Depth less Thickness, so Depth 20 on Thickness 18
  reads "cuts 2.0 mm into the bed" (the criterion's "1.7" is Depth less Thickness less Into the
  bed); the formula of `0161` criterion 126 is kept, as criterion 6 asks. For the PO.
- **(Proposal)** The open-time migration leaves the project clean (as the format migrations of
  the open itself do): a migrated file is converted again at the next open until it is saved.
- **(Proposal)** The damaged thickness notice is the CNC view's notice slot (the page's notice
  line), shown while the value is damaged, not once per open.
- Not built: UX S4's "Bring to front, Send to back write no step for the stock" (the board is
  drawn first whatever its tree place, so only the extra step remains).

## Review fixes (2026-12-13)

- [x] Architect 4, 5: the migration propagates its register errors and removes the old record only
  after the stock object is written; beside a stock object it drops the old record; Convert and
  Release drop it too (tests `review5_*`).
- [x] Architect 6: an arc is checked by its chords' swept discs (`review6_*`, a notch between the
  poles); 9: the register keys of document-core and the session are one test.
- [x] UX U1 (criterion 4): a press inside the selected stock's box is no move; the objects under
  the pointer decide (`u1_*`). U4: the Operation group is absent with the stock alone selected.
  U5: the reorder keys write no step for the stock. U6: with others selected the Style tab is
  theirs only.
- [x] UX U9: reproduced. A played map restored stale checkpoint copies (the build never started a
  new stamp, so a tile cut again after a checkpoint was not copied again): a 3-pass 52 x 44 x 3 mm
  Pocket read 5.0 of 6.9 cm³ in the editor and 2.1 in a played core map, with rings left at the
  first pass's depth. A second path was the stock's own: a tile that starts off the board in part
  is stamped 1 already, so its cuts before the first checkpoint were not copied either (less with a
  stock than without). Fixed in `height_map/checkpoints.rs` and `build.rs` (a new stamp after the
  baseline and after each checkpoint); tests in core (a played end equals the build, also on a
  turned board and on a board's edge tiles) and in the session.
- U8, not reproduced: a replacing stock is the back row of its layer in the session, at the root
  and in the Initial Layer (`u8_*`); if the Layers panel shows otherwise it is the panel's row
  order, to be checked in the browser.
- **(Proposal)** Release then Convert again starts at the default Thickness (10 mm): Release
  removes the register and with it the typed Thickness; keeping it would need a register on the
  released object. Vetoable at the demo.
- Not done: the history row of a Convert on a primitive reads "1 path" (the history names the
  object kind from the step's shape list); not trivial, left for the history names.
