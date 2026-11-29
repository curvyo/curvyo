# ADRs for Burns: path, stroke or both (`0166`)

Architect, 2026-11-28. Covers criteria 1 to 22 of `specification.md` (revision of 2026-11-28 with
the answers to Fragen 464 to 469), both slices. **No new ADR, no new crate, no new dependency.**
One `format_version` bump for the story (B10). The decisions are amendments by note to the ADRs
below, the way `0139` (adrs L1 to L14) amended ADR 0046, 0056 and 0064. Everything is a
**(Proposal)** unless it quotes an ADR, a criterion or a customer answer (Fragen 464 A, 465 B,
466 A, 467 B, 468 A, 469 A).

## ADRs this feature depends on or amends

- [ADR 0046](../../docs/adr/0046-laser-operations-record.md) §2 to §4, §7, §8 (membership keys,
  nearest rule, sweep) and its `0139` note. **Amended by B3:** a fourth item record family
  `burn.<key>`, swept, copied and removed exactly like `tabs.`, `path_own.` and `entry.`.
- [ADR 0056](../../docs/adr/0056-laser-operation-tools-in-the-project-file.md) §6 (`op_options`).
  **Amended by B2:** one key `burn` on Cut, Cut-out, Score (slice 1) and Engrave, Engrave +
  Outline (slice 2); Image refuses it as `KeyOnKind` (ADR 0069 §13).
- [ADR 0064](../../docs/adr/0064-laser-job-builder-and-output-writers.md) §1 (input), §2
  (determinism), §5 (order), §6 (hatch), §9 (plan cache), §10 (views). **Amended by B4 to B9.**
  The moves, writers, Timeline, Frame and bed check are unchanged: they read burn moves.
- [ADR 0053](../../docs/adr/0053-editable-curves-and-width-profiles.md) "manufacturing output
  keeps the centre line" (with `0110` OUTPUT A, criterion 6). **Amended by Frage 465 B:** the
  centre line burns when Burns is Path; a width-profile path's built-in default is Stroke. Not a
  new decision of mine: the customer's answer, recorded as an amendment note (B13).
- `0085` adrs decisions 1 to 3 (the stroke outline kernel, Stroke to path): reused, not changed
  (B4). ADR 0069 / `0123` (Image): untouched. ADR 0016 / `0057`: all-or-nothing own register.

## Feature-local decisions

