# kurbo 0.13.2: adapt the path offset

Status: Draft
Priority: Should
Origin: Customer (Frage w4jv, answer B, 2026-12-24)

## User value
As a maker I want offsets, stroke-to-path outlines and CNC toolpaths to stay exactly as lean and as
accurate as today, so that the geometry library `kurbo` can move from 0.13.1 to 0.13.2 (Renovate
PR #729) without my files, paths or G-code getting heavier.

## Goal
Take `kurbo` 0.13.2 into the workspace. Its new `kurbo::offset::offset_cubic` (used in
`curvyo-geometry-core/src/offset_pieces.rs`, ADR 0003 section 2) returns more cubics at the same tolerance.
This story adapts the offset so that node counts and tolerances are as before, then removes the
Renovate rule that holds kurbo below 0.13.2 (PR #755). Nothing changes for the maker.

Measured with 0.13.2 on the whole workspace (lead, 2026-12-24): circle path outset at d=-19.9 gives 16 cubics
instead of 4; ellipse 20 x 10 at d=2 gives 12; ellipse 50 x 5 at d=3 gives 20 (budget 16); the same
ellipse gives 12 nodes in the editor where at most 8 are allowed. Goldens of offset, stroke-to-path and
three CNC programs differ.

## Scope
- Make the offset of single curves produce the node counts of `0038-path-offset` criteria 35 and 37 again with
  kurbo 0.13.2 (for example by merging or refitting pieces, by calling kurbo with other parameters, or by
  using `offset_cubic_pair`; the architect picks the way, ADR if a dependency or API changes).
- Re-check stroke-to-path (`0085-stroke-to-path`) and CNC toolpaths (clearing, pocket, arcs, plunge) on top of it.
- Bump `kurbo` to 0.13.2 in the workspace `Cargo.toml`/`Cargo.lock` and remove the hold rule in `renovate.json`.
- Optional gain, only if free: kurbo 0.13.2 fixes hangs in `fit_to_bezpath_opt` and `inv_arclen`; no new feature is built on it.

## Out of scope
- New offset features, new options, other Corners or ends behaviour.
- Other dependency bumps; changes to `format_version` or to any file format.
- Changing tolerances (kernel 0.01 mm, grid 0.001 mm) or budgets of `0038`/`0085` in either direction.
- Using `offset_cubic_pair` for anything but node counts (no new tool).

## Acceptance criteria
Numbers below are the existing ones; "kept" means the old criterion passes unchanged with its old test.
1. Given a circle path (4 cubic nodes), Outset or Inset (including d=-19.9), then the result is 4 smooth cubics: `0038` criterion 35 kept (`ac35_circle_path_outset_is_four_smooth_cubics`).
2. Given a non-circular ellipse path, then the result has at most 8 cubics (ry/rx at least 0.5) or at most 16 (narrower), within 0.01 mm of the exact offset: `0038` criterion 37 kept (`ac37_an_ellipse_path_gives_at_most_eight_smooth_cubics`, `ac37_ac51_ellipse_path_few_smooth_cubics_within_tolerance` for 20 x 10 d=2, `ac37_narrow_ellipse_stays_within_its_cubic_budget` for 50 x 5 d=3).
3. Given any operand, then the outline lies within 0.01 mm of the exact offset of the original curves: `0038` criterion 34 kept; the rounded-rectangle and square counts of criteria 36 and 45 and the gear limit of criterion 38 kept.
4. Given the same operands, then results are node for node the same on every platform to 1e-6 mm, including the browser build: `0038` criterion 44 kept.
5. Given an ellipse primitive offset with Change original, then it becomes a path with the same id and place and at most 8 nodes asked: `0038` criterion 42 kept (editor-wasm `ac37_ac42_ellipse_becomes_a_path_change_original_keeps_id_and_place`).
6. Given the shapes of `0085-stroke-to-path` criteria 4 to 10, then stroke-to-path gives the same segment counts as its goldens and stays within 0.01 mm of the exact outline; criteria 28 (golden agreement to 1e-6 mm) and 29 (time budgets, release build) kept; criterion 24 (the 102 x 4 mm outline offset by 1 mm) kept.
7. Given the CNC programs `cnc_grbl_pocket.nc`, `cnc_grbl_arcs.nc` and `cnc_grbl_plunge.nc`, then the toolpaths stay within the programs' stated tolerance of the old ones and have no more moves than today (tests `slice3_goldens::c44`, `slice7_goldens::c88`, `slice13_clearing::c142`).
8. Given the workspace, then `kurbo` is 0.13.2 in `Cargo.lock`, `renovate.json` has no kurbo hold rule, and the full gate (CLAUDE.md section 7) is green.
9. Given any golden that changes, then the re-cutting rule below is followed.

## Rule for re-cutting goldens
A golden (`offset_golden`, `stroke_to_path_golden`, the three CNC `.nc` files) is only replaced if its test
fails for a difference below the tolerance, never to hide a larger or leaner/heavier change. The PR states, per golden,
the maximum deviation from the old golden (mm, and node or move count old versus new) and the tool that measured it. The deviation
must be at most the tolerance of its criterion (0.01 mm for offsets and stroke outlines) and the count must not be higher.
A golden whose deviation or count is outside that is not re-cut; the code is fixed instead (or Frage bqc8 applies).
Every re-cut golden is listed in the "Review guide" of the PR.

## Open questions
Frage 1 [bqc8] (KURBO-NODES): Node counts cannot be kept
- A: Stay on 0.13.1 (keep the Renovate hold, close PR #729, story becomes "Won't do").
- B: Accept at most 1.5 times today's node counts and change criteria 35 and 37 of `0038` (customer decision).
- C: Write our own refit of the offset pieces and take 0.13.2 anyway.
- Recommendation: A. Default if unanswered: A. Nothing is relaxed without the customer.

Frage 2 [ye6e] (KURBO-WHEN): Priority against other work
- A: Later, together with the next geometry story; B: next, as a small chore; C: only when 0.13.1 gets a security advisory.
- Recommendation: C. Default: later (A). The hold costs nothing but a pinned version.

Frage 3 [r4e2] (KURBO-FIX): The hang fixes
- Do we want a test for the `fit_to_bezpath_opt`/`inv_arclen` hangs (only if a real input of ours triggers them)?
- A: no test; B: add one if found. Recommendation and default: A.

## UX notes
None; no UI change.

## Links
Requirements: none (maintenance). Related: `0038-path-offset`, `0085-stroke-to-path`, ADR 0003 section 2, Renovate PR #729 (the bump), PR #755 (the hold rule).
PR: not yet.
