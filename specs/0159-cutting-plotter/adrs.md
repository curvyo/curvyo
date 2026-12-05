# ADRs for the cutting plotter (slice 1: MVP)

Architect, 2026-11-27. This note covers slice 1 (criteria 1 to 18) of `specification.md` as it
stood on 2026-11-27. Later slices get dated notes here once they are Ready. Everything below is a
**(Proposal)** unless it quotes an ADR, a criterion or a customer answer (Fragen 416 to 427,
428 to 431).

**Superseded 2026-11-28 (customer revision):** all mat parts below (PL1 `mat` and mats offered, PL3 mat fixture, PL6 mat size, PL9 mat cut area, PL11, the 2026-11-28 note) are obsolete: **no mats**, the plotter page is a named work area of the profile's Work areas list (stored per page by name and size, resized about the origin corner), the grid is the page grid of `0090`, the Machines tab is on every page kind (spec `Revision 2026-11-28`, criteria 19 and 20). Marked inline.

## ADRs this feature depends on

- [ADR 0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md) is the family
  decision. This spec uses its process id `curvyo.cutter` (§1), the crate `curvyo-cutter-core`
  (§2), the records of kind `cutter` (§4), the format bump rule (§6) and the build order (§11).
- [ADR 0042](../../docs/adr/0042-page-kinds.md): a plotter page is an output page whose process is
  `curvyo.cutter`. There is no new `PageKind` value. Its size comes from the profile only (§6).
- [ADR 0046](../../docs/adr/0046-laser-operations-record.md) and
  [ADR 0033](../../docs/adr/0033-manufacturing-data-in-the-project-file.md) §3: operation nodes with
  an opaque `op_kind`, `op_settings` and members, interpreted by the page's process.
- **Superseded 2026-11-28 (customer revision): no mat fixture; the plotter's fixtures are the laser's (`0102`, `0113`), nothing family-specific** [ADR 0049](../../docs/adr/0049-laser-fixtures-in-the-project-file.md) and
  [ADR 0059](../../docs/adr/0059-fixture-sets-job-fixtures-and-pins-in-the-project-file.md): mats are
  job fixtures, with a kind, params and `active`.
- [ADR 0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md): the opaque
  `mfg_profile` copy. [ADR 0038](../../docs/adr/0038-machine-profile-records.md) and
  [ADR 0062](../../docs/adr/0062-synced-per-user-libraries.md): records and sync, through ADR 0097 §4.
- [ADR 0064](../../docs/adr/0064-laser-job-builder-and-output-writers.md) §10 and §11: the pattern
  of one builder for preview and file, the Toolpath view and Export job file. `0150`: an operation
  always has numbers.

## Groundwork before slice 1 (ADR 0097 §11, done once for all three specs)

These are invisible commits on `story/machine-families`, built in this order:

1. **G1.** Skeletons of `curvyo-cutter-core`, `curvyo-embroidery-core`, `curvyo-inkstitch-core`
   and `curvyo-cnc-core`: `Cargo.toml`, `lib.rs` with `#![forbid(unsafe_code)]` and `manifest.rs`.
   Each crate gets its `deny.toml` exception (AGPL for three, `GPL-3.0-or-later` for the port) and
   an entry in `curvyo-ui-core/src/extensions.rs`.
2. **G2.** An output page per process: Add page offers the family's word, the history label is
   "Add <word> page", and each family has built-in profiles in code. Fixture kinds are written as
   `<process>/<kind>`.
3. **G3.** `record_envelope`, `record_merge` (taking read outcomes), `record_kind` and the
   `connection` value move from `curvyo-laser-core` into `curvyo-library-core`. The laser's goldens
   stay byte-identical. The profile pick filters by `kind` (criterion 2).

## Feature-local decisions

**PL1. Crate and modules.** The page word is "Plotter" (criterion 1); the stored process id stays
`curvyo.cutter`. `curvyo-cutter-core` depends on document-core, geometry-core, extension-core and
library-core. Each module has one responsibility and stays under 500 lines:

- `manifest`.
- **Superseded 2026-11-28 (customer revision): the body holds the work area only, no "mats offered" (spec criterion 2)** `profile`: the body, which holds the work area, origin corner, output format (`DesignSpaceSvg`,
  `Hpgl`), force range, default pressure and speed, the mats offered and the connection.
- `profile_file`: the record on the library-core envelope.
- `builtins`: Cricut Maker 3 with id `cricut-maker-3`, and Generic HPGL cutter with id
  `generic-hpgl-cutter`. The ids are not UUIDs, as `generic-laser` is not, and are never written.
- **Superseded 2026-11-28 (customer revision): the module `mat` is deleted; the page is the profile's work area and the grid is the page grid of `0090` (criterion 19)** `mat`: sizes, sheet, printed field, cut area, origin, grip and the grid drawing as outlines in mm.
- `operation`: the kinds `cut` and `draw`, the settings newtypes and their ranges.
- `job`: the moves.
- `write_svg` and `write_hpgl`.

Newtypes: `PressurePct` (1 to 100), `SpeedMmS`, `Passes` (1 to 10), `Force` and `PlotterUnit`
(`i32`, 40 per mm).

**PL2. Profile record.** The profile is a record of kind `cutter` in `machines/`. Its first
`format_version` is 9, one above the laser's 8 (ADR 0097 §4), so older builds skip it as newer.
It syncs through the existing `machines` map, and the merge uses the cutter reader's outcome
(criterion 18). A laser profile is never offered on a plotter page, and the other way round.

**PL3. What the project stores** (criterion 17; the project format number is the next free at
merge, N+1 of ADR 0097 §6; 72 at the merge of 2026-11-29):

- the output page with process `curvyo.cutter`, and the `mfg_profile` copy;
- **Superseded 2026-11-28 (customer revision): no mat fixture, no `grip`, no `grid` param; the page grid is stored as on every page (criterion 17)** the mat as one job fixture of kind `curvyo.cutter/mat-12x12` or `curvyo.cutter/mat-12x24`, with
  the params `grip` (`light`, `standard`, `strong`, `fabric`) and `grid` (a boolean). Exactly one
  is `active`;
- the operations as ADR 0046 nodes with `op_kind` `cut` or `draw` and `op_settings`
  `{ pressure_pct, speed_mm_s, passes }`. The page's process decides the kind's meaning, so the
  laser's `cut` does not clash.

Criterion 17 asks older builds to refuse the file, so this family takes the bump. Its later slices
on this branch extend the same number (Frage 431 A).

**Superseded 2026-11-28 (customer revision): damage is a work area of zero or negative size, read as the default with a notice (criterion 17)** Damage: an unknown mat kind reads as the default mat with a notice, and a pressure out of range
reads as the default with a notice. Nothing is rewritten on read.

**PL4. Shared path order.** Criterion 9 needs the laser's order from `0029`: a path runs before
every closed path that contains it, then the nearest start goes next. That order lives in
`curvyo-laser-core`'s `job_order` and `job_nesting`, tied to laser types (hatch, tabs). The generic
part moves into a new `curvyo-geometry-core::path_order` module. Its input is flattened paths, a
start point and a direction rule; its output is the order with each path's start point.

The plotter is its first user, CNC (`0161` criterion 9) and embroidery (`0160` criterion 10)
follow, and that makes four users. The laser moves onto it in the same PR in a `refactorer` pass,
with every laser golden byte-identical.

**PL5. One builder for preview and file.** `job` builds the moves in µm: work moves (Cut or Draw)
and travel. Curves are flattened with geometry-core `flatten` at 0.01 mm. Passes repeat the run.
The HPGL time is length divided by speed. For Design Space SVG there is no time, and the row
shows "Set in Design Space".

