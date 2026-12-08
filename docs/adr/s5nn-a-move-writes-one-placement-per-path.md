# ADR s5nn: A move writes one placement per path

**Status:** Accepted by the customer 2026-12-07 via Frage gpsz (answer A); Frage 3arh (SHARED-MOVE)
answered B by the customer 2026-12-08 (a move in a shared document writes the anchors, as built); Frage 4v4r
(UNDO-MOVE) answered A the same day (undoing a move takes along nodes edited after it; accepted). Built on branch
`story/placement-and-cnc-materials`, format 105; Align and Distribute reach the placement through
`transform_objects` (a pure translation is detected there, Proposal); the undo and redo budgets
are not met (`docs/guides/editor-performance.md`, "Moving with one placement per path").

Relation to earlier ADRs:

- Builds on [ADR 0002](0002-document-model-units-and-svg-round-trip.md) §5 (the derived read
  model) and [ADR 0009](0009-concurrent-editing-semantics.md) §3 (one LWW register per anchor
  field).
- Generalises the Spiro placement of [ADR 0053](0053-editable-curves-and-width-profiles.md) to
  every path. Its sync caveat for older peers applies here as well.

## Context

**Measured cost.** `docs/guides/editor-performance.md` ("Selecting texts and grouping them")
measures the drop of a move of 500 objects (49 980 nodes) at 226 ms of thread CPU time. About
137 ms is the write and 44 ms is the re-decode of the moved paths.

**Why the write is O(anchors).** `Document::translate_objects` (`curvyo-document-core/src/objects.rs`)
calls `translate_meta`. For a Bézier or B-spline path that is `translate_path_meta`, which rewrites
the `point` register of every anchor of every outline, about 2.4 µs per anchor.

**Why the moved paths are decoded again.** `PathReadCache` (`path_read_cache.rs`, `unchanged_since`
and `owner_of`) drops a leaf when any container under it was written, its meta map included.

**The history grows with every move.** Every move adds one operation per anchor to the oplog for
good, and that history is saved and synced.

### Where each kind keeps its geometry today

Every kind except plain paths already moves in O(1):

| Kind | Stored | A move writes |
|---|---|---|
| Path, Bézier or B-spline (`path_codec.rs`) | `anchors` movable list; each anchor map holds `point` (absolute mm) and `handle_in` and `handle_out` (relative) | every `point` (`translate_path_meta`) |
| Path, Spiro (`spiro_transform.rs`) | local controls plus atomic `spiro_transform`, a 6-entry `Affine` local to document | one register (`translate_meta` composes) |
| Primitive (`shape_codec.rs`) | frame register (`rect_bounds`, `ellipse_frame`, `star_frame`) and `rotation` | the frame (`translate_primitive_meta`) |
| Text (`text_codec.rs`) | `text_placement` `Affine` | one register (`translate_text_meta`) |
| Image (`image_codec.rs`) | `image_placement` `Affine` | one register (`translate_image_meta`) |
| Sketch, generated (`sketch_codec::map_placement`, `generated_frame`) | `Affine` | one register |
| Clone (`clone_codec.rs`) | `matrix` and `origin` | the matrix (`moved_clone_matrices`) |
| Group (`groups.rs`) | no geometry and no transform | its leaves are moved |

`rotation` on paths is orientation only and never rebuilds geometry (`document.rs`, the
`rotation` doc comment of the JSON export).

**The transform to reuse.** The Spiro placement already does what this ADR needs, so this ADR
reuses it instead of adding a second transform:

- `PathSnapshot::mapped` (`path_transform.rs`) composes into it.
- `translate_meta` composes a move into it in O(1).
- Node editing already works through it: `session/node.rs:22` and `node_tool.rs:871/905`.

### Options

**A. One translation per path in the existing placement register (chosen).**

- A move composes a translation into the `spiro_transform` register of any path kind. Anchors are
  stored in local coordinates.
- Rotate, scale, skew and mirror keep baking into the anchors, as they do today, but into local
  coordinates.
