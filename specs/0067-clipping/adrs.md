# ADRs for Clipping (`0067`)

Architect, 2026-11-30, amended the same day for the customer's answers (Fragen 522 A, 523 A,
524 A, 525 B, 526 B). Covers every criterion of `specification.md` (three slices, text clips in
slice 1). **One new ADR ([0109](../../docs/adr/0109-clip-groups-in-the-document-and-their-outputs.md);
§1 accepted by the customer, §2 to §10 Proposed), no new crate, no new dependency, no trait.**
Everything below is a **(Proposal)** unless it quotes an ADR, a criterion or a customer answer.

## Customer answers recorded

- **2026-11-30, Frage 522 (CLIP-KIND) A:** a clip is a group that names its clip child (ADR 0109
  §1, accepted; the Fragen were numbered 486 to 490 in the first draft).
- **Frage 523 (CLIP-OUTPUT) A:** an image in a non-Image operation is its frame rectangle cut by
  the clip (ADR 0109 §6).
- **Frage 524 (CLIP-SVG) A:** slice 3 is in scope (ADR 0109 §9).
- **Frage 525 (CLIP-EXPORT) B:** the SVG export writes clipped vectors with `clip-path` and
  `clipPath` too; machine outputs keep real geometry (ADR 0109 §7, §8).
- **2026-12-05, Frage 527 (CLIP-STROKE) A:** a clip group clips paths, then the stroke is drawn
  around the clipped geometry; the canvas and the SVG export follow the laser job (ADR 0109 §4,
  §8; narrows Frage 525 B to pictures, gradients and patterns).
- **Frage 526 (CLIP-TEXT) B:** a live text may be the clip, in slice 1 (ADR 0109 §1, §3, §5, §10).
- **2026-11-30, one PR:** all three slices ship in one PR, so one `format_version` bump (K2,
  ADR 0109 §2 amended).

## ADRs this feature depends on or amends

- [ADR 0109](../../docs/adr/0109-clip-groups-in-the-document-and-their-outputs.md): the whole
  design. §1 stored shape, §2 `format_version`, §3 clip region and chain (text clips), §4 canvas
  stencil, §5 hit test and box, §6 kernel module, §7 laser job, §8 SVG export, §9 SVG import,
  §10 budgets.
- [ADR 0002](../../docs/adr/0002-document-model-units-and-svg-round-trip.md) §5, §9, §11 and
  `0023` adrs "stored shape of a group": a clip group is a group plus one register.
- [ADR 0003](../../docs/adr/0003-geometry-kernel-booleans-offsetting-vcarving.md) §3 and `0016`:
  the Intersection kernel at 0.01 mm is the clip of closed content and the oracle of criteria 3a
  and 18.
- [ADR 0009](../../docs/adr/0009-concurrent-editing-semantics.md),
  [ADR 0015](../../docs/adr/0015-node-references-and-ancestor-resolved-state.md) §4: damage and
  residue of the `clip` register.
- [ADR 0014](../../docs/adr/0014-history-undo-and-branches.md) §7, §11: Set clip and Release clip
  are one commit each; undo restores tree places and registers (criteria 2, 5 byte for byte); text
  edits of a text clip are the text's own steps (criterion 3b).
- ADR 0020 (text engine) and `0074`, `0076`, `0080`: a text clip's outline is the session's
  derived layout, never stored; a single-line face has no area (empty region, criterion 3c).
- [ADR 0030](../../docs/adr/0030-stored-tiling-nodes.md): precedent for a group with a register.
- [ADR 0045](../../docs/adr/0045-clones-of-groups-texts-images-and-movable-placed-pages.md) and
  `0049`: the clone-picture read carries the clip chain (placed laser content, tiling instances);
  a clip group is not offered Linked clone (criterion 16); copies remap the id with the clone map.
- [ADR 0017](../../docs/adr/0017-image-nodes-and-embedded-assets.md): the asset and the working
  image are never touched by a clip (criterion 24).
- [ADR 0064](../../docs/adr/0064-laser-job-builder-and-output-writers.md) §1: **amended** by
  ADR 0109 §7 (`LeafInput` gains the clip area).
- [ADR 0068](../../docs/adr/0068-raster-dot-values-and-dithering.md) §2 and
  [ADR 0069](../../docs/adr/0069-raster-rows-output-and-settings.md): **amended** by ADR 0109 §7
  (mask after dither on the unclipped grid).
- [ADR 0018](../../docs/adr/0018-svg-import-crate-parser-and-limits.md) and `0024` adrs CLIP A:
  **amended** by ADR 0109 §8 (writer) and §9 (reader) in the slice-1 and slice-3 PRs; no new limit.
- [ADR 0011](../../docs/adr/0011-workspace-and-crate-layout.md) §3: no new dependency edge;
  render-core still depends on document-core only.