`curvyo-editor-wasm` maps the moves onto the Toolpath view's existing draw list
(`session/output/toolpath.rs`), so the front-end view and play slider are reused. There is no
Rust move type shared with the laser (ADR 0097 §3).

**PL6. Design Space SVG** (criteria 11 and 16). The writer is an own string writer in cutter-core:
a job file, not a document export.

- **Superseded 2026-11-28 (customer revision): `width` and `height` are the work area's size in `in` (11.5in) with a matching `viewBox`, each item at its position relative to the work area's top-left corner, no mat offset (criterion 11)** `width` and `height` are the mat size in `in` (`12in`), and the `viewBox` is in mm
  (`0 0 304.8 304.8`), so the coordinates are mm from the mat origin.
- Numbers have 3 fixed decimals.
- There is one `<g>` per operation, whose `id` and `inkscape:label` come from the operation name,
  made unique by a counter.
- Draw is black; Cut groups take colours from a fixed list in operation order.
- No date and no random id, so two exports are byte-identical.

**PL7. HPGL** (criteria 13 to 16):

- the commands are as in criterion 13: `IN;`, `VS` in cm/s and `FS` per operation, `PU` and `PD`;
- points are rounded half away from zero to whole plotter units (40 per mm), with the origin and Y
  axis from the profile;
- consecutive equal points are dropped after rounding;
- passes repeat each path's `PD` run;
- the file ends with `PU;SP0;`.

Goldens go in `curvyo-cutter-core/tests/fixtures/` (`cutter_hpgl_square.plt` and the SVG
counterparts). One of them is also compared in the wasm build, as
`curvyo-laser-core/tests/adjust_goldens.rs` does.

**PL8. Item geometry** (criterion 7). Leaves come from the editor's existing leaf geometry
(`session/output/leaf_geometry.rs`). A single-line font text gives its strokes as open paths, and a
TrueType text gives its glyph outlines. Draw takes the path itself whatever its fill. This is not
the medial axis of ADR 0063.

**Superseded 2026-11-28 (customer revision): the check runs against the page (the work area), no mat cut area; the text is "Outside the work area" (criterion 6)** **PL9. Cut-area check** (criterion 6). cutter-core gives a pure `outside_cut_area` over the items'
bounds and the active mat's cut area. An item partly outside counts as outside. The editor feeds it
into the output group's gate (`session/output/gate_facts.rs`) as the laser's work-area check does.

**PL10. Not in slice 1.** No new dependency, no connector or protocol change (ADR 0097 §8 is
slice 9), no GPGL and no CutcutGo. Drag-knife offset and overcut are slice 3 (slice numbers as
renumbered 2026-11-29).

## Note 2026-11-27: after the UX notes

**Superseded 2026-11-28 (customer revision): page = the page's active named work area from the profile's Work areas list (Maker 3: "12 x 12 in mat" 292.1 x 292.1 mm default, "12 x 24 in mat" 292.1 x 596.9 mm; stored per page by name and size, resized about the origin corner, top left on Cricut); no Set mat, no second page-size writer, no amendment of ADR 0042 §6 (criteria 1, 2)** **PL11. The page is the active mat's printed field** (UX C4 and M1; amends criterion 1's "the
profile's work area" for mat profiles).

- **Page size.** A Maker 3 page is 304.8 x 304.8 mm (12 x 12 in) or 304.8 x 609.6 mm (12 x 24 in).
  Its origin is the mat origin, the field's top-left corner as fed. A matless profile (Generic
  HPGL) keeps page = work area and its Origin corner.
- **Set mat.** "Set mat" is one commit that switches the active mat fixture and writes the page
  size. The resize is the corner-anchored one of ADR 0042 §6, anchored at the top-left corner:
  placements keep their global place, fixtures are recomputed, and own items are not written.
- **Amendment.** This amends ADR 0042 §6, where only `set_manufacturing_profile` writes an output
  page's size, by this note: the active mat is the second writer, and only on pages whose profile
  has mats. The lead adds a one-line note to ADR 0042's Status.
- **Consequences:**
  - the export positions of PL6 are page positions, with no translation;
  - the cut area (0.25 in inside the field, UX C6) is a fixture outline inside the page;
  - a Maker 3 profile has no Origin corner (the mat fixes it);
  - PL3 stores no extra register, because the page size is the page's own register.

## Note 2026-11-28: ADR 0098 (UX revision `ux-unify.md`)

- **Superseded 2026-11-28 (customer revision): no `PAGE_ORIGIN_ON_MAT`, no `page_to_mat`, no Set mat; `write_svg` takes the work area as its size (criterion 11)** **PL11 is superseded** by ADR 0098 decision 1. The page is the active mat's cut area, not the
  printed field. The mat origin is 6.35 mm left of and above the page origin, in the one constant
  `PAGE_ORIGIN_ON_MAT`. The export maps page to mat coordinates before any writer runs, so PL6's
  "page positions, with no translation" no longer holds. `write_svg` takes the mat field as its
  size. Set mat resizes about the top-left corner.
- **Superseded 2026-11-28 (customer revision): tab gating for Machines: the Machines tab is on every page kind, not only output pages (criterion 20); the rest stands** The panel tabs, the shared views and the Machines tab are ADR 0098 decisions 2 to 4. The MVP's
  `PlotterPanel` is deleted.

## Note 2026-11-29: slice 2, the Operations view shows the operation's effect (Frage 437 A)

Architect, 2026-11-29, for criteria 23 to 30. OV1 to OV8 hold for all three families; `0160` and
`0161` (same slice number) reference them and add only what is their own. Everything is a
**(Proposal)** unless it quotes a criterion.

**OV1. One per-item step, called by the job and by the look.** "The same builder" (criterion 24,
`0160` 25, `0161` 26) means this: each family's job builder is split into a per-item function and
an assembly. The job calls both and the look calls only the first, so the look equals the job's
work moves by construction. The split is behaviour-preserving, and every golden stays
byte-identical in the same commit. It adds a small public API to three core crates (named in
PL12, `0160` EM11 and `0161` CN12). There is no new crate, dependency or trait.

