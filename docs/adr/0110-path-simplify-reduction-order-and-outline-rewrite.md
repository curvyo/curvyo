# ADR 0110: Path simplify and smart reduction in `curvyo-geometry-core`, a nested removal order, and in-place outline rewrites in `curvyo-document-core`

**Status:** Accepted 2026-12-05 (architect, slice 3a built); number 0110 reserved (next free after 0108;
0099 to 0104 stay the machine families'). Not `needs-customer`: no new crate, no new dependency, no
`format_version` change, nothing leaves the machine, no learned model (Frage 530 default A). Spec
`specs/0172-node-edit-overhaul` slices 3 and 4 (and the write of slice 2), written against its Draft
`specification.md` of 2026-12-05 and `main` at `5e2279113`. Extends
[ADR 0003](0003-geometry-kernel-booleans-offsetting-vcarving.md) (the kernel owns curve fitting),
[ADR 0095](0095-pencil-stroke-pipeline-pen-samples-to-a-fitted-centre-line-with-a-width-profile.md)
decision 5 (the shared piece fit of `cubic_fit`, reused, not changed). Uses
[ADR 0029](0029-live-pattern-fill.md) §5 (`libm` for bit-identical maths) and
[ADR 0011](0011-workspace-and-crate-layout.md) (crate direction: `geometry-core` depends on
`document-core`, never the reverse).

## Context

The Node tool has no simplify. The pieces exist but are private or narrow:
`geometry-core::cubic_fit` (`pub(crate)`: `fit_piece`, `fit_piece_between`, `cleaned`, `strays`,
`safe_fit::simplify`) fits Béziers to a corner-free run of points; `outline_refit::refit_outlines`
(public) refits **closed** rings only, finds corners on flattened points at a fixed 60 degrees, may
start a ring at a corner instead of its first node, and skips rings that are not polylines or dense
(`wants_refit`). `ui-core::pen_tool::freehand::simplify` is a Douglas-Peucker on node positions that
drops handles. `document-core::reversed_anchors` reverses a node list. There is no command that
rewrites the outlines of existing paths in place for many paths in one commit; `replace_stretch`
does it for one stretch of one outline, `replace_with_path` mints a new object. `document-core`
cannot call `geometry-core` (the dependency runs the other way).

The spec asks for: a tolerance simplify (two-sided distance at most the tolerance, corners by a
turning angle kept exactly, ends and a closed path's first node fixed, never more nodes, compounds
per outline with no new crossings); a smart reduction with an amount slider whose survivor sets are
nested, deterministic on desktop and wasm, corner-protected, with a deviation readout; both with a
live preview, no document write before Apply, one undo step, and 100 000 nodes without blocking the
UI thread.

Options considered (rejected in one line each):

- **Where the geometry lives:** A, a new public module family in `curvyo-geometry-core` over the
  existing `pub(crate)` fit (chosen). B, extend `refit_outlines`: its corner rule, its start
  rotation and its refit gate are what Blob merges and brushes rely on; changing them changes their
  goldens. C, reuse `freehand::simplify`: drops handles, so a curve path loses its shape; in ui-core.
  D, a new crate: one consumer, `CLAUDE.md` §5.
- **Where the command lives:** A, geometry in `geometry-core`, selection walk and id minting in
  `ui-core`, one write command in `document-core` (chosen). B, `simplify_paths` inside
  `document-core` as the spec suggests: impossible without a dependency cycle.
- **Smart model:** A, greedy removal by a deviation-area cost with corner classes, one order per path,
  the slider replays a prefix (chosen). B, re-run a tolerance simplify per slider position (bisection
  on the tolerance): survivor sets are not nested, so the slider reshuffles nodes (criterion 65
  fails). C, a learned model: Frage 530, out of scope.
- **Not blocking the UI:** A, resumable jobs in `geometry-core` stepped by the session with a work
  budget (chosen). B, the centre-line worker pattern (ADR 0063 amendment W): a wire format, a second
  wasm memory and a generation protocol for a case (100 000 nodes) the slice-able job already
  covers; still open later, because a worker would call the same job until done.

## Decision

1. **Modules (`curvyo-geometry-core`, no new crate, no new dependency).**
   - `node_turn.rs`: the turning angle of a node (incoming against outgoing tangent; a zero handle
     takes the chord to its neighbour) and whether it is a corner at an `Angle`. One rule for slices
     3 and 4 and for the spec's 35 degrees default; `outline_refit`'s point-based 60 degree rule
     stays as it is.
   - `path_simplify.rs` (slice 3, public): `simplify_outlines(outlines, SimplifyOptions { tolerance:
     Tolerance, corner: Angle }) -> Vec<Simplified>` and the resumable `SimplifyJob` it is built on
     (`new`, `step(units) -> Progress`, `finish`).
   - `path_reduce/` (slice 4, public): `ReductionJob` (`new(outlines of one path, keep_corners:
     Option<Angle>)`, `step`, `finish -> ReductionOrder`), `ReductionOrder::{len, reachable,
     outlines_at(k), corners_removed(k)}`, and `span_fit.rs`, the single-cubic fit of one stretch
     with fixed end tangents.
   - Input is `(Vec<OutlineTriple>, closed)` per outline in document space; output is per outline
     `Unchanged` or a node list whose items carry `source: Option<usize>` (the index of the original
     node they are, for kept ids), point, handles and `corner: bool`. `cubic_fit` items needed by the
     new modules stay `pub(crate)`; nothing in `cubic_fit` or `outline_refit` changes behaviour.
2. **Simplify (slice 3).** Per outline: cut at corner nodes (decision 1), at the ends of an open
   outline and at a closed outline's first node; fit each run from its flattened source (flatten at
   0.05 times the tolerance) with `fit_piece_between` at 0.9 times the tolerance, smooth seams with
   forced tangents; check each run's fit **both ways** against its source within the tolerance minus
   the flattening error, else cut the run at its middle source point and refit, and after three cuts
   keep the run's original nodes. Then the outline guards of `outline_refit` apply, reused through
   `outline_refit::crossings::crossing_nodes` (already `pub(crate)`; it treats every ring as closed,
   so it gains a per-ring `closed` flag, with `refit_outlines` passing `true`): an outline that crosses where it
   did not, turns over, moves its area by more than tolerance times length, or does not lose nodes,
   is `Unchanged`. A run longer than 2 000 source points is cut at fixed point counts with forced
   tangents (a seam node), so a job step is bounded and the result does not depend on the budget.
