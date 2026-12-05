# Plan for Clipping, slice 1 (vector clip)

Slice 1 only: criteria 1 to 22d and 3a to 3e of `specification.md`. Slices 2 (pictures and shades)
and 3 (SVG clip paths) are not built here; criterion 4 refuses pictures and gradient fills with the
spec's sentence. Design: ADR 0109 (§1 accepted, §2 to §10 Proposed) and `adrs.md` K1 to K8. One
branch `story/clipping`, one PR (opened by the lead), 1 to 5 commits with scope = crate. No new
crate, no new dependency, no new trait.

`format_version`: **101** (main's machine families slices 2 to 11 took 76 to 100; this branch wrote 87 and 96
until its rebases onto main on 2026-12-01 and 2026-12-05).

## Affected crates/modules

| Crate | New or changed |
|---|---|
| `curvyo-document-core` | New `clip_group.rs` (the `clip` register: codec, open-file check, reads `clip_of`, `clip_chain`, `is_clip_leaf`, residue strip, copy remap, clip kept topmost) and `clip_commands.rs` (`set_clip`, `release_clip`, refusals). `group_tree::validate_tree` checks the register; `groups::remove_emptied_groups` strips a dangling register (deleting the clip makes a plain group); `objects::relink_copies` remaps it; `text_paths` writes one compound path for a text clip and rewrites the register (K8); `CURRENT_FORMAT_VERSION` 87 with its paragraph. Goldens `clip_group_v87.curvyo`, `clip_group_damaged_v87.curvyo`. |
| `curvyo-geometry-core` | New `clip_region.rs`: the clip area of a chain (intersection), closed content cut by it (Intersection), open content trimmed into open pieces (string clip). |
| `curvyo-laser-core` | `LeafInput` gains `clip` (the leaf's clip area in page mm, `None` unclipped); the job builder clips every leaf (outlines, stroke-burn loops, gradient outlines) before planning; a public helper for Cut-out items. |
| `curvyo-render-core` | `DrawList` gains clip spans (the clip's fill tessellation, its nesting depth and the artwork layers it bounds); artwork of a clip group's content is wrapped in its span; the clip leaf is never drawn as artwork. |
| `curvyo-ui-core` | Hit test only inside the chain (hidden part hits nothing), clip leaf not hit when not entered; Select bar availability and refusals of criteria 3, 3c, 4, 17; SVG export writes `<g clip-path>` and `<clipPath>`. |
| `curvyo-svg-core` | Writer: `clipPath` element in `<defs>` and the `clip-path` attribute on a group. |
| `curvyo-editor-wasm` | Session commands `set_clip_selection` / `release_clip_selection`, availability, Ungroup releases; job input carries each leaf's clip area (text clips from the session's layout); GPU stencil pass (`Depth24PlusStencil8`); wasm API; CPU-time budget test `tests/clip_cpu_time.rs`. |
| `frontend/` | Select bar "Clip" group after Guide (two own glyphs in `GroupGlyphs.tsx`), tooltips of UX 2.3, refusal notice, Ctrl+7 on desktop, Objects panel glyphs and default name, the Export SVG… tooltip line. |
| docs | `docs/design-system.md` rows of UX notes §10, `docs/requirements.md` R-EDIT-043, `README.md` format_version row. |

## Tasks (test first for core logic)

1. [x] document-core: register codec and open check, reads (`clip_of`, `clip_chain`,
   `is_clip_leaf`), residue rules; tests for damage refused and residue read as a plain group
   (AC 2, 3, 15; ADR 0109 §1).
2. [x] document-core: `set_clip` / `release_clip` commands, one commit each, refusals (not
   siblings, fewer than two, wrong top object, picture or shade in content, locked); undo and
   Set-then-Release byte for byte (AC 1, 2, 3, 4, 5, 13, 15).
3. [x] document-core: Ungroup releases, Group of a clip group, deleting the clip strips the
   register, deleting the last content deletes the group, copies remap the register (new objects
   below the clip: not built, see deviations), concurrent reorder keeps the named clip (AC 7, 11, 14, 16; K7 merge test).
4. [x] document-core: Object to path on a text clip makes one compound path and rewrites the
   register, one undo step (AC 3a; K8).
5. [x] document-core: `format_version` 101, goldens and their open tests (ADR 0109 §2; K2).
6. [x] geometry-core: `clip_region` (area of a chain, closed content, open content), tests with
   the Intersection as oracle; rectangle/circle, ring, star, compound with holes, nested of AC 18 (clone, text and
   rotated fixtures not yet) and the open-path cases of AC 19; empty
   region (AC 8, 15, 18, 19, 20, 3d).
7. [x] laser-core: `LeafInput::clip`, clipping in the job builder for Cut, Score, Engrave, Burns;
   Cut-out helper; tests (AC 18, 19, 20, 3d).
8. [x] render-core: clip spans in the draw list, the clip leaf not drawn, content wrapped, nested
   depths; tests on the list (AC 6, 8, 10, 15, 20, 22c).
9. [x] ui-core: hit test and marquee inside the chain, clip availability and refusal texts, the
   Boolean/Path/Offset refusal hint for a clip group (AC 3, 3c, 4, 9, 17, 22b).
10. [x] svg-core + ui-core: `clipPath` writer and export of clip groups, text clip as outlines;
    golden SVG in `tests/fixtures/` (AC 21, 3e).
11. [x] editor-wasm: session commands and availability, job input clip areas (text clips laid
    out), selection box of the visible region, GPU stencil pass, wasm API; CPU-time budgets of
    ADR 0109 §10 (AC 1, 2, 5, 7, 9, 10, 18, 22, 3b, 3d).
12. [x] frontend: Clip group in the Select bar, glyphs, tooltips, refusal notice, Ctrl+7, Objects
    panel row glyphs and names, Export SVG… tooltip line (AC 1, 3, 4, 12, 21, 22d).
13. [x] docs: design-system rows (UX §10), requirements, README format row; full gate.

## Validation

- Unit tests per module, test first; golden `.curvyo` files for the register (format 101) and a
  golden SVG export.
- Criterion 18's oracle: `curvyo-geometry-core::boolean` Intersection of the same two objects.
- CPU-time budgets (thread CPU time, `curvyo-editor-wasm/tests/clip_cpu_time.rs`): Set clip of a
  200-node clip over 5,000-node content 200 ms; visible region 500 ms.
- Not verifiable by the implementer: the GPU stencil pass and the frontend in a browser (the lead
  or the tester drives the browser; one agent per browser).

## Deviations and open points (Proposal unless noted)

- Criterion 9's box and the marquee and lasso by the visible part: built as K9 (Stage A1, A2
  below).