- Cost: one register write per moved path. All anchor readers and writers convert between page
  and local coordinates; the conversion is a subtraction, and handles do not change.
- Merge:
  - A concurrent move and node edit compose, because the move writes the placement and the edit
    writes a local anchor.
  - A concurrent move and rotate compose as well: the rotate writes local anchors and leaves the
    placement alone.
  - Two concurrent moves: last writer wins, as today.
- Today a move and a node edit meet in the same `point` registers. The node either loses its edit
  or stays behind while the rest of the path moves. Fixing this is the real gain of the option,
  beyond speed.

**B. A full affine per path (rotate, scale and skew compose too).**

- Rotate and scale would be O(1) as well.
- Rejected, for five reasons:
  - Stroke width, dash and width points under a non-uniform scale need new rules (`StrokeScaling`,
    ADR 0053 "transforms must preserve visible geometry").
  - A singular scale would bring in the refusal that Spiro has (`objects.rs` around line 236,
    `inverse_representable`), which Bézier paths do not have today. That changes accepted
    behaviour.
  - Repeated rotations would drift the matrix.
  - `rotation` would duplicate the angle.
  - A concurrent rotate and move would collide in one atomic register, so one of them would be
    lost.
- Moves are the frequent gesture: drag, nudge, numeric position, Align and Distribute, page moves.
- If rotate or scale ever needs O(1), that is a new ADR and a new format.

**C. A transform on groups.**

- Rejected:
  - A loose selection gains nothing.
  - Every reader would compose parent chains: the walk in `read_nodes`, clip groups (ADR 0109),
    clones of groups (ADR 0045) and the exporters.
  - Ungroup would have to bake, which races with a concurrent move (see Decision 4).

**D. Keep absolute anchors and batch the writes.**

- One LWW register per anchor is already the minimum. Packing an outline into one register would
  break the per-anchor merge of ADR 0009 §3.
- Patching the cache from the known offset would only remove the re-decode. The write and the
  history growth would stay O(anchors), and so would the merge hazard. Rejected.

**E. Store the offset as additive counters (`LoroCounter`).**

- Two concurrent moves would add up. Spec 0176 criterion 13 wants one of the two moves to win.
  Rejected.

## Decision

1. **Storage.**
   - Every path may hold the existing atomic register `spiro_transform` (stored key unchanged:
     renaming a stored key is a migration for nothing, as with `OBJECTS_TREE` = `"paths"` in
     `document.rs`).
   - The register maps local anchor coordinates to the document.
   - On a Bézier or B-spline path it holds a pure translation: the linear part equals the
     identity within `PLACEMENT_LINEAR_TOLERANCE = 1e-12`.
   - A Spiro path keeps the full affine of ADR 0053.
   - An absent register is the identity.
   - On the Rust side, the module `spiro_transform` becomes `path_placement`.
   - The read accepts the key on any curve kind. Today `spiro_transform::read` reports it as damage
     on a non-Spiro path.
   - Damage, refused at open: a value that is not 6 finite numbers within `MATRIX_ENTRY_LIMIT`, or
     a linear part on a Bézier or B-spline path that is not the identity.
2. **Coordinates are flattened at decode.**
   - `path_codec::read_path_snapshot` returns a Bézier or B-spline path in page coordinates and
     with `spiro_transform: None`. The three callers (`paths.rs:162`, `shapes.rs:602`,
     `object_read.rs:146`) and everything after them see what they see today.
   - Nothing changes for bounds, snapping, hit testing, selection, clones (`clone_read.rs`), texts
     on carriers, booleans, offsetting, the artwork cache and its move shift, the exporters (SVG,
     G-code, DXF, laser and cutter jobs) and the `document.json` export (`document.rs:1752/1867`).
   - A Spiro snapshot stays local, as today.
   - Importers (SVG, lbrn2, DXF) create paths without the register, so their goldens do not change.