3. **Smart reduction (slice 4): the cost model.** One order per path, all its outlines in one heap.
   The cost of removing node i between its current survivors p and q is the **deviation area** in
   mm²: the integral of the distance between the **original** stretch p..q (never the current refit,
   so costs do not drift) and the single cubic `span_fit` puts through p and q with p's outgoing and
   q's incoming original tangent, least-squares arm lengths on chord-length parameters and two
   Newton reparametrisations (negative or degenerate arms fall back to a third of the chord). Every
   original segment is sampled at a fixed 8 points, so the cost of a step is bounded and
   deterministic. Key: `(class, cost, original index)`; class 0 = removable, class 1 = a corner when
   Keep corners is on (taken only after every class-0 node), never in the heap: an open outline's
   ends and a closed outline's first node. Ties go by `f64::total_cmp`, then the lower index. After a
   removal only the two neighbours are re-costed (lazy deletion by a generation per node).
4. **Nested order, so the slider is monotonic.** The job writes one sequence of removals; the
   result at amount k is "every node minus the first k of the sequence", so survivors at a higher
   amount are a subset of those at a lower one by construction. A candidate whose new span would
   cross another current span of the same path (a uniform grid of span boxes, checked locally) is
   not taken; it is marked blocked and re-costed when a neighbour changes. When only blocked nodes
   remain the sequence ends: `reachable()` is the highest amount, and the slider stops there (the
   readout says how many nodes the path can reach). Floors 2 (open) and 3 (closed) follow from the
   fixed nodes and the heap rule. Changing Keep corners or the corner angle builds a new order.