## Feature-local decisions

- **K1 (2026-11-30): crates per slice.**
  Slice 1: `curvyo-document-core` (`clip_group` codec and chain read, `clip_commands` with
  `set_clip`/`release_clip`, Ungroup releases, deleting the clip strips the register, copy-path
  remap, `CURRENT_FORMAT_VERSION`), `curvyo-geometry-core` (new `clip_region`),
  `curvyo-render-core` (clip spans, glyph clips), `curvyo-ui-core` (hit test, `clip_visible` for the box
  of K9, marquee, Select bar, refusals of criteria 3, 3c, 17, `svg_export` with `clipPath`),
  `curvyo-svg-core` (writer: `clipPath` and `clip-path`), `curvyo-laser-core` (`LeafInput` clip,
  per-leaf clip), `curvyo-editor-wasm` (stencil pass and depth format, the visible-box cache of K9 reused by
  outline comparison, no subtree revision (ADR 0109 §5 amended), text clips laid out before a
  job), frontend.
  Slice 2: `curvyo-laser-core` (dot mask), `curvyo-render-core`/`curvyo-editor-wasm` (quads and
  gradient spans under the stencil), `curvyo-ui-core` (images in the export, Trace of a clipped
  image), document-core (lift criterion 4's refusal, version).
  Slice 3: `curvyo-svg-core` reader, `curvyo-ui-core` importer.
- **K2: `format_version` (amended 2026-11-30, confirms the plan's Proposal).** All three slices
  ship in one PR (customer, 2026-11-30), so slices 1 and 2 share **one** bump and slice 3 takes
  none (ADR 0109 §2). The number is the next free one at the rebase onto main: 101 (main's
  machine families took 76 to 100; renumbered from 87 and 96 at the rebases of 2026-12-01 and 2026-12-05). Goldens, all
  `_v101`: `clip_group_v101.curvyo` (a shape clip, a text clip,
  nested, a clipped picture), `clip_group_damaged_v101.curvyo` (`clip` on a leaf, a non-string
  value; residue: dangling id, a grandchild's id, an image as clip, clip on a layer), and criterion
  35's fixtures under the same `<N>`.
- **K3: fill rule.** The clip's region is its nonzero fill area, the document's only rule;
  even-odd enters only through slice 3's `clip-rule`, which the importer rewinds (ADR 0109 §9).
- **K4: Trace of a clipped image (criterion 33).** Trace runs on the whole picture and its result
  is intersected with the clip area by `clip_region`; the pixels are not masked.
- **K5: hit area.** A click hits a clip group only on visible content (ADR 0109 §5); whether the
  empty inside of the clip also hits is the UX notes' call and needs no model change.
- **K6: SVG round trip.** Export writes the clip group as `<g clip-path>` around its picture content (vector content is clipped geometry since Frage 527 A) and
  import turns a `<g clip-path>` into the clip group itself, so export then import gives the same
  structure, the clip as a path (a text clip as its outlines). Criterion 36 reads "the content is
  the element as it imported before"; for a `<g>` that would add a group inside the clip group:
  the product owner should word criterion 36 for `<g>` as ADR 0109 §9 does.
- **K8: Object to path on a text clip (UX notes).** `curvyo-document-core::text_paths` writes one
  compound path (not `0074`'s group of letters) when the text is its parent's clip, as a new node
  at the text's place; the same commit rewrites the parent's `clip` register to the new id, so
  the group stays a clip group with the same visible region (ADR 0109 §1). Test: convert the
  "CURVYO" clip, then the clip child is one compound path, the register names it, the visible
  region is unchanged within 0.01 mm, and one Undo restores the text and the old id.
- **K9 (2026-11-30): criterion 9's box, plan stages A1 and A2.** Design in ADR 0109 §5 (amended):
  the box changes, never the objects; `curvyo-ui-core::clip_visible::GroupVisible` computes each
  leaf's `LeafBox` once on demand, the session caches it per clip group and reuses it across
  unchanged or translated outlines, `ClipMask::counted_box` hands it out. Criterion 9 stays as
  accepted; nothing is cut. Four commits on `story/clipping`, each with its tests:
  1. `clip_visible` (`GroupVisible`, `LeafBox`, `reuse`), `ClipMask::add_group` with the entry,
     `ClipMask::counted_box`, `Units::clip_mask()`, the session cache in `session/clips.rs`
     (no consumer yet). Tests: boxes of a circle clip over a rectangle against the Intersection's
     box within 0.01 mm; 22c clip box; nested chain; `reuse` keeps, translates, recomputes.
  2. Select box, handles, typed values, group drag start box (`group_box.rs`,
     `select_tool/group_handles.rs`, `group_entry.rs`, `entry.rs`, `press.rs`, `group_drag.rs`,
     `move_drag.rs`; session `group_view.rs`), align, distribute, grid arrange
     (`align_commit.rs`, `grid_arrange.rs`, session `align.rs`), Fit page (session
     `pages.rs::page_fit_bounds`). Tests: the box of a clip group; a corner-handle scale and a
     rotate keep the hidden content whole (Release clip afterwards shows it mapped, not cut);
     align left lines up visible edges.
  3. Snapping box targets and page ownership (`snapping/targets.rs`, `snapping/collection.rs`,
     `page_membership.rs`; session `snapping.rs`, `pages.rs`, with the mask of the root for
     ownership). Tests: a snap to a visible edge; a clip group whose content reaches into the next
     page stays with the page of its visible centre and its clip leaf moves with it.
  4. Marquee (`marquee.rs`, through `Units`) and lasso (`select_tool/gesture.rs`, samples
     filtered by `ClipMask::shows`). Tests: Contain takes a group whose hidden part leaves the
     rectangle; Touch and lasso across only the hidden part take nothing.
  Budgets: ADR 0109 §10 (first box 500 ms; nudge within `0050`'s move budget, no kernel).
- **K7: tests the plan must name.** Criterion 18's ten fixtures plus one clip group placed on a
  laser page through `0100`; criterion 3a's "CURVYO" fixture and a text clip edited to empty and to
  a single-line face (empty region, nothing burned); criterion 27's golden dot map with a ring clip
  and an Interval that does not divide the frame; criterion 21's export re-imported by slice 3; a
  merge test where two peers reorder the clip group's children (the clip stays the named child).

## Architect review 2026-11-30 (`story/clipping` at 5d151fbda)

Verdict: **CHANGES REQUESTED** (one likely output bug, the rest before the PR text is final).
Read-only review; nothing was built or run.

- **R1 (likely bug, §1/§3 of ADR 0109): Tiling of a clip group.** `tiling_commands::flattened`
  makes the source's leaves the members, so the clip leaf becomes a drawn member and the content
  is unclipped in every instance and output. ADR 0109 §1 ("tiling copies" remap) and §3 ("tiling
  instances are clipped") are not true of the build. Fix (Proposal): Tiling refuses a selection
  holding a clip group with criterion 17's notice; one test. Same sweep for the other
  leaf-flattening commands (pattern fill source, `replace_group`, fixture `into_slot`).
- **R2: criterion 27's golden tests a different masker than the job.** `raster_dot_map_clipped`
  masks dot by dot with `area_contains`; the job uses `mask_sweeps`/`spans_on_line`. Add one test
  that the job's masked sweeps equal the golden map, or derive the golden from `mask_sweeps`.
- **R3: point-in-area lives in laser-core** (`job_raster_clip::area_contains`, `spans_on_line`,
  pub, `area_contains` used only by tests) beside ui-core's `contains_point_in_outlines`; one
  `ClipArea::contains` in geometry-core. One clip tolerance constant, not two
  (`laser-core::CLIP_TOLERANCE`, `ui-core::CLIP_REGION_TOLERANCE`). `ClipArea::from_outlines`'s
  doc says it snaps to the grid; it does not.
- **R4: `DrawingRegisters::clip`** (the fourth bool behind `#[allow(struct_excessive_bools)]`) is
  group-only; it belongs on `DrawingNode::Group` beside `layer`, which removes the allow.
- **R5: sizes (§5), to be split or justified in the PR:** modules crossing 500 lines
  (`ui-core/svg_import.rs` 579, `editor-wasm/session/output/input.rs` 534) and new or grown
  functions over 60 (`svg-core/write.rs::defs` 72, `svg-core/reader.rs` 74, `layer_rows::row` 73,
  `marquee` 66, `gpu.rs::record_draws` 65).
- **R6: `format_version` 87** collides with `machine-families-2` (76 to 87); renumber at rebase
  as ADR 0109 §2 says (done 2026-12-01: 96, 2026-12-05: 101). The `CURRENT_FORMAT_VERSION` paragraph's "76 to 86 are held" is wrong (87)
  and `clip_group_format_tests.rs`'s module doc omits the clipped picture the golden holds.
- Notes: the tester-owned count changes (`Imported(8)` to `(9)`, `leaves` 8 to 9) follow
  criterion 43 and `0024`'s amended criterion 102: legitimate. The stencil pass is sound (Equal
  compare makes overlapping glyph triangles count once; MSAA count is queried for the new depth
  format; 24-bit depth keeps `vertex_depths` apart); each clip group costs two draws and two
  pipeline switches, unmeasured for SVGs with a clipPath per element. K7's clip group placed on a
  laser page through `0100` has no test yet. No new crate, trait, dependency or `unsafe`; every
  new `unwrap` outside tests has an `// invariant:`.