3. **Every writer writes local coordinates, and only a move writes the placement.**
   - A `pub(crate)` newtype `LocalPoint` (mm, local frame) is the only type the anchor `point`
     codec reads and writes. `PathPlacement::to_local` and `PathPlacement::to_page` convert.
     Handles stay `Vec2`, because a translation leaves them unchanged.
   - The compiler then finds every raw reader and writer. Known today: `paths.rs` (209, 217, 280,
     290, 471), `paths/anchor_edits.rs`, `paths/outlines.rs`, `path_extend.rs`, `path_stretch.rs`,
     `path_topology.rs`, `path_rewrite.rs`, `replace.rs`, `offset_write.rs`, `subpath_codec.rs`,
     `shapes.rs`, `generated_commands.rs`, `clone_write.rs`, `objects.rs` (`rotate_object`
     around line 634) and `transform_objects.rs` (367, 482, 682).
   - `translate_meta` composes the translation into the placement for every path kind, so
     `translate_path_meta` goes. `transform_objects` keeps writing only the anchors that differ,
     compared in local coordinates.
4. **Never baked on a shared path.** No command resets a Bézier or B-spline placement to the
   identity while it rewrites anchors. If peer A moves (writes T + d) while peer B bakes (anchors
   with T, register reset to the identity), the LWW merge either moves the path by T twice or loses
   the move.
   - Commands that keep the node write local anchors under the unchanged placement: node edits,
     Simplify, Stretch, Offset in place, and rotate, scale, skew and mirror (local result =
     P⁻¹·M·P applied to the local anchors).
   - Commands that create new nodes write them with no register: Boolean, Weld results, Stroke to
     path into a new node, Object to path, imports.
   - A copy keeps the register (`copy_map`).
   - The two existing deletions of the key still bake the full affine, but for Spiro sources only:
     Spiro to another curve kind (`curve_kind.rs:217`) and Stroke to path (`stroke_to_path_write.rs:153`).
     Spiro edits are refused in shared documents, so these deletions cannot race. For a Bézier
     source they keep the translation.
5. **Merge rule (ADR 0009, refined).**
   - The placement is one LWW register. Two concurrent moves end in one of them, never a blend.
   - A move composes with a concurrent node edit, anchor insert or delete, rotate or style change.