5. **Determinism (criterion 74).** No `HashMap`/`HashSet` iteration, no clock, no threads, no
   randomness. `path_reduce` uses only `+ − × ÷`, `sqrt`, explicit `mul_add` and `libm` for anything
   else (no `f64::hypot`, `atan2`, `cos` from `std`, which differ between the desktop libc and wasm);
   the corner test compares a cross/dot form with `libm::cos` of the angle. Slice 3 runs through
   kurbo's fitter and promises equal results within 1e-9 mm only, not identical orders.
6. **Readout.** "Max deviation" is the largest two-sided distance between each original stretch and
   its replacement (flattened to 0.001 mm), per outline, the worst over the selection. It is never
   smaller than the Hausdorff distance of the whole outlines, so it is honest and cheap (stretches
   are aligned by the kept nodes); the tester measures the Hausdorff bound of criterion 36 directly.
7. **One write command, in place (`curvyo-document-core`).** `Document::rewrite_outlines(&[OutlineRewrite],
   label: &'static str)`, `OutlineRewrite { path: NodeId, outlines: Vec<(Vec<NewAnchor>, bool)>,
   profile: Option<Vec<WidthPoint>> }`: checks everything before the first write, then per path
   keeps the anchor maps of ids that survive (only changed fields written, as `write_changed`
   does), deletes the others, inserts new ones and moves to the new order; id, style, transform,
   name, stack place stay; one commit with the label (`simplify_paths`, `smart_simplify`). Refusals
   as `replace_stretch` (non-Bézier curves, duplicate ids, fewer than 3 nodes closed, a width
   profile in a shared document). `document-core` never mints ids: the session's minter does
   (`ui-core` builds the rewrites). Kinds: kept corners `Corner`, every other result node
   `Asymmetric`. Width points keep their fractions (the arc length moves by at most the tolerance).
8. **Preview and Apply.** The session holds one `PathPreview` (the job or the order, the options, the
   document version it was built on, the latest rewrites and numbers); render-core draws it with
   `live_preview` (hollow `--preview-new`) and 4 px node squares. Nothing is written until Apply,
   which commits the held rewrites in one `rewrite_outlines` call. If the document version changed
   since (a remote step), Apply rebuilds the preview and does not write. The preview is dropped on
   Cancel, Escape, a tool change and a selection change; while it exists the key table and the
   history panel refuse Undo and Redo (a `preview_open` fact).
9. **Work budget.** The frontend calls one session export per animation frame while the popover
   says "Working...", with a unit budget (one run fit or one heap removal per unit) sized so a call
   stays under 8 ms of thread CPU time on the reference machine; the CPU-time tests in
   `curvyo-editor-wasm/tests/cpu_time/` pin it. Paths below the budget finish in the first call, so
   the 5 000-node cases of criteria 45 and 64 never show "Working...".
10. **Format.** No `format_version` change: the commands write existing anchor, width-point and
    record fields only.

## Consequences

- Slices 3 and 4 add about four modules to `geometry-core`, two commands to `document-core`
  (`rewrite_outlines` here; `remove_small_paths` and `reverse_outlines` are in the feature's
  `adrs.md`), orchestration modules in `ui-core` and one preview slot in the session.
- `rewrite_outlines` is the write slice 5 reuses (clean up, divide, round a corner, shape-keeping
  delete with `span_fit`).
- Two refit pipelines exist side by side (`outline_refit` for merges and brushes, `path_simplify`
  for the Node tool); they share the piece fit and the crossing guard, not the corner rule.
  Merging them is possible once a story wants brushes refitted with a corner angle.
- A worker can be added later without changing the core API.

## Amendment 2026-12-05 (slice 3a as built)

- A job unit is a **source segment**: `SimplifyJob::step(budget)` fits whole runs until about
  `budget` segments are spent (at least one run), a run is at most 1024 segments; the result does
  not depend on the budget. The final join (outline guards, deviation readout) runs in the last
  step.