- Stage A closed: Cut-out items clipped and the clip leaf never output (a bug found here: the clip
  itself was burned), new objects and dropped rows land under the clip, clip row drag refused,
  Node-tool entered look, crumb word, eye tooltip line, `clip-<peer>-<counter>` ids, the CURVYO
  test with the included Source Sans 3 (Regular, the default face; no bold switch in the test
  harness), the rotated and clone fixtures of criterion 18. Open: A1, A2 above.

## Stage A: slice-1 gaps (coordinator, 2026-11-30)

- [x] A1. Box, align, snap, auto-layout from the visible region (criterion 9). Built as `adrs.md`
  K9 steps 1 to 3 (see "K9 build notes" below). The first analysis read: ui-core computes every box from the `ObjectSnapshot`s it is handed (the
  Select tool's box and handles, the transform commits that write geometry from those snapshots,
  align, snapping, auto-layout, about 20 call sites). Feeding them visible-region stand-ins would
  let a scale or rotate commit write the stand-in's outline into the content (destructive), so the
  box needs a bounds provider (leaf id to visible box, ADR 0109 §5's cache) threaded through those
  APIs: a public ui-core API change for the architect. The kernel pieces exist
  (`ui-core::clip::{visible_pieces, pieces_box}`).
- [x] A2. Marquee and lasso by the visible part (criterion 9), K9 step 4: needs the same bounds provider as
  A1 (the marquee tests boxes; the lasso samples outlines); a click, the hover cursor and the
  Alt-click cycle already go by the visible part.
- [x] A3. Cut-out items clipped (criterion 18).
- [x] A4. New objects drawn into an entered clip group are stored under the clip (criterion 11).
- [x] A5. Node tool on a selected clip group uses the entered look (UX P13); crumb word "Clip
  group" (UX 3.2); clip row drag refusal (P8) and the eye's tooltip line (UX 2.7).
- [x] A6. `clipPath` ids `clip-<peer>-<counter>` (ADR 0109 §8).
- [x] A7. Criterion 3a "CURVYO" with a real bold face; criterion 18 fixtures with a clone, a text
  and a rotated clip group.

## Slice 2: pictures and shades (criteria 23 to 35)

`format_version`: 101 since the rebase of 2026-12-05 (87 and 96 before; main took 76 to 100). Because the customer ships slices 1 to 3 in one PR, no build of slice 1
alone ever writes a file; slices 1 and 2 share **one** bump (Proposal, deviates from ADR 0109 §2's
two numbers, which assumed separate PRs): 101.

- [x] S2-1. document-core: lift criterion 4's refusal (criterion 23); Set clip/Release clip leave
  asset bytes and image registers unchanged (24, test); golden `clip_image_v<N>.curvyo` (35).
- [x] S2-2. render-core / editor-wasm: image quads and gradient spans inside a clip span are drawn
  under the stencil (24 to 26, 31; the image pipeline already tests the stencil).
- [x] S2-3. laser-core: Image operation keeps the unclipped dot grid and dither, then masks each
  row's stretches by the clip area's spans on the same scan line; empty rows dropped (27); golden
  dot map with a circle and a ring clip (`tests/fixtures/raster/`). Non-Image kinds: frame
  rectangle cut by the clip (28). Bed check reads the visible region's box (29).
- [x] S2-4. ui-core: SVG export of a clipped `<image>` inside the same `<g clip-path>` (30).
  Built later: the bed check reads the visible region (29, `job_gate_raster::bounding_points`;
  an empty visible region reaches nowhere); the picture's own kind group shows only for the
  entered picture (32: the kind groups already need every selected object of their kind, a
  clip group mixes the picture with its clip; test). Trace of a clipped picture (33, adrs K4):
  built after A1/A2 without cutting `plan_trace`'s regions: the worker already clips every
  layer by a mask before it writes or groups anything (`specs/0094`, vectrace `Mask`), so the
  clip area becomes that mask (see "Criterion 33 build notes").
- Masking budget (34): the dots are now taken span by span (no test per dot); release time in
  the report.

Slice-2 notes: the golden `clip_group_v101.curvyo` holds the clipped picture (one bump with slice
1, Proposal above); dot maps `ramp_clip_circle.txt`, `ramp_clip_ring.txt`; the dots are masked per
sweep by the clip area's spans on its scan line, on the unclipped grid and dither.
- [x] S2-5. Budget (34): draw list of a clipped 16 MP image, dots of a clipped 200 x 200 mm item.

## Slice 3: SVG clip paths (criteria 36 to 44)

No format bump (writes slice-1 registers).

- [x] S3-1. svg-core reader: resolve `clip-path="url(#id)"` on `g`, shapes and `image` to the
  clipPath's child outlines with every transform and `objectBoundingBox` applied (36, 37); a
  `<text>`, `<use>`, unsupported child, nested clip, missing or external id, empty clipPath or
  `display:none` child is ignored (39); layers, the root and `symbol` through `use` ignored (40);
  in `defs`/`symbol`/`pattern`/`marker`/`mask` not drawn (41).
- [x] S3-2. ui-core importer: the clip as one compound path (children rewound positive; even-odd
  `clip-rule` as EVENODD A, 38) written as Set clip writes it; a `<g>` with `clip-path` becomes the
  clip group itself (36, K6).
- [x] S3-3. Goldens: `clip_paths.svg` with its `.document.json`; `unsupported.svg` and
  `images.svg` updated (43); export-then-import round trip of criterion 21.
- [x] S3-4. Amend `specs/0024` criteria 13, 48, the out-of-scope list and CLIP A (44).

Slice-3 notes (Proposal): a clip's children are each rewound with their outer outlines positive,
so overlapping children read as their union and an `evenodd` child as its even-odd area; an
`objectBoundingBox` clip on a picture or a text (whose box is not known while reading) is ignored;
the clip group of a clipped leaf takes no name of its own (the leaf keeps its label). The
equality with a browser's rendering (criterion 36) is checked structurally, not against pixels.
`DrawingNode::Group` gains `clip` beside `layer` (moved off `DrawingRegisters` by review R4).

## K9 build notes (criterion 9, stages A1 and A2)

Four commits as `adrs.md` K9 lists them (Proposal where noted):

1. `curvyo-ui-core::clip_visible`: `GroupVisible` (inputs as read, boxes once on demand),
   `LeafBox`, `VisibleMember`, `reuse` (keep, translate, recompute); `ClipMask::add_group` takes
   the entry and `counted_box` hands it out; `Units::clip_mask()`; session cache
   `session/clips.rs::ClipBoxCache`, keyed by the read's leaves. The cache keeps each leaf's
   visible **pieces**, not only its box.
2. Group box, handles, typed entries (`open_entry_for_key`, group double-click), group drag and
   move drag start boxes, align, distribute, grid arrange, Fit page (`fit_document`,
   `fit_active_page`) and the registration marks' artwork box. `classify_press_with_artwork`,
   `GroupSelection::from_objects_with_artwork`, `SelectTool::group_of_with_artwork`,
   `group_handle_at_with_artwork`, `unit_boxes_with_artwork` gain the mask (plain variants pass an
   empty one).
3. Snapping box targets and group boxes (`gather_pages_with_artwork`, `group_bounds`) with the
   context's mask; page ownership (`page_contents_with_artwork`) with the root's mask; a unit
   whose leaves are all hidden adds no box but its leaves stay in it.
4. Marquee (`units_in_marquee_with_artwork` through `Units`) and lasso
   (`hit_test_objects_along_with_artwork`, samples filtered by `ClipMask::shows`).

Deviations (Proposal):
- **Live drag boxes.** The Select tool boxes the live objects of a drag (`0019` criterion 29),
  which differ from the read the entry was computed from. `GroupVisible::leaf_box` fits the
  affine map that takes the read's outline onto the live one (three points, checked on every
  point within 0.01 mm; a straight outline gets a map right along its line) and maps the
  stored pieces by it, so no kernel runs per frame. An outline that changed otherwise (never in a
  Select drag) falls back to the leaf's own box.