6. **Format.**
   - `format_version` goes to the next free number at merge (105 on today's `main`).
   - Old files open unchanged: no register means the identity. Nothing is written on open and
     there is no bake.
   - The first placement write on a Bézier or B-spline path raises the root `format_version` in a
     reserved `commit_migration` before the edit. `ensure_spiro_format` becomes
     `ensure_current_format`; it already does this for Spiro.
   - Older builds:
     - They refuse a 105 file by version (`container.rs:187`).
     - Since format 42 (2026-11-11) they also refuse such sync updates as `SyncError::Malformed`
       (`history/updates.rs`, `check_on_trial`: the root version, and `validate_path_tree`
       rejects the key on a non-Spiro path).
     - Builds before 42 would ignore the key, as ADR 0053 states for Spiro.
   - Goldens in `curvyo-document-core/tests/fixtures/`: `path_placement_v105.curvyo` (a moved
     path and a moved compound path) and `path_placement_damaged_v105.curvyo` (a linear part on a
     Bézier path).
7. **Shared documents (Frage 3arh, SHARED-MOVE).**
   - A (recommended): a move writes the placement in shared documents too. Peers on builds 42 to
     104 stop receiving updates until they update.
   - B (**answered, customer 2026-12-08**): while `extended_edits_blocked()`, a move writes local anchors as today. It still
     works under an existing placement. Sharing gets no merge gain until a peer-capability
     protocol exists.
8. **Read cache.**
   - When the only container a commit wrote under a path leaf is its meta map, `PathReadCache`
     keeps the decoded local anchors and re-reads the meta registers.
   - Placement is applied on the way out, so the cache holds local anchors.
   - Any write to an anchor list, an anchor map, an extra outline or the width profile decodes
     that path afresh.
9. **Budgets.**
   - Thread CPU time, release, `curvyo-editor-wasm/tests/selection_text_cpu_time.rs` (the
     nightly budget binary), the document of Frage PERF-PROJECT.
   - These are the numbers of spec 0176 criteria 8 to 10, adopted as **(Proposal)** until
     commit 3 measures them. They are never loosened silently.

   | Case | Budget | Today |
   |---|---|---|
   | Drop of a drag, all 500 (`DROP_ALL_BUDGET_MS`) | 50 ms | 226 ms |
   | Drop of a drag, 124 objects | 15 ms | 51 ms |
   | Drop of a drag, 1 object | 2 ms | not measured |
   | Undo of the 500-object move | 50 ms | not measured |
   | Redo of the 500-object move | 50 ms | not measured |

   Two deterministic guards go with the budgets:
   - A move commit writes exactly one operation per moved path, independent of the anchor count
     (the `ops` helper of `transform_objects.rs` tests).
   - 100 moves then 100 undos return every anchor within 1e-9 mm.

## Slice plan

Commits 1 to 3 are invisible; commit 4 carries the measurement. All of them go on one branch and
one PR.

1. **`refactor(curvyo-document-core)`.** Add `LocalPoint` and `path_placement` (the rename), and
   route every anchor reader and writer of Decision 3 through them. Placements stay the identity
   for Bézier paths, so there is no format change and no change of behaviour. The gate stays
   green.
2. **`feat(curvyo-document-core)`.** Format 105:
   - the read, validation and flattening of Decisions 1 and 2;
   - `translate_meta` composes for every path kind;
   - the lazy root bump;
   - Decision 7 as answered.

   Tests:
   - the two goldens;
   - a 104 file opens with nothing written;
   - SVG, G-code and DXF export of a moved document is byte-equal before and after the change;
   - `document.json` is unchanged;
   - merges: move plus node drag, move plus anchor insert, move plus rotate, move plus move (one
     wins);
   - the op-count guard.
3. **`perf(curvyo-document-core, curvyo-editor-wasm)`.**
   - Decision 8.
   - The stale-source check of the release (`Session::transform_selection_objects`,
     `session/width_outlines.rs`) stops decoding through `Document::object`. Otherwise its about
     37 ms for 500 objects alone breaks the 50 ms budget.
4. **`test(curvyo-editor-wasm)`.**
   - The budgets of Decision 9 are asserted, and `DROP_ALL_BUDGET_MS` drops from 294 to 50.
   - The measured numbers go into `docs/guides/editor-performance.md` and the spec findings.
   - Spec 0176 gets `Status: Done (PR #n)`.

## Consequences

**What it buys:**
- A move costs one register per path.
- Undo of a move writes one register per path.
- The history no longer grows by one operation per anchor per move.
- A concurrent move and node edit merge correctly for the first time.

**What it costs:**
- Every raw anchor access must go through `LocalPoint`. The newtype turns a missed conversion
  into a compile error, not a silent offset.
- A stored path is no longer readable as absolute anchors without its placement. External tools
  that read `.curvyo` Loro data directly would need the rule; `document.json` stays absolute.
- Rotate, scale and skew stay O(anchors).

**Not verified from the code:**
- The budgets. Nothing was run; the numbers above are estimates from the guide's per-anchor costs.
- The undo cost. `history/restore_plan.rs` reads each touched node deeply at two versions
  (`node_value::read_map`), so undo may stay O(anchors) in reads even though it writes O(1). The
  50 ms undo budget is at risk until it is measured.
- Whether Align, Distribute and numeric position all reach `translate_meta`. Nudge and drag do,
  through `commit_move` (`curvyo-ui-core/src/transform_commit.rs`). For the others,
  `align_commit.rs` plans translations, but its write path was not traced.
- How an older peer shows the `SyncError::Malformed` refusal to its user.
- Whether builds before format 42 are still in use anywhere.

**Conflict with spec 0176 criterion 11.** Its "the object ends with an identity transform" must
read "the result is written in the path's local frame and the placement stays" (Decision 4).