- The fit is asked for 0.8 times the tolerance and accepted within 0.88 times, both ways (the
  rest is the flattening error of source and fit), not 0.9 as written above.
- The distances are measured by walking along the polyline (an upper bound of the true distance,
  so a pass is sound and a miss only cuts the run again).
- `rewrite_outlines` takes `PathRewrite { path, outlines: Vec<OutlineRewrite { outline, anchors }> }`
  per changed outline and no width profile: width points keep their fractions and are not written,
  so a shared document needs no refusal.
- The crossing guard compares counts per ring against the old outlines (a ring that crossed
  before may keep its crossings); `crossing_nodes` takes a `closed` flag per ring.

## Amendment 2026-12-05 (slice 4 as built)

- `path_reduce/` has `span_fit.rs` (the cubic through two nodes, least squares on chord-length
  parameters, four Newton passes (two leave a strongly curved single cubic 5 times too far), a third of the chord when that fails; only `+ - * /` and `sqrt`),
  `span_grid.rs` (the crossing grid), `job.rs` and `order.rs`. One job and one order per path (all
  its outlines); the session builds the orders path after path.
- The cost is the deviation area measured along the stretch (the original sample against the cubic
  at the same chord-length parameter), 8 samples per source segment. Tangents of a smooth node
  (turn below the corner angle) are the average of its arriving and leaving direction, those of a
  corner or an open end are one-sided.
- A removal is blocked when its cubic crosses more spans than the two spans it replaces did (a
  path that crossed before keeps its crossings). A blocked node is re-costed when a neighbour
  changes. With Keep corners on, the sequence ends when only blocked ordinary nodes are left: no
  corner goes while an ordinary node exists, even a blocked one.
- A removal that would merge more than 6000 source segments is not taken (its cost is its stretch):
  that keeps one step of a 100 000 node path within a frame, and the slider of such a path stops
  at about 17 nodes. Paths of 5000 nodes are not affected.
- The readout deviation is measured per removal on the stretch flattened to 0.001 mm and
  carries twice that flattening (0.002 mm) so it stays an upper bound of the true distance; an
  exact (straight) stretch says 0. The result at an amount is the maximum over its live spans.
- Criterion 69 holds on the rounded rectangle and not as written on the other three fixtures; the
  numbers are in the specification (a subset of the old nodes against nodes placed anywhere).
- The removal cost used for ordering is rounded to 1e-9 mm² and ties go to the node index with its bits reversed (spreads removals over a symmetric ring), so
  costs that differ only in the last bits (symmetric shapes) cannot reorder removals between
  platforms; the stored deviation readout is not rounded.

## Amendment 2026-12-06 (slice 5; **not built: Frage 550 answered A by the customer on 2026-12-06, the stop is dropped**; kept for the record)

- **Stop at deviation is a cut on the order, not a skip in the job.** `ReductionOrder` gains
  `reachable_within(limit) -> usize`: the index of the first removal whose own `deviation_mm`
  exceeds the limit (both rounded to 1e-9 mm, so the index is the same on desktop and wasm). Every
  live span of a shorter prefix is one of those removals, so the result's deviation never exceeds
  the limit; the slider's top is `min(len(), cut)`. Rejected: skipping over-limit removals inside
  the job like crossings, because the order would depend on the limit, every field edit would
  rebuild it, and survivor sets would not stay nested across limit edits.
- The two-sided stretch deviation moves from `ReductionJob::deviation` to a crate-private
  `path_reduce::stretch_deviation`, and `span_fit` becomes `pub(crate)`: the shape-keeping delete
  of slice 5b reuses both (one cubic per joined run, one deviation measure), see
  `specs/0172-node-edit-overhaul/adrs.md` N14.
- Divide, Clean up, corner rounding and the shape-keeping delete write through `rewrite_outlines`
  (Clean up through a new `clean_up_paths` that also drops stray outlines and paths in the same
  commit); still no new crate, dependency or `format_version` change.