**OV2. One membership read.** The job, the look and the chips read each operation's items through
one editor function, with the laser's nearest rule (`OperationList::nearest(.., ChainScope::Whole)`,
as `family_look.rs` chips already do). Today `plotter_job`, `embroidery_items` and the CNC job take
a leaf when *any* key of its chain is a member. An item assigned itself and also through its group
then runs in both operations, but the look would draw only one, and criterion 24 ("every such move
is drawn") would fail. This differs from the slice 1 build only for such nested assignments; it is
a finding for the PO.

**OV3. The effect cache** (`session/output/effect_cache.rs`).
- **Type.** `EffectCache<I, E>`, generic over three concrete uses (one per family). Its key is
  (operation node, leaf chain), and its entry is the input `I` by value with `Arc<E>`.
- **Lookup.** It compares the input with `PartialEq`: equal reuses the entry, anything else builds,
  stores and counts one regeneration. The input is the item's page-mm outlines from
  `leaf_geometries` plus only the numbers that shape the effect (per family).
- **Not the page revision.** The document version changes on every edit, and `LeafCache` and
  `GeometryCache` hold by `Arc`, so they are rebuilt whole after any edit (cheap: one affine map per
  leaf). The per-item value compare is what lets the costly step survive an edit of another item.
  The specs' "cached ... by the page revision" reads "cached per item and operation, by the value
  of its inputs" (finding for the PO).
- **When it is checked.** Only when the frame's inputs changed: the document version, the drawing
  read, the active page, a live edit or the extension switches. A frame without any of these reads
  the held look and does no per-item work.
- **Eviction.** A check visits every (operation, item) pair of the page, Show-off and Output-off
  operations included, so turning Show back on regenerates nothing. Only the pairs that no longer
  exist are dropped (the `width_outlines.retain` pattern), and a page switch clears the cache.

**OV4. The live path through the session.**
- **Live items.** The family look reads the frame's `artwork_objects`, which `draw.rs` already hands
  to `operation_looked_artwork` and so to `family_looked_artwork`. They carry a Select drag's
  swap, a Node drag's live paths, a text being typed and a panel style preview.
- **Rebuild.** For an own item whose id is in that frame's live set, the input comes from
  `leaf_geometry(live snapshot, page map)` instead of the drawing read, so each pointer move
  regenerates that one item (a node drag, resize, rotate or typed text).
- **Live slot.** That result goes into a separate live slot per key, which only the look reads.
  The committed entries stay as they are, so a view that reads committed state (OV6) never
  overwrites a live result in the same frame, and a drag step counts one regeneration. On release,
  when the committed input equals the live slot's input, the slot is promoted without regenerating.
- **Move drags.** A Select move drag (`select.move_in_flight()`) is a pure translation. The moved
  items' committed effects are drawn translated by the live delta and nothing is regenerated. The
  release commits, and the next check regenerates the moved items. This holds for all three
  families: it is exact for the plotter and CNC within their 0.001 mm grid, and it is `0160`
  criterion 31 for embroidery. A placed page's drag translates its members' effects the same way.
- **Undo.** An undo is a document change, so the frame after it checks the cache and draws the old
  look in that frame (criterion 28).

**OV5. Drawing.**
- **Artwork.** The family look returns the artwork without the page's assigned items, whose own fill
  and stroke are not drawn. Not assigned and Output-off items are restyled with the laser's Not
  assigned look (`look.rs`), and an item held only by Show-off operations is not drawn. The chips
  stay as built.
- **Effect list.** The effects are document-space geometry. Their draw list is built in list order
  (later on top) with the casing of `0101` UX notes 13.2, and is held per (look generation, zoom),
  as `artwork_memo.rs` keeps the artwork while only the view's origin moves: a pan reuses it, while
  a zoom or an edit rebuilds it from the held effects. Budget (b) is timed on a zoom step, so it
  includes that rebuild.
- **Nothing clipped.** The work-area check stays the output group's (criterion 29).

**OV6. The other views read the same cache; Export does not.** The Toolpath view, Play, the summary
and the output group's checks assemble their job from the committed cache entries, never from a
live slot (OV4). Today
`plotter_look` rebuilds `plotter_job` on every call, and the embroidery plan is rebuilt every frame.
Export keeps calling the core's whole-job builder from scratch, so a file never depends on a
cache. One test per family asserts that the assembly from the cache equals the fresh build on that
family's golden design.

**OV7. Budgets** (criterion 30, `0160` 33, `0161` 32).
- **What is timed.** The tests time `Session::frame_draw_list` (as `acceptance_0029_tester_budgets.rs`
  does), with the Operations view on and the Toolpath view off. The Operations tab and the gate
  are not inside these numbers.
- **When.** They are timed in release only (`TIMED = !cfg!(debug_assertions)`), in the nightly
  performance-budgets job, scaled by `CURVYO_BUDGET_FACTOR`.
- **Test hook.** Each family exposes a `#[doc(hidden)] pub` count of the items its last cache check
  regenerated, as `sketch_instance.rs` does, because a `#[cfg(test)]` counter is invisible to
  `tests/`.
- **Plotter numbers.** (a) 100 ms, (b) 16 ms and (c) 16 ms are **confirmed**. The per-item step is
  a flatten only, and the laser meets the same 1,000-item page (`0029` criterion 36 a, f).

**OV8. No format change.** The toggle stays session state (`0111` criterion 15), and the caches are
never saved. There is no new stored field, register or record, `format_version` is unchanged, the
connector protocol is unchanged, and the goldens are byte-identical. In `curvyo-render-core`, the
Toolpath view's Draw moves get a solid ink stroke (a new `ToolpathStroke::Draw`; today they map to
the dotted `Score`, criterion 27), and the run rings carry their digit through the existing
`RingLabel` path.