- Non-outline kinds inside a clip group (a dimension, a mark, a sketch) count by their box as a
  closed rectangle; a picture by its frame.
- The nudge budget reads `0050` criterion 51's 100 ms (one move) as "the move budget"; the
  release number is in the report.
- Not changed: the Alt-click cycle and the hover already go by the visible part; snapping to
  nodes of hidden content stays (ADR 0109 §5).

## Criterion 33 build notes (Trace of a clipped picture)

`TraceRegion::within_clip` (ui-core) composes the worker's mask: no mask region of its own, the
clip area; Inside, mask ∩ clip; Outside, clip − mask; nothing left (or a kernel refusal), a
region that keeps nothing of the picture. The session's `trace_mask_json` and
`trace_part_mask_json` hand that region to the worker when the traced picture lies in a clip
group; the frontend asks for the mask also without mask regions (`traceSource.ts`). The worker
clips each colour layer before it groups regions and recognises shapes, so `plan_trace` is
unchanged. Open (Proposal): with several pictures traced at once (no single traced picture) the
clip is not applied, as the mask regions are not either; the Overlay wash shows the mask
regions only, not the clip.

## Architect review fixes (2026-11-30, `adrs.md` R1 to R6)

- [x] R1. Leaf-flattening commands and a clip group (Proposal: refuse, cheaper than keeping the
  clip). **Tiling** refuses a source that is a clip group, holds one or is a clip
  (`TilingError::ContainsClipGroup`, criterion 17's notice "Tiling does not work on groups.
  Release the clip or Ungroup first. Nothing was changed."); keeping the clip would need the
  tiling to clone the clip group as one member, which its leaf-wise members (ADR 0030) cannot.
  **Bridge** (`replace_with_group`'s only caller) refuses the same selection
  (`FuseSessionRefusal::ClipGroups`, code `clip_groups`, the clip groups outlined). **Put into
  slot** copies the unit through the fragment copy path, which already remaps the register:
  it keeps the clip (test, no change). **Convert pattern to paths** acts on the style scope's
  content leaves and writes each pieces group in the leaf's place below the clip, so it keeps the
  clip (no change). `Document::holds_clip` is the shared check. K7's placed-page test added
  (`output/tests/clip_tests.rs`).
- [x] R2. `raster_goldens.rs::criterion_27_the_job_burns_the_dots_of_the_clipped_goldens` builds
  the job of each clipped ramp and checks its burned dots (`mask_sweeps`) equal the golden's.
- [x] R3. One point-in-area, `ClipArea::contains` in geometry-core (laser-core's `area_contains`
  removed; ui-core's hit test keeps testing the clip's exact curves, `contains_point_in_outlines`
  of geometry-core), one tolerance `curvyo_geometry_core::CLIP_TOLERANCE` (laser-core's
  `CLIP_TOLERANCE` and ui-core's `CLIP_REGION_TOLERANCE` removed), `from_outlines`'s doc fixed.
- [x] R4. `clip` moved from `DrawingRegisters` onto `DrawingNode::Group` (the clippy allow is
  gone). No format change: the `.curvyo` goldens rewrite byte-identically. The importer goldens
  `clip_paths`, `images` and `unsupported.document.json` (a serialized `DrawingNode`) move the
  key `"clip": true` from `registers` to the group, nothing else. The tester's
  `acceptance_0024_export_tester.rs` gets the new field in its `Group` literals and patterns
  only (compile fix, no assertion changed).
- [x] R5. Splits, behaviour-preserving: `svg-core` `write.rs::defs` into `write_defs.rs`
  (`defs`, `marker`, `clip_path`), `reader.rs::element` (`is_read_element`, `clippable`);
  `ui-core` `svg_import.rs` (484 to 476 lines: `svg_import_clip.rs::clip_last`,
  `svg_import_tests.rs`, `map_group` out of `map_one`, `leaf_style` into `svg_import_style.rs`),
  `layer_rows` `row` and `of` (`clip_line`, `row_text`, `row_kinds`), `marquee`
  (`unit_extents`); `editor-wasm` `output/input.rs` (534 to under 500: `page_leaves.rs` with
  `page_maps`, `page_clip_area`, `geometry_of`; `operation_block` with `block_geometry`,
  `leaf_clip_area`, `clip_cut_out_areas`, the leaf's clip set where it is pushed),
  `gpu.rs::record_draws` (`draw_clip`). Not split: `output/input.rs::page_input` (92 lines, as
  on main; this story no longer grows it).
- [x] R6 (doc slips only; the renumber happens at the rebase): the `CURRENT_FORMAT_VERSION`
  paragraph names both slices (and, after the rebase, main's 76 to 95); `clip_group_format_tests.rs`'s
  module doc names the clipped picture.

## UX review fixes (2026-11-30, browser review of the ux-engineer)

One commit per defect; session tests in `curvyo-editor-wasm/src/session/clips_view_tests.rs`,
render-core tests in `clip_span.rs`.

- [x] U1. Drag preview (criteria 9, 10; UX 3.2, 3.3): `Session::clip_plan` takes the clip from the
  objects the frame draws (a drag's live geometry), not from the read, so the visible region
  follows a move, rotate, a clip moved inside its entered group and a Node-tool drag every frame.
  The clip is tessellated as a fill per frame like any shape; no kernel runs (ADR 0109 §3, §5).
  Tests: a moved clip group and a clip moved inside its entered group (both failed before).
- [x] U2. Hover and boxes by the visible region (criterion 9, K9; UX 3.1): the hover hit and the
  cursor filter the pickable objects by the clip mask as the press does (`Units::visible_at`),
  so the hidden part hovers nothing; the hover box, the panel hover box and the member boxes of
  a multi-selection count a clip group's leaves by their visible box (`Session::shown_corners`,
  the live drag by K9's affine fit); the drag ghost draws the outlines of the visible part
  (`ClipMask::visible_outlines` from the cached pieces, no kernel per frame) and no clip.
- [x] U3. Pictures in an entered clip group (criteria 10, 25; UX 3.2): the dimmed copy of the
  content dims a picture's opacity to 35 % too, and drops every entered clip group from its
  chain, so a nested entered clip shows its hidden part dimmed instead of cutting it away.
  Not changed (older than this branch, out of scope): a **plain** picture outside the entered
  group is not dimmed by the "Entered group" context dimming (`context_dim::dim_outside` dims
  fill and stroke only).
- [x] U4. Subject line "Clip group", "2 clip groups" (UX 2.8, P9; no count of the content).
- [x] U5. A spaces-only or empty text refused as the clip is outlined red by its selection box
  (UX 2.4, P17). Not fixed here (older, `0074`): that text's box reaches the document origin.
- [x] U6. The Clip refusal notice is the design system's Action notice (12 px `CircleAlert`); the
  Objects panel drag chip ("Release clip to move the clip out.") stays 8 px inside the viewport
  and is not cut; Boolean, Combine, Break apart, Split, Cut, Fracture, Flatten and Offset on a
  clip group holding a picture give criterion 17's sentence, not the picture refusal
  (`Session::refuse_images_before_groups`); a selected, not entered clip group shows no gradient
  handles of its content (entered, the shape shows them, UX 4).
- Manual browser check (lead): the frontend parts of U6 (notice glyph, chip clamp) and the GPU
  look of U1 to U3 (stencil follows the drag; photo at 35 % entered).
- [x] S1. Stroke follows the clipped geometry (criteria 8, 21; Frage 527 A, 2026-12-05): the canvas
  replaces each vector leaf of a clip group that is not entered by a path of its cached visible
  pieces in its own style (`Session::clipped_geometry`, `ClipPlan::unclip`,
  `GroupVisible::shown_outlines`; no kernel per frame), the SVG export writes such leaves as
  clipped paths and only pictures, gradients and patterns keep the `clip-path`
  (`svg_export_parts.rs`). Content of an entered group keeps the stencil, so its stroke is cut
  while entered. The K9 box stays the geometry's box (no stroke width, as for every object) and
  the hit test stays on the path. Format unchanged (101). Tests: the 4 mm stroke on a rectangle
  clipped by a 40 mm circle, canvas and export; golden `export_clip_group.svg` rewritten.