**B1. Crate placement and dependency direction.** The stroke kernel already lives in
`curvyo-geometry-core` (`stroke_outline`, `variable_stroke_outline`), which `curvyo-laser-core`
may call. But the *object-level* rule of what a leaf's stroke is (which outlines are stroked,
evaluated Spiro, width profile via the session's artwork memo, text per glyph, markers) lives in
`curvyo-ui-core`, and `curvyo-ui-core` depends on `curvyo-laser-core`: laser-core can never call
it. Options: (a) laser-core reads styles and calls the geometry kernel itself; (b) the session
builds the stroke area with the same ui-core function Stroke to path uses and hands laser-core
plain outlines. **(b)**: (a) would be a second object-level implementation (criterion 11 forbids
it), would put style, text layout and Spiro evaluation into laser-core and cannot reach the
artwork memo. Placement:
- `curvyo-ui-core`: new `stroke_area.rs` ("The area a leaf's stroke paints, as closed outlines
  in document space."), `pub fn stroke_area(object, outlines, artwork, markers) ->
  Result<Option<Vec<Vec<OffsetAnchor>>>, StrokeOutlineError>`. A refactor commit first makes
  `plan_stroke_to_path_with_artwork` (`outline_of`, the width-profile branch, `walk_text`) and
  `stroke_outline_anchors` (SVG export) call it; the 0085 goldens and `stroke_to_path_parity.rs`
  pass unchanged. One function, three callers.
- `curvyo-laser-core`: `operation_burn.rs` (the `Burn` value, the key, the item register codec,
  the built-in default, the resolve), the plan changes (B5 to B7), two gate causes (B8).
  `job_plan.rs` is at 471 lines: a behaviour-preserving commit first moves `leaf_units`,
  `push_line`, `leaf_shape`, `hatch_unit` to `job_plan_leaf.rs`.
- `curvyo-document-core`: `BURN_PREFIX` in `operation_records.rs`, the version paragraph.
- `curvyo-editor-wasm`: `session/stroke_areas.rs` (the memo, B9), `session/output/leaf_burn.rs`
  (per leaf: resolve Burns, fetch the stroke area, map it to page mm; `input.rs` is at 516 lines
  and must not grow), the look change (B11). The frontend only draws and forwards.
- `curvyo-generators-core`: not touched.

**B2. Operation value.** `op_options.burn`: `"path"`, `"stroke"`, `"both"`; absent = **unset**
(each item uses its built-in default). A picked value is always written, Path included: unset
and Path differ (Path on the row also turns a width-profile path to its centre line), so
"written only where it differs" (criterion 20) applies to *absent*, not to Path (spec issue 3).
`OperationOptions` gains `burn: Option<Burn>` (stays `Copy`, `Hash`); `to_value` writes it only
when `Some`, so every existing map is byte-identical (criterion 2). `OptionEdit::Burn(Option<Burn>)`
is one "Edit settings" step (criterion 4). Damage per ADR 0056 §6: another value or type reads
the whole map as damaged settings; the key on a kind that does not take it is `KeyOnKind`.
`fn takes_burn(kind)` is the one predicate: slice 1 Cut, Cut-out, Score; slice 2 adds the two
Engrave kinds. A slice-1 build meeting `burn` on an Engrave reads damaged settings (runs
nothing, never a wrong shape), so slice 2 needs no format number.

**B3. Item value: `burn.<key>` on the operation node.** `<key>` as `0139` L3 (the nearest
rule's target; clones, clone members, placed-page members, detached parts). Value: one of the
three strings. Present = own, absent = the operation's (all-or-nothing, `0057`); "Back to the
operation's" deletes it. Lifetime: L4 of `0139` verbatim (sweep under `member_keys_may_exist`,
removed with the membership, deleted items and operations take it; copies as the other three
families). Damage: any other value makes that item run nothing in that operation, counted in
`DamagedSettings`, kept and saved back (`0139` L3). On a kind that does not take Burns the
register is ignored and kept (as `tabs.` on a Score today).

**B4. The built-in default and the resolve: one place each.** In `operation_burn.rs`:
```rust
pub const fn built_in_burn(kind: OperationKind, profiled_stroke: bool) -> Burn
pub fn burn_of(own: Option<Burn>, operation: Option<Burn>, built_in: Burn) -> Burn
```
`built_in_burn` returns Stroke iff `takes_burn(kind)` and the leaf is a path with width points
that draws a stroke (`draws_stroke`), else Path. Restoring Frage 465 A is one line (return
Path); nothing else changes, not the pick, the geometry or the format. `burn_of` is the nearest
rule of `0101` criterion 12 (own, operation, built-in). The session passes `profiled_stroke`
from the leaf snapshot; the look table (B11) and the job input call the same two functions.

**B5. Job input (amends ADR 0064 §1).** `LeafInput` gains `stroke: LeafStroke { burn: Burn,
outlines: Option<Arc<[LeafOutline]>> }`; `CutOutItem.leaves` becomes `Vec<CutOutLeaf {
outlines, stroke }>`. The session fills `outlines` only when `burn != Path` and the stroke has
area, in page mm (the area is made in the leaf's document space, then mapped by the leaf's page
map, as `leaf_geometry` maps anchors; for a scaling placement at `0.01 mm / scale` as
`placement_source_tolerance`). The stroke is made from the leaf's **job** outlines
(`job_subpaths`, so a `job: false` part never burns, ADR 0091 P6), markers off (`0018` Q5).
`LeafGeometry` keeps its three variants: a field, not a fourth variant, because a stroke is
orthogonal to Outlines / Gradient / Image. Burn Path with `outlines: None` takes today's code
path unchanged: the guard of criteria 2 and 3.

**B6. Outline references and the cut path step (amends ADR 0064 §5, `0139` L3, L7).** A unit's
outline becomes `OutlineRef { set: OutlineSet::{Path, Stroke}, index: u32 }`, ordered Path
before Stroke (the outline-index tie-break of ADR 0064 §2 keeps today's order). Stored text:
`"<n>"` for a path outline (unchanged), `"s<n>"` for stroke loop n, `"<path>:s<n>"` below the
target. Loop order is the kernel's `canonical` order (smallest node, then larger area first),
deterministic. A reference that names no current loop is ignored and kept (L3), as for a path
edit (spec issue 2). Cut-out contours keep `"<n>"`: the union already contains the stroke.
Stroke loops are closed paths for everything in `0139`: nesting (`job_nesting.rs`, holes negative
so inner first), automatic and own tabs, Skip inner shapes, leads with the waste side by depth
parity and shoelace sign, overcut, start points; open-path rules never apply to them. Tabs,
leads, overcut and start exist on Cut and Cut-out only, not Score (spec issue 6).

**B7. What each kind runs (amends ADR 0064 §6).** Per leaf: the path set (today) when Burn is
Path or Both, the stroke set when Stroke or Both. Cut, Score: lines of each set. Cut-out: the
union (+ margin) of each leaf's selected areas; holes never run, as today (spec issue 1). Engrave:
one `hatch_unit` per set, never merged (Frage 467 B): the stroke rings by the nonzero rule
(outer positive, holes negative, so a ring's hole stays empty; criterion 14), the fill's rings as
today; overlap burns twice. Engrave + Outline: those hatches in the main run, the closed loops of
each selected set traced in the outline run. A leaf with Burn Stroke and no stroke area burns
nothing in that block (Frage 469 A); with Both it burns its path only.

**B8. Checks.** Two warn `Cause`s in `job_gate_cause.rs`, counted in the plan, words in
`job_gate_text.rs` (the UX notes fix them): `NoStroke` (criterion 9: items whose Burn is Stroke
without a stroke area, an image's or placed page's frame included) and `SmallStrokePieces` (Frage
468 A: in Cut and Cut-out, items with an outer stroke loop whose box's longer side is under
`MIN_PIECE` 1 mm, the constant of `0139` L10).

**B9. Cache, fingerprint, budgets (criteria 13, 22).** `session/stroke_areas.rs` memoises the
document-space area per leaf id on the exact source snapshot (geometry and stroke style compared
by value) and tolerance, LRU 8 per id, retained to the page's leaves: the `WidthOutlines` pattern;
a width-profile leaf reads the existing `width_artwork` memo, so canvas, Stroke to path and job
share one result. `plan_fingerprint` hashes every leaf's `burn` and its stroke outlines with
`geometry_hash` (and per Cut-out leaf), so no plan with an old stroke is served. A style-only
edit (width, cap, join, dash, profile) changes the leaf snapshots that key `leaf_geometries` and
the job key: the implementer pins that with one test. Budgets, thread CPU, release builds:
(a) `curvyo-editor-wasm/tests/job_builder_budget.rs`: 200 items of 20 nodes with stroke loops
precomputed, Burns Stroke, build within **3 x** the same job with Path and at most **60 ms**;
(b) new `curvyo-editor-wasm/tests/stroke_burn_budget.rs`: the session's page job of those 200
stroked items cold within **400 ms** (one-off, as `0085` ac29c's 500 ms), and after a power edit
(memo warm, plans cached) within the **16 ms** of `0029` 36 (d). The implementer measures (a)
and (b) first; a miss comes back to me before any limit changes.

**B10. Format: `format_version` = next free at merge.** main is at 70 (2026-11-28); the unmerged
`story/machine-families` branch already numbers 70 to 72 for itself and will take 71 to 73 on
rebase, so this story is 71 if it merges first, else the next free one. Why a bump: a build of 70
reads `op_options.burn` as an unknown key (operation runs nothing), ignores `burn.<key>`, and
burns a width-profile path's centre line where this build burns its stroke (465 B): wrong laser
output, refused by version (ADR 0033 §7, ADR 0065 §4; criterion 21). No migration, nothing
written on open (criterion 3). Goldens in `curvyo-document-core/tests/fixtures/`:
`laser_burn_v<N>.curvyo` and `laser_burn_damaged_v<N>.curvyo` (a bad operation value, a bad item
value), read through the laser-core codec as `0139` L6 does. Merge note: machine-families adds
`air` to the same `op_options` code (`key_on_kind`, `to_value`); keys do not collide.

**B11. Views (amends ADR 0064 §10; criteria 17, 18).** Today `draw.rs` expands every profiled
path (`push_width_expanded`) before `operation_looked_artwork` restyles, so the look paints fill
plus outline. New rule: when the operation look applies (Operations view on, or the Toolpath),
a leaf the look table holds is **not** expanded; the look draws, per operation look, the leaf's
**burn shapes** from the same memo the job reads: Path the leaf with width points cleared (its
centre line or closed edge), Stroke one closed path of the stroke area under the leaf's id, Both
both; restyled in the kind's look, hatch for the Engrave kinds over each shape (so the Both
overlap shows twice). `LookTable` resolves Burn per (leaf, operation) with `burn_of`; a leaf
with Stroke and no stroke area takes `KindLook::muted` in that operation. The normal view, the
Not assigned look and placed pages outside the look keep the expansion (criterion 18). The
Toolpath draws the moves; `toolpath_artwork` drops looked items by id, which covers every copy.
`placed_artwork` / `looked_placed_members` follow the same rule. Criterion 17's test compares the
burn shapes' anchors, flattened as the job flattens, with the burn moves within 0.01 mm.

**B12. Determinism and tolerances.** Stroke areas at 0.01 mm (`BOOLEAN_TOLERANCE` for constant
strokes, the artwork's 0.01 mm for profiles: Stroke to path's own values, so criterion 11 is exact
by construction), then the job's 0.0095 mm flatten and µm rounding. Against the exact stroke
edge a curve may deviate 0.0195 mm; lines, miters and arcs of the kernel are exact, so criteria
7, 8, 14 to 16 hold at their tolerances. The kernel uses kurbo `hypot` (platform libm), so native
and wasm32 can differ at a µm rounding boundary, the exposure the Cut-out margin already has. The
new GRBL goldens test (`burn_goldens.rs`, laser-core, outlines from the geometry-core kernel with
the same shape and tolerance) is written to run under `--target wasm32-unknown-unknown` like
`adjust_goldens.rs` (ADR 0073 §1); if CI cannot run it in this PR, a technical-debt entry "No
native-versus-wasm golden of stroke burns" with an issue link. No `HashMap` iteration reaches
output; ties per ADR 0064 §5 with `OutlineRef` order.

**B13. Amendment notes in the story PR** (text proposed): `0101` criterion 24: "*Amended by
`0166` (2026-11-28): except through Burns; a width-profile path's built-in Burns is Stroke
(Frage 465 B).*" `0110` OUTPUT A and criterion 6: "*Amended by `0166`: the centre line burns when
Burns is Path; the stroke outline is the built-in default.*" `0029` criterion 22: no words change
(stroke loops are closed paths). ADR 0046, 0053, 0056, 0064 Status lines: "Note (`specs/0166`
adrs.md, 2026-11-28): ..." naming B3, Frage 465 B, B2, B5 to B11.

**B14. Brushes (`0033` stage 1, later).** A brush plugs in inside `stroke_area` (its stroke area
is the union of its pieces) and `built_in_burn` (Stroke for a brush, keeping `0033` criterion 10);
the setting, the job input, the references and the format do not change. No third setting.

## Spec issues (for the product owner; each with a Proposal)

1. The Cut-out row of the table says every stroke loop is cut; Cut-out cuts the outer contour
   of the item's union only. Proposal: "the outer contour (+ margin) of the union of the selected
   areas; holes never run, as today".
2. "A changed stroke or width profile drops them as a path edit does": a path edit keeps
   `0139` records by fraction. Proposal: "a reference to a stroke loop that no longer exists is
   ignored and kept, as for a path edit" (B6).
3. Criterion 20 "an explicit Path is written only where it differs from that default": on the
   operation unset and Path differ. Proposal: absent = unset; a picked value, Path included, is
   always written (B2).
4. A width-profile path with the stroke off, or whose stroke has no outline (zero length, out of
   range): Proposal: stroke off gives built-in Path (B4); no outline counts as no stroke
   (criterion 9, burns nothing, warn).
5. Criterion 11 vs markers: Stroke to path includes markers, the job never burns them.
   Proposal: criterion 11 names items without markers.
6. Criterion 12 tabs, leads, overcut and start points exist on Cut and Cut-out only (`0139`),
   not Score. Proposal: say "on Cut and Cut-out".
7. Criterion 9 also hits an image's frame and a placed page's frame in a line kind set to
   Stroke (no stroke). Proposal: state it; they burn nothing and count in the warn.
8. Criterion 22 names one file; the stroke area is built in the session. Proposal: the two cases
   and limits of B9.
9. Frage 468's warn "pieces under 1 mm" is undefined. Proposal: Cut and Cut-out, an outer stroke
   loop whose box's longer side is under 1 mm (B8).
10. Fixture names `burn_v71.curvyo`: the number is the next free at merge (B10), possibly not
    71. Proposal: `laser_burn_v<N>.curvyo` in `curvyo-document-core/tests/fixtures/`.