**PL12. The plotter's effect.**
- **API.** `curvyo-cutter-core` makes today's private `flat` public as `item_paths(&JobItem) ->
  Vec<Vec<PointUm>>`, and `build_job` maps it, then orders.
- **Input.** The `JobItem` outlines in page mm (never `on_mat`). There are no numbers in it: the
  kind only colours, and Passes, Pressure and Speed do not change the look (criterion 26).
- **Look.** A Cut path is a 1-device-pixel `--cut` line, and a Draw path is ink at 1.5 px.
- **Criterion 24's test.** It compares the drawn points with the job's work moves within 0.01 mm.
  Against the HPGL file's `PD` runs it can only compare within half a plotter unit, 0.0125 mm per
  axis, because the file counts 0.025 mm units (finding for the tester and the PO).

## Note 2026-11-29: slices 3 and 4, tools (Fragen 490 A, 491 A)

Architect, 2026-11-29, for criteria 31 to 55. S1 to S4 hold for slices 3 and 4 of all three
families; `0160` and `0161` reference them and add only what is their own. Everything is a
**(Proposal)** unless it quotes a criterion.

**S1. One project format bump per slice** (amends [ADR 0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md)
§6 by its note of 2026-11-29).
- **Who bumps.** Each of the six slices P3, P4, E3, E4, C3 and C4 adds a stored shape that an
  older build would misread: new `op_kind` values, new options and a tool kind. Each takes one bump.
  Slice 2 takes none (OV8).
- **Numbers.** They are fixed at the final PR: the next free numbers at merge, in build order (76
  onward while main stays at 75).
- **Goldens.** Each slice re-cuts its family golden at its own number (`plotter_page_v<N>`). The
  previous slice's golden is then that slice's test for "a file of the format before opens
  unchanged".
- **Reading.** A key that is missing reads as its default, which covers older files. A value out of
  range or unknown also reads as the default, with a notice, and the stored value is not rewritten.
  New keys are always written on the operations whose kind has them.
- **Amended 2026-12-05** ([`specs/0161-cnc-output/adrs.md`](../0161-cnc-output/adrs.md) CN56): one
  bump per **final PR**, not per slice, covering every slice in that PR that adds a stored shape. No
  build is released between slices of one PR. On the branch: 101 for `0161` C13 and C14 with `0160`
  E17, and 102 for `0161` C15.

**S2. A measured polyline in geometry-core** (P3, C4 and the laser).
- **The move.** `curvyo-laser-core::cut_tabs::Measured` moves to a new
  `curvyo-geometry-core::measured_polyline` as `MeasuredPolyline`, and the laser re-exports it. It
  holds the arc length per vertex plus `point_at`, `tangent_at`, `nearest`, `wrap` and the
  fractions, in µm on `PointUm` as the job builders work.
- **Users.** Perforate's dashes, the plotter's overcut and blade offset, and the CNC tabs build on it.
  `path_measure` (exact cubics in mm, text on path) stays as it is.
- **How.** A `refactorer` pass, in the commit before the first new user, with every laser golden
  byte-identical.

**S3. Tabs shared without a family-to-family dependency** (C4; ADR 0097 decision 2).
- **Rejected: the fixture-set pattern**, where the editor passes the laser's reader as a `fn`. The
  laser's reader checks the width against `CutLength` (0.10 to 20 mm), but the CNC width is 1 to
  50 mm, and placement needs types (`TabSpan`, `slide`, `add`), not one value.
- **Rejected: a copy of `cut_tabs.rs` in cnc-core.** Two copies of the edit rules drift apart.
- **Chosen: the pure parts move down.**
  - **Geometry.** `curvyo-geometry-core::outline_tabs` takes `TabSpan`, the automatic spans for a
    given k (centres at (i + 0.5) / k of L), the own spans, `overlap`, `has_room`, `slide`, `add`
    and `with_width`. The minimum piece is a parameter: 1 mm on the laser, the tool diameter on the
    mill (`0161` criterion 51). Each family keeps its own count rule and texts:
    - laser: min(n, floor(L / 4W), floor(L / (W + 1 mm)));
    - CNC: min(n, floor(L / (4 (W + D)))), `0161` criterion 49.
  - **Register.** `curvyo-document-core::own_tabs` takes `PathFraction`, `OwnTab<W>`, the
    `tabs.<key>` register codec, `outline_ref`, `below_target` and `outline_text`. Document-core
    already keeps these registers (`operation_records.rs`).
  - **The parameter.** The codec takes the family's width reader `fn(f64) -> Option<W>` and its
    writer `fn(W) -> f64`, the same idea as the fixture-set reader. `W` has two concrete types:
    `CutLength` and the CNC `TabWidth`.
  - **Laser.** It moves onto both modules in the same PR, with its goldens byte-identical.
- **Editor.** `session/operations/tabs.rs` and `tab_outlines.rs` serve laser and CNC pages. The
  editor may depend on both families.

**S4. The per-item step takes every number that shapes the drawn line** (amends OV1, OV3 and
PL12).
- **The rule.** The step takes those numbers and only those, and the cache compares exactly them.
- **Kept out.** A tool's availability on the machine (P4) and the thread colour stay out of the
  cache. They restyle at drawing time (OV5) and never regenerate.

**PL13. Slice 3 modules in `curvyo-cutter-core`** (criteria 31 to 39).
- **`operation.rs`** (259 lines). It keeps `OpKind`: `Cut`, `Draw`, `Score` and `Perforate`, and
  slice 4 adds `Deboss`, `Engrave`, `Wavy` and `Foil`. It also keeps which line each kind follows:
  - the outline: Cut, Perforate and Wavy;
  - the centre line (PL8): Draw, Score, Deboss, Engrave and Foil.
- **`operation_options.rs`** (new). It holds the path options with their ranges and damage: Cut
  length, Gap length, Blade offset and Overcut, plus the picks (Score tool, Blade, Foil size).
- **`perforate.rs`** (new). The dash rule of criterion 33, run on a `MeasuredPolyline` of the
  flattened line.
- **`knife_path.rs`** (new). The overcut, then the blade offset (criteria 34 and 35), which gives the
  holder path.
  - **Turns.** `TURN_ABOVE_DEG` = 15.
  - **Arc steps.** Chosen so that b (1 - cos(step / 2)) <= 0.01 mm.
  - **Defaults.** With b = 0 and an overcut of 0 the path comes back unchanged (criterion 42).
- **`job.rs`** (398 lines).
  - **Per-item step.** `item_paths` becomes the per-item step for every kind: the tip path, with
    Perforate's dashes. Its cache input is the outlines, the kind's line rule, and Cut and Gap
    length (S4).
  - **Assembly.** The assembly applies `knife_path` on HPGL pages only. So the look is the tip path
    (criterion 38), while the Toolpath view and the file read the holder path.
  - **Lifts.** The pen-up moves between the dashes of one path are a third move kind, `Lift`. A lift
    is not drawn as travel, is not counted in the cut length, and adds to the HPGL time at the
    operation's Speed (criterion 39).
  - **Size.** If `job.rs` passes 500 lines, the assembly moves to `job_assemble.rs`.

**PL14. What a plotter operation stores** (criteria 43 and 54; S1).
- **`op_kind`.** It takes `score` and `perforate` (P3), then `deboss`, `engrave_line`, `wavy` and
  `foil` (P4).
- **Engrave's id** (UX M15). The plotter's Engrave is stored and named in the session as
  `engrave_line`, and its word stays "Engrave". `engrave` is already the laser's area hatch in
  `OperationKind` and `KIND_WORDS`, which the glyphs, looks and chips share across families. A stored
  kind is interpreted by its page's process (PL3), but a shared session id must not collide.
- **`op_settings`.** Every kind keeps `{ pressure_pct, speed_mm_s, passes }` (`0150`, criterion 47).
- **`op_options`.** These are the path options, as the laser's overcut is under ADR 0046:
  - `blade_offset_mm` (Cut and Perforate);
  - `overcut_mm` (Cut);
  - `cut_length_mm` and `gap_length_mm` (Perforate);
  - `tool` `"stylus"` or `"wheel"` (Score);
  - `blade` `"fine_point"`, `"deep_point"`, `"rotary"` or `"knife"` (Cut);
  - `size` `"fine"`, `"medium"` or `"bold"` (Foil).
- **Other pages.** An HPGL page keeps the picks stored but unused, as criterion 8 keeps the numbers.

**PL15. HPGL for Score and Perforate** (criterion 41).
- **Runs.** They are runs like Cut: `VS` and `FS` from their own numbers, and no `SP`, because an
  HPGL cutter has one tool (Out of scope).
- **Dashes.** Every dash is its own `PU x,y;PD ...;` run. Passes repeat one path's whole dash run.
- **Rounding.** PL7's rounding and dropping of equal points apply after the holder path is built.

**PL16. Design Space SVG grouping** (criteria 40, 49 and 53).
- **Groups.** One `<g>` per operation, as in PL6.
- **`id`.** It comes from the name by today's `unique_id`, unchanged, so the slice 1 ids stay.
- **`inkscape:label`.** The name plus " - <tool>" where criteria 40 and 49 give a tool. A Fine-point
  Cut and a Draw keep the bare name.
- **Perforate.** One `<path>` per item path, with every dash as its own `M ... L ...` subpath and no
  `Z`. A `<path>` per dash would be one Design Space layer per dash.
- **Colours.** One colour table keyed by kind, as constants in `write_svg.rs`, with the values from
  `ux-notes.md` (C24 and C30).
  - Only Cut groups take colours from the `CUT_COLOURS` cycle.
  - Each new kind has its own fixed colour (criterion 49; UX M14), so a Cut group's colour never
    shifts.
  - Draw stays black.
  - Without a new kind, the bytes are those of slice 1.
- **Not written.** The file carries the tip path. Blade offset and Overcut never reach it.

**PL17. The Tools field: cutter record format 11** (criteria 45 and 54).
- **Version.** Record versions count per kind (ADR 0097 §4), so the cutter record goes from 10 to
  11. This number is not renumbered at merge.
- **Writing.** It always writes 11, as the work areas did at 10. Older builds then skip the record
  as Newer, which is criterion 54. Rejected: writing 10 while the list equals its default, which
  means a second writer for no customer gain.
- **The field.** `tools` is a list of ids in criterion 45's order: `scoring_wheel`,
  `debossing_tip`, `engraving_tip`, `wavy_blade`, `foil_tool`, `rotary_blade` and `knife_blade`.
  An unknown id or a repeat makes the record damaged, like any unknown key.
- **Old records.** A record of format 9 or 10 reads as all seven tools for Design Space SVG and as
  none for HPGL.
- **Built-ins.** Maker 3 has all seven, and the Generic HPGL cutter has an empty list.
- **HPGL pages.** HPGL offers no tool. A copy switched to HPGL keeps its list stored, so switching
  back restores it. This reads criterion 45's "has none" as "offers none" (finding).
- **The page's copy.** `profile_copy.rs` carries the list too. P4's project bump covers the page's
  `mfg_profile`.

**PL18. Tool presence, clamps and tool changes** (criteria 50 and 51; no format change).
- **`tools.rs`** (new).
  - **What it holds.** The tool ids, the tool an operation needs (from its kind and picks), and
    `missing_tool`.
  - **Missing tool.** The output group's warn check comes from `missing_tool`, with the text built
    in cutter-core, and the job leaves that operation out.
  - **Look.** The Operations view gives it the Output-off look from the gate fact, not from the
    cache (S4).
- **`clamps.rs`** (new, pure). It takes the tools in run order and returns the load list and the
  change points.
  - **The table.** Clamp A takes the pen and the scoring stylus; clamp B takes every other tool. It
    is a fixed table for Design Space SVG profiles, with no profile field, because the Maker 3 is
    the only machine with clamps. HPGL has none.
  - **Play and summary.** `play.rs` stops at each change, and the summary counts the changes.
    Nothing is written to a file.

**PL19. Looks.** The effect list (OV5) draws each kind in its `ux-notes.md` look. Wavy's wave is a
decoration that list draws over the plain outline, with sizes in mm, held with the draw list per
zoom. The per-item step and the file keep the plain outline (criterion 52).

**PL20. Budgets.**
- **Criterion 44: confirmed.**
  - **(a) to (c).** The dashes are one walk of the flattened line, linear like PL12's flatten, and
    the held draw list serves (b).
  - **(d) 150 ms.** One arc per turning node, as on the laser page (`0139` criterion 25).
- **Criterion 55: confirmed.** Deboss is a flatten. A Tools switch is a profile edit that
  regenerates nothing (S4).

**Central files.**
- **P3:**
  - `curvyo-geometry-core/src/measured_polyline.rs`;
  - `curvyo-cutter-core/src/perforate.rs`, `knife_path.rs`, `job.rs`, `operation_options.rs`,
    `write_hpgl.rs` and `write_svg.rs`;
  - `curvyo-editor-wasm/src/session/plotter/effect.rs`.
- **P4:**
  - `curvyo-cutter-core/src/tools.rs`, `clamps.rs`, `profile_file.rs`, `profile_copy.rs`,
    `write_svg.rs` and `play.rs`;
  - `curvyo-editor-wasm/src/session/plotter/operations.rs`;
  - `curvyo-editor-wasm/src/session/output/gate_facts.rs`.
- **Size.** If `session/operations/family_look.rs` (473 lines) passes 500, its kind tables move to
  `family_kinds.rs`.

**Findings for the PO.**
- **Criteria 33 and 34: check against the job, not the file.** Their tests must read the job's µm
  moves, where 1 µm rounding fits both tolerances. The `.plt` rounds every point to 0.025 mm units:
  - a dash's length can be off by up to 0.025 mm, against ±0.005 mm (criterion 33);
  - a point at 45 degrees on the arc can lie up to about 0.018 mm off its radius, against
    ±0.0125 mm (criterion 34).

  The goldens of criterion 41 stay the byte check of the file. This is the same trap as criterion
  24 (PL12).
- **Criterion 37.** Read as the place where Add inserts a new operation. List order stays the only
  run order (criterion 9).
- **Criterion 45.** "Has none" is read as "offers none" (PL17).
- **PL12.** Its "no numbers in the input" now has an exception: Perforate's two lengths (S4).

## Note 2026-11-30: slice 5, cutter materials and test cut; library rules for P5, E8 and C5 (Frage 418 A, Frage 501 open, default A)

Architect, 2026-11-30, for criteria 56 to 66. L1 to L5 hold for P5, `0160` E8 (fabrics) and `0161`
C5 (tools); those notes reference them. Everything is a **(Proposal)** unless it quotes a criterion
or an ADR.

**L1. Records reuse library-core, with bodies and merges kept per family** (ADR 0097 §4).
- **From library-core:** each family's reader opens with `record_envelope::open_family` (its
  `Family`, its own oldest and newest). It writes with `new_record_id` (random bytes passed in) and
  `pretty`, and merges with `record_merge::merge_record` and `conflict_id`.
- **Per family:** each family has its own `merge_<kind>_record` that feeds `merge_record` its
  reader's `Result<modified, MergeReason>`, as `merge_cutter_record` does for machines. No new
  library-core module and no trait.
- **Versions** (ADR 0097 §4): the cutter material starts at **6** (`materials/` is at laser 5),
  the fabric at **7** (introduced after P5), the CNC tool at **1** (`tools/` is a new directory).
- **Readers:** they never write. Laser, cutter and embroidery each skip the others' records in
  `materials/` silently.

**L2. Sync dispatches on `kind` in `materials/` too.** Today the `Material` arm of
`library_arrived`, `library_switch` and `library_items` reads and merges only the laser library. A
cutter material or a fabric would then arrive as `OtherFamily` and never be written.
- **Change:** these arms dispatch on the record's `kind` as the `Machine` arm does, with the local
  text from that family's session store.
- **Split:** `curvyo-editor-wasm/src/session/library_sync.rs` (616 lines) first moves the per-kind
  local text, merge, write and conflict into `library_sync_kinds.rs`.
- **Tools:** they get `LibraryKind::Tool` and the `tools` map (C5).
- **Toggle:** the per-item toggle defaults to on for all three, as materials (ADR 0062 §4).

**L3. One `material-order.json` for every kind.**
- **The bug:** `read_order` keeps unknown ids only until the next write, so a laser reorder would
  drop cutter and fabric ids.
- **The fix:** laser-core's store keeps ids it does not hold at their positions and prunes only
  ids that no file in `materials/` has. Each family's tab shows its own ids in that order.
  Built-in fabrics are listed first and are not in the file.
- **The cap:** `MAX_MATERIALS` (1,000 files) counts every kind together. Accepted for now.

**L4. Builds that do not know a kind.** Every build since G3 (on main) skips a cutter or fabric
record silently as another family's, never as "newer"; only builds before G3 call it newer.
- **The risk:** an entry skipped that way must not be lost when the device updates.
- **Test:** a list entry that was present before the session started and has no local record is
  applied at the first pump. If the glue delivers only deltas, the session applies every such entry
  once at load.

**L5. Links stay per family.**
- **Different shapes:** the cutter material is linked per operation (a pick clears the overrides).
  The fabric and the CNC material are picked per page (a pick keeps the overrides). The laser's
  `MaterialLink` lives in laser-core, which no family crate may use. So there is no shared link
  type (ADR 0097 §3); each family owns a small link module.
- **Shared mechanism:** what they share is the refresh. The numbers last seen follow the library at
  an edit and at a save, as `curvyo-editor-wasm/src/session/materials/refresh.rs` (ADR 0054 §3).
  Each family adds its arm there or beside it.

**PL21. The cutter material record** (criteria 56, 57, 63).
- **File:** `materials/<uuid>.json`, `kind = "cutter"`, format 6, at most the envelope's 256 KiB.
- **Body:** `{ machine: { id, name }, thickness_mm?, design_space_setting, sets: [{ tool,
  pressure_pct, speed_mm_s, passes, source }], tests: [...] }`. Each tool has at most one set; the
  tests are append-only.
- **Ranges:** the record checks machine-free bounds (Speed 1 to 10,000 mm/s). The page clamps
  Speed to its machine's Max speed with a check (finding 2).
- **Modules:** `curvyo-cutter-core/src/material.rs` (model, ranges, the tool of an operation per
  criterion 58), `material_file.rs` (read, write, merge), `material_link.rs` (criterion 59's link).

**PL22. The test cut** (criteria 61, 62).
- **Storage:** an operation of `op_kind` `test_cut` on the plotter page, the row "Test cut <N>".
  Its `op_options` are `{ cells, pressure_from_pct, pressure_to_pct, speed_mm_s, passes,
  test_id, marks: { best, second } }`. Its member items are the cells' paths (square and
  triangle), and each cell's index is a `cells.<key>` per-item register on the operation node, the
  mechanism of the CNC own tabs (`own_item_registers.rs`, `0160` EM21).
- **Why not a group:** document-core holds `x.*` registers on manufacturing nodes only. The
  laser's test grid group (`x.curvyo.laser.test_grid`, the ADR 0057 recipe) has dedicated
  document-core code, and it is laser-keyed, with axes and labels that a pressure row lacks.
  Generalising it, or adding a group key or node kind, is a document-model change (customer,
  `CLAUDE.md` §3), and this needs none. If the UX notes need the laser's single-group behaviour,
  that is a question for the customer.
- **Edits:** a field edit regenerates the members in one step (`recording_named`).
- **Code:** the pure part is `curvyo-cutter-core/src/test_cut.rs` (fields to cell geometry and
  pressures, damage). The job runs each cell at its own pressure as one row "Test cut <N>".
- **Test ids:** short ids from random bytes passed in. The laser's retired-id file is not used.

**PL23. Design Space text** (Frage 501, default A; criterion 60).
- **If A:** a linked operation's label is `label_of(run)` + " - " + the material's Design Space
  setting, or its name when the setting is empty. `escape()` already covers the attribute.
  The record accepts 0 to 60 characters after trimming, one line, no control characters. A
  setting that breaks that is damage. The group `id` stays the name (the guard).
- **If B:** no Materials tab on a Design Space page.
- **If C:** the operation's line stays and the label suffix is dropped.

**PL24. Stored shapes and bump.** P5 takes **85** (after E7's 84, fixed at the final PR, S1):
`op_settings.material` (`{ id, name, modified, pick, sets last seen, overrides }`), the `op_kind`
`test_cut` with its `op_options` and the `cells.<key>` registers (criterion 65). An operation without `material` exports as before (criterion 64).

**PL25. Budgets** (criterion 66, release, thread CPU time): all confirmed.
- **Tab with 200 materials:** as `0028`.
- **Test cut:** 10 cells are 20 small paths.
- **A set edit that 1,000 linked Cuts follow:** it is a lookup by id and a numbers rewrite, with no
  geometry: pressure, speed and passes are not in the effect cache key (PL12).

**Central files.**
- `curvyo-cutter-core/src/material_file.rs`, `material_link.rs`, `test_cut.rs` and `write_svg.rs`;
- `curvyo-laser-core/src/material_store.rs` (L3);
- `curvyo-editor-wasm/src/session/library_sync_kinds.rs` and `session/plotter/test_cut.rs`.

**Findings for the PO.**
1. **Criterion 63:** "a build before this slice skips it as newer" holds only before G3. Since
   G3 it is skipped silently (L4).
2. **Criterion 57:** Speed in the record is checked against 1 to 10,000 mm/s. The machine's Max
   speed applies on the page, as a check.
3. **Criterion 60:** if the demo shows that Design Space names layers by `id`, not by
   `inkscape:label`, PL16's tool part and this setting both move into the `id`. That is one writer
   change and a re-cut of the goldens.

## Note 2026-11-30: slices 6 to 8, GPGL, DXF and CutcutGo (Frage 417 A, 416 B, 502 open, default A)

Architect, 2026-11-30, for criteria 67 to 91. Everything is a **(Proposal)** unless it quotes a
criterion or an ADR.

**S5. Bumps for build-order rows 16 to 23** (S1; ADR 0097 §6). In build order after C5's 87,
fixed at each final PR: C6 **88**, E9 **89**, P6 **90**, E10 **91**, C7 **92**, P7 **93**, E11
**94**, P8 **95**. Record formats count per kind and are fixed: cutter 12 (P6), 13 (P7) and 14
(P8); embroidery 11 (E10) and 12 (E11); CNC 11 (C6) and 12 (C7). E9 changes no record. Each is
always written, as PL17, so a build before the slice skips every record of that kind saved after
it.

**PL26. GPGL** (criteria 67 to 75).
- **Sources:** Graphtec's GP-GL command reference is primary. The protocol notes in
  `fablabnbg/inkscape-silhouette`'s documentation add the Silhouette's commands. That project's code
  (GPL-2.0) is read as documentation and never transliterated (ADR 0097 decision 8). Command
  letters, the step, the axis order and the force and speed ranges are facts; `plan.md` records
  each with its source and version before the first golden.
- **Rejected: checking whether some files there say "or later" so code could be copied.** The
  writer is about 150 lines, and own code removes the question.
- **`write_gpgl.rs`** (new) writes the initialisation, then per operation the tool select, force
  and speed, the machine's knife compensation off, and the moves in whole steps, then the closing
  commands.
- **Units:** HPGL's `plotter_units` becomes `units_of(um, steps_per_mm)`, used by HPGL (40) and
  GPGL. The HPGL goldens stay byte-identical.
- **The step and the speed levels differ by machine.** The Silhouette's step is fixed, and the
  Graphtec's GP-GL step is a menu setting. The body therefore gains `gpgl: { step_um, speed_levels
  }`, set by each built-in, kept by a copy and shown in no field in P6 (finding 1).
- **Carriages:** the body gains `carriages` (1 or 2) and the operation `carriage` (`tool_1`,
  `tool_2`). `clamps.rs` (PL18) is generalised to take a slot and a tool per operation and return
  the load list and change points. The Maker 3 takes its slot from its fixed table, GPGL from the
  pick: one function, two callers, no trait.
- **Split first:** `operation_options.rs` (495 lines) splits before `carriage` is added.
- **Behaves as HPGL:** every `match` on `OutputFormat` is exhaustive, so each place that treats
  HPGL gets its `Gpgl` arm from the compiler (numbers shown, the kinds offered, the material tool
  names, the Test cut tool, Blade offset through `knife_path.rs`).
- **Reader:** `curvyo-cutter-core/tests/support/gpgl_read.rs`, test code.
- **Stores:** the profile copy's `output_format`, `carriages` and `gpgl`, and the operation's
  `carriage`. Bump **90**; cutter record **12** confirmed.
- **Budget** (criterion 75): confirmed, as criterion 44 (d). The writing is linear.

**PL27. DXF R12** (criteria 76 to 83).
- **`write_dxf.rs`** (new), an own string writer:
  - `HEADER` with `$ACADVER` `AC1009`, `$EXTMIN` and `$EXTMAX`;
  - `TABLES` with `LTYPE` `CONTINUOUS` and the `LAYER` table, so the layer colours hold;
  - `ENTITIES` with `POLYLINE` (`66` 1, and `70` 1 when closed), `VERTEX` and `SEQEND`, then `EOF`.
- **No handles:** R12 allows a file without them.
- **Numbers:** 3 fixed decimals, `-0.000` written as `0.000`. Lines end in CRLF, DXF's own
  convention.
- **Coordinates:** mm from the work area's bottom-left corner, Y up (`y = height - y_page`).
- **Layers:** names cleaned and made unique as criterion 78 says, colours Cut 1, Perforate 6,
  Draw 7.
- **Profile:** `OutputFormat::Dxf` hides the numbers, as Design Space does (`sets_numbers`).
- **Reader:** `curvyo-cutter-core/tests/support/dxf_read.rs`, test code.
- **Stores:** the profile copy's `output_format`. Bump **93**; cutter record **13** confirmed.
- **Budget** (criterion 83): confirmed.

**PL28. CutcutGo** (criteria 84 to 91; Frage 502 open, default A).
- **`write_cutcutgo.rs`** (new): the job's moves with the Left margin added to X, Z from the
  profile's fields, `F` as Speed x 60, flattened, with no arcs. `T0` and `T1` come from
  `clamps.rs`.
- **`gcode_text.rs`** (new, about 30 lines): `number`, `comment` and the 79-character rule. These
  lines duplicate `curvyo-cnc-core`'s `gcode/text.rs` by design.
  - **Why the copy:** cutter-core may not depend on cnc-core (ADR 0097 decision 2). Moving the lines
    into `curvyo-connector-core` would put two family crates on the protocol crate for 30 lines,
    which ADR 0097 §8 keeps them off.
  - **One checker:** both crates' goldens pass `curvyo-connector-core`'s line check as a
    dev-dependency (as `0161` CN4), so the two cannot drift in what a controller receives.
- **Profile:** the body gains `cutcutgo: { tool_up_z_mm, tool_down_z_mm, z_feed_mm_min,
  left_margin_mm }`, always written, as PL17's tools. Cutter record **14**.
- **The virtual GRBL** (criterion 87) splits in two tests:
  - **Positions:** a cutter-core test runs the pure responder (connector-core, a dev-dependency) on
    each golden, with the settings of criterion 87 (laser mode off), and compares the traced
    positions with the job's moves within 0.001 mm.
  - **Completion:** the connector's end-to-end test of `0161` criterion 19 streams the same files to
    `Done { Completed }`. It reads them by path, with no crate dependency.
- **Source:** CutcutGo's documentation and source are read for facts only (units, steps, origin).
  It is GRBL-derived firmware (GPL-3, as GRBL), and nothing is copied; the G-code is ours.
- **Frage 502:** with B or C nothing here is built, and bump 95 and record 14 are not taken. P6 and
  P7 do not depend on it.
- **Stores:** bump **95**. **Budget** (criterion 91): confirmed.

**Central files.**
- **P6:** `curvyo-cutter-core/src/write_gpgl.rs`, `clamps.rs`, `profile.rs`, `profile_file.rs`,
  `builtins.rs` and `operation_options.rs`; `curvyo-editor-wasm/src/session/plotter/operations.rs`.
- **P7:** `curvyo-cutter-core/src/write_dxf.rs`, `builtins.rs` and `profile_file.rs`.
- **P8:** `curvyo-cutter-core/src/write_cutcutgo.rs`, `gcode_text.rs`, `profile.rs` and
  `profile_file.rs`.

**Findings for the PO.**
1. **Criterion 74:** the GPGL step and the speed levels differ between the Silhouette and the
   Graphtec, whose step is a menu setting. Record 12 also stores `gpgl: { step_um, speed_levels }`,
   set by each built-in and not shown as a field in P6.
2. **Criterion 87:** the end-to-end run proves completion; the 0.001 mm position check runs on the
   pure virtual GRBL in cutter-core.

## Note 2026-12-01: slices 9 and 10, send and weeding (Frage 499 A)

Architect, 2026-12-01, for criteria 92 to 113. Read against the code at `8a401200`
(`curvyo-connector-core/src/{assembly,config,handshake,message}.rs`,
`curvyo-connector-io/src/{controller,serial_link,supervisor}.rs`, the GPGL goldens). Everything is
a **(Proposal)** unless it quotes a criterion or an ADR.

**S6. Bumps for build-order rows 24 to 32** (S1; ADR 0097 §6). The project is at 95 on the branch
and on `main`. In build order, fixed at each final PR: E12 none, P9 none (PL30, finding 1), C8,
C9 and C10 none, E13 **96**, E14 **97**, P10 **98**, C11 **99**. No record format changes in these
rows: the cutter record stays 14. If the PO keeps Flow control in the profile (finding 1), P9
takes 96 and cutter record 15, and the later numbers move up by one. The connector's
`CONFIG_FORMAT` goes from 1 to 2 with P9 (PL30); that is the connector's file, not the project.

**PL29. Protocol 1** (criteria 94 to 96; ADR 0097 §8). Every connector protocol change on this
branch is protocol 1, defined here once and fixed at the final PR, so C8 adds nothing on the wire
beyond its new commands (`specs/0161-cnc-output/adrs.md` CN40).
- **Job:** `SubmitJob` and `Job` gain `dialect` (`gcode`, `hpgl`, `gpgl`) and, for `gcode` only,
  `mode` (`laser`, `spindle`). Both are required in protocol 1. Laser jobs are `gcode`/`laser`;
  CNC and CutcutGo jobs are `gcode`/`spindle`. `mode` is in P9 because the connector-side refusal
  of `0161` criterion 101 needs it, and CutcutGo already sends in spindle mode here.
- **ControllerInfo** gains `dialect` and, for `gcode` controllers, `mode`. `grbl-serial` and `fake`
  report `gcode` and `laser`, or `spindle` with `--spindle` (C8 adds the config key).
- **Refusal:** the app checks dialect and mode before it offers Send (the causes of criterion 95
  and `0161` criterion 101). The connector checks them in `SubmitJob`, before assembly, and answers
  `Rejected` with the new reasons `DialectMismatch` or `ModeMismatch`. The job list does not change.
- **Bytes:** the assembly's byte rule depends on the dialect. `gcode` and `hpgl` stay as built
  (0x20 to 0x7E, LF, CRLF). `gpgl` also takes 0x03 (ETX), which ends every GPGL command in our
  goldens. JSON carries it as `\u0003`, and the hash and size are over the text as built.
  - **Rejected: a base64 payload.** It changes the chunk and size rules and the hash input for
    every dialect, re-cuts every laser message golden, and makes the job log unreadable.
  - **Rejected: GPGL ended by LF.** The goldens and the sources of criterion 70 end commands with
    ETX, and a writer change would break criterion 101.
- **Line = command:** `Progress.line` and `lines` count commands. A command ends at LF for `gcode`
  and `hpgl` (the HPGL writer writes one command per line) and at ETX for `gpgl`. The job list,
  the job store and the progress bar stay as built. A restart from a line (`0118`) is offered for
  `gcode` only, so `restart_line` is absent for the others.
- **Handshake:** the close text is formatted from `PROTOCOL_VERSION` ("This connector speaks
  protocol 1."). The app reads N from an `UnsupportedProtocol` message: below its own it shows
  criterion 94's words; above it shows "This connector is newer than the app. Update the app." (finding
  4). Protocol 0's text is fixed, so this works against every connector out there.
- **Goldens:** `curvyo-connector-core/tests/fixtures/messages/` gains or re-cuts `SubmitJob`,
  `ControllerInfo` and `Rejected`.

**PL30. `hpgl-serial`** (criteria 93, 97).
- **Config:** `[controller] kind = "hpgl-serial"` takes `port`, `baud` (default 9600, the common
  rate of HPGL cutters) and **`flow_control`** (`xon-xoff` or `rts-cts`, default `xon-xoff`). Flow
  control is set in the connector configuration, not in the profile, because the connector opens
  the port at its start, before any job, as it does with `baud` (`0127`). Criterion 92's pick in
  the Machines tab and criterion 102's stored field therefore go (finding 1). `curvyo-connector-ctl`
  and the launch of `0169` offer it next to the baud.
- **`CONFIG_FORMAT` 2:** `ConnectorConfig` and `ControllerConfig` are `deny_unknown_fields`, so an
  older connector refuses the new kinds and keys anyway. Format 2 makes that refusal read "written
  by a newer version" instead of an unknown-field error. Format 1 files read unchanged. A connector
  that cannot speak protocol 1 is unusable with this app in any case.
- **Controller:** `curvyo-connector-io/src/hpgl/controller.rs` is pure (bytes and time in; events,
  bytes and notices out), the third `Controller` implementation. It hands the link chunks of at
  most 64 bytes, cut at command ends where a command fits. It reads XOFF (0x13) and XON (0x11) from
  the port itself: after XOFF it starts no new chunk until XON. RTS/CTS is the OS's job:
  `serialport` `FlowControl::Hardware`, set by the link, and the controller never sees CTS.
- **Pause, Resume and Stop** follow criterion 97: Pause takes effect at the next command end; Stop
  drops the rest and writes `;PU;`.
- **Done:** the link reports "drained" after `flush()` (tcdrain) of the last chunk. A lost port
  gives `Done { Failed }` with "Cutter disconnected".
- **Link:** `serial_link.rs` serves GRBL and HPGL. Its settings gain the flow control, and it
  stays the only module that touches a port.

**PL31. `gpgl-usb`** (criteria 93, 98).
- **Dependency:** `nusb` (Apache-2.0 OR MIT, pure Rust, ADR 0097 §12), the newest 0.2 release
  pinned exactly when it is added, behind the `usb` feature of `curvyo-connector-io`. The feature
  is in `curvyo-connector-server`'s defaults on Linux, macOS and Windows. `cargo deny` must pass.
- **Link:** `curvyo-connector-io/src/usb_link.rs` sits beside `serial_link.rs` and is the only
  module that touches USB. One thread does bulk OUT and IN with nusb's blocking `wait()`. The
  device is the configured `device` (vendor:product) or the first of the ids recorded in `plan.md`.
  - **Linux:** the Silhouette enumerates as a USB printer, so the link detaches `usblp` when it
    claims the interface.
  - **Windows:** the device needs the WinUSB driver (finding 5).
- **Controller:** `curvyo-connector-io/src/gpgl/controller.rs` is pure, the fourth `Controller`
  implementation. It polls with ESC ENQ and writes while the device reports ready or moving, as
  criterion 98 says. The status bytes and their words come from `plan.md`, from Graphtec's GP-GL
  reference and the protocol notes of PL26.
- **No transport trait.** The controller is pure, so its tests need no transport double.
  Criterion 100(b) is met with a scripted GPGL device in
  `curvyo-connector-io/tests/common/gpgl_device/`, fed through the hub's read/write seam as
  `tests/common/grbl_sim` feeds GRBL. `usb_link.rs` has no test without hardware, like
  `serial_link.rs` without a port (finding 2).
  - **Rejected: a `UsbTransport` trait with nusb and a double.** §5 would allow it, but it adds a
    seam the hub already has, and it would test only the 30 lines of nusb calls.

**PL32. Fake devices and tests** (criterion 100).
- **HPGL fake:** a pure responder in `curvyo-connector-io/tests/common/hpgl_device/` (bytes and its
  own time in, bytes out). It records every byte, sends XOFF after N bytes and XON after T of its
  own time. `examples/hpgl_fake.rs` serves it on a pseudo-terminal with the wall clock for the
  demo, as `grbl_virtual` does.
- **End to end over the pty:** each `cutter_*.plt` golden arrives byte-identical with XOFF at 256
  bytes. Waiting for completion is bounded by a timeout, with no sleeps.
- **On the pure controller:** the XOFF bound (no new chunk after XOFF, so at most the 64-byte
  chunk in flight; finding 3), Pause at a command end, and Stop's `;PU;`.
- **RTS/CTS:** only its mapping to `FlowControl::Hardware` is tested. A pty has no CTS line, and
  the customer has no cutter (finding 3).
- **GPGL** goldens go through the scripted device with three not-ready polls. `cutter_cutcutgo_cut_draw.nc`
  runs on the virtual GRBL in spindle mode.

**PL33. Plotter pages that send** (criteria 92, 96, 99).
- **Connection group:** the laser's and the CNC's, one implementation, shown for HPGL, GPGL and
  CutcutGo machines.
- **Send:** goes through `0125` with the file builder of criterion 75, so the sent bytes equal the
  exported bytes, and one test compares them.
- **Footer:** shows Start/Resume, Pause, Stop and the job list. The footer's control set is chosen
  by the page's family, as C6 made it for CNC.
- **Budget** (criterion 103): confirmed. The 1,000-item build is criterion 75's. The connector cost
  per MB is the chunking plus the job log.

**PL34. Weeding** (criteria 104 to 107, 109 to 111).
- **Module:** `curvyo-cutter-core/src/weeding.rs`, pure. It takes the operation's designs (the
  outlines of each top-level item or group, stroke excluded) and its settings, and returns the
  weed lines and boxes as cut paths.
- **Boxes:** each design's bounding box grown by Margin. Boxes that overlap or touch, within
  0.001 mm, are merged into their union's bounding box, repeated until none overlap: a union-find
  pass, repeated while a merge happened.
- **Lines:** horizontal and vertical lines at Spacing, the first at half a Spacing. Each is
  clipped to the box's inside minus the union of the parts grown by Gap (offset and boolean in
  `curvyo-geometry-core`, `i_overlay`). Pieces shorter than 2 mm are dropped.
- **Cache:** each design's grown outline is cached by its geometry and Gap. An edit of one design
  recomputes its outline, its merged box and that box's lines only. A Spacing change recomputes
  the lines only.
- **Not items.** The paths are made in the job builder that the file and the Operations view share
  (`0029` criterion 9), after the parts' nearest-next order: parts, then lines, then boxes.
- **Budget** (criterion 113): confirmed under that cache.

**PL35. Depth** (criterion 108).
- **Stored:** the Cut operation gains `depth` (`kiss`, `through`) and `through_pressure_pct`.
  Writing Cut through replaces Pressure by Through pressure before the force mapping each writer
  already has: HPGL `FS`, GPGL force.
- **CutcutGo** writes Tool down Z minus 0.5 mm.
- **Design Space:** the label rule of criterion 60.
- **DXF:** no pick (`OutputFormat::Dxf` hides numbers, PL27).

**PL36. What P10 stores** (criterion 112). Bump **98** (S6). The fields are option keys of the
operation, as the built Cut options are (`operation_options.rs`), with the names of criterion
112. ADR 0033 §1's one register per parameter holds, so `weeding` is a key prefix, not one JSON
value: `weeding_box`, `weeding_margin_mm`, `weeding_lines`, `weeding_direction`,
`weeding_spacing_mm`, `weeding_gap_mm`. An absent key reads as its default. The damaged-variant
rules are criterion 112's.

**Central files.**
- **P9:**
  - `curvyo-connector-core/src/{message,assembly,handshake,config}.rs`;
  - `curvyo-connector-io/src/{hpgl/controller.rs,gpgl/controller.rs,usb_link.rs,serial_link.rs,supervisor.rs}`;
  - `curvyo-connector-io/Cargo.toml` and `Cargo.lock` (`nusb`);
  - `curvyo-editor-wasm/src/session/plotter/` (send and footer).
- **P10:** `curvyo-cutter-core/src/{weeding.rs,job_assemble.rs,operation_options.rs,write_hpgl.rs,write_gpgl.rs,write_cutcutgo.rs}`.

**Findings for the PO.**
1. **Criteria 92 and 102:** Flow control belongs to the connector configuration (PL30), not to the
   Machines tab or the profile copy. With that, criterion 102's bump, cutter record 15 and its
   golden go. If it stays in the profile, the protocol must carry it per job and the connector must
   reopen the port per job, which is more code for no gain.
2. **Criterion 100(b):** read it as "a scripted GPGL device at the hub's seam". No transport trait
   (PL31).
3. **Criterion 97:**
   - "At most one more byte after XOFF" cannot be met above the OS. Read it as "no new chunk after
     XOFF, at most the 64-byte chunk in flight".
   - The CTS part is tested only as the port setting (PL32).
   - "Counts progress in bytes" reads "in commands" (PL29).
4. **Criterion 94:** add the newer-connector case: "This connector is newer than the app. Update
   the app."
5. **Criterion 93:** on Windows a Silhouette needs the WinUSB driver for `gpgl-usb` (for example
   installed with Zadig). The connector's start message names this when the device is found but
   cannot be claimed.
6. **Criterion 95:** `DialectMismatch` (and `ModeMismatch` for `0161` criterion 101) are reasons of
   `Rejected`, the existing job refusal message, not new `Error` codes.
