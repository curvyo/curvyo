# Bed ruler labels stay inside the frame: tape numbers that would stick out are left out

Status: Slices 1 and 2 Done (PR #639). Frage 9xq3 answered A (customer, 2026-12-08).
Priority: Should
Origin: Customer (2026-12-07, with a screenshot of a laser page with its bed grid, translated: "on the laser with grid the last numbers stick out. That should not happen. Just leave them out. The grid may also need padding, adjustable separately for all sides."). Slice 2 (padding) was a "possibly" of the customer; Frage 9xq3 was answered A on 2026-12-08, so it is built. Related: `0102` criterion 17 (the tapes, Done, PR #313), `0015` criterion 7 (the same rule for the canvas rulers), `0090` (origin corner).

## User value

As a maker who lays out parts on my laser's bed grid I want the numbers on the bed's measuring tapes to stay inside the page frame and inside their own band, so that the last numbers never hang over the bed edge or sit on the frame line where I cannot read them.

## What exists today (read-only reading, 2026-12-07)

- The "ruler bands" of the screenshot are the **tapes** of the engraved bed grid (`0102` criterion 17, "the tape is a ruler on the bed"): a 5 mm band inside the work area on each switched-on edge, ticks every 5 mm, a number every 50 mm.
- Where the numbers come from: `curvyo-laser-core/src/grid_layout.rs` (`tape`, `edge_point`: one number per 50 mm along the edge, anchored at the inner side of the band, including the numbers at both ends, 0 and the full length). `curvyo-editor-wasm/src/session/fixtures/labels.rs` (`tape_labels`, `number_step`) turns them into screen positions; `frontend/src/components/FixtureLabels.tsx` places each as a DOM text with an offset (top and bottom tapes: 2 px right of the tick; left and right tapes: centred on the tick). Ticks and band are drawn by `curvyo-render-core/src/fixture_look.rs`.
- The defect: the number at the far end of a top or bottom tape starts at the corner tick and runs to the right past the frame ("400"), and a number of a left or right tape at either end is centred on the frame line, so half of it lies outside the frame or inside the band of the perpendicular tape ("0" on the top band). Nothing checks that the text fits; `0015` criterion 7 has that check for the canvas rulers, the tapes never got it.

## Slice 1: leave out what does not fit (Customer)

1. Given a tape number, then its **text box** is the text's width (digits at the tabular advance of the 11 px label font, plus the minus sign if any) by the font's line height, placed exactly where the host draws it (the anchor and offsets of the edge). The number is part of the label data of the session (`fixture_labels`) only if the whole box lies inside the work-area frame **and** off the other switched-on bands: a number of the left or right tape keeps off every other band, a number of the top or bottom tape keeps off the opposite horizontal band only (it may stand beside the left or right band, as the examples of criteria 5 and 6 show). A number whose box does not fit is not in the data and so not drawn.
2. Given a tape, then its **ticks, band and inner edge are unchanged**: the tick counts of `0102` criterion 17 stay (600 mm bottom tape: 121 ticks, 61 long). Only numbers are left out; no other number moves or is renumbered because a neighbour was left out.
3. Given the 1-2-5 thinning of numbers at small zoom (`0102` UX notes D16), then the step is chosen as today and the fit rule of criterion 1 is applied after it, so at every zoom no drawn number overhangs the frame or a band, and no number is left out that fits.
4. Given any of the four origin corners (`0090` criterion 16 to 19) and any combination of the four tapes switched on, then criteria 1 to 3 hold; the numbers count from the origin as before, and **both ends** of every tape are checked, the start next to the origin as well as the far end.
5. Given a bed of 400 x 300 mm, origin bottom left, all four tapes on, at a zoom where 50 mm is wider than a three-digit label: the top and bottom tapes show 0, 50, ..., 350 and not 400; the left and right tapes show 50, ..., 250 and neither 0 nor 300 (a centred number at the frame line cannot fit). The same bed with the origin at another corner shows the mirrored sets; the numbers' texts follow the origin, the rule does not.
6. Given the amendment to `0102` criterion 17, then its example reads: a 600 mm bottom tape with the origin at the corner has 121 ticks at 5 mm, 61 of them long, and 12 numbers (0, 50, ..., 550) at a zoom where 50 mm is wider than the label; 600 is not drawn (was 13).
7. Given a tape switched off, then it has neither ticks nor numbers, as before.
8. Test: in `curvyo-editor-wasm` (session test of `fixture_labels`, label layout as data, no pixels): for each of the four origin corners, the 16 on/off combinations of the tapes, zooms of 5 %, 25 %, 100 % and 800 % and bed sizes 400 x 300, 600 x 400 and 20 x 20 mm, no returned tape label has a box outside the frame or inside another tape's band; plus the example of criterion 5 and the 12 numbers of criterion 6 as exact lists. Pure text-box arithmetic (a function over anchor, edge and text width) in `curvyo-laser-core` or the session, tested without a canvas. The frontend only draws what the data lists (no clipping logic in TypeScript).

## Slice 2: grid padding per side (Customer said "possibly"; Frage 9xq3 answered A, 2026-12-08; Done)

**One-line meaning (confirmed by Frage 9xq3 A):** the padding of a grid is a distance from each bed edge (top, right, bottom, left, in mm, default 0) inside which the engraved grid draws nothing: its lines and its tapes start inside the inset, and the page frame stays the bed.

9. Given the grid row in the Fixtures block (`0102` criterion 15), then it has four fields **Padding** top, right, bottom, left, each 0 to half the bed's extent on that axis in mm (default 0, so every existing file looks the same); a value outside the range is set to the nearest limit with a notice that names the range ("Padding top is 0 to 150 mm. Set to 150 mm.", the `0026` pattern); each change is one undo step labelled "Set grid padding". **(Proposal, lead)** In the Fixtures block the four fields are in a folded second line of the grid row (a "Padding" disclosure, open only while a side is not 0), because four more fields do not fit the row; no hint text.
10. Given a padding, then the grid lines and the tape bands run inside the frame inset by the four values (the bands' outer edge lies on the inset line; a tape on an edge with padding is drawn at the inset, not on the frame), the grid origin counts from the inset corner as before plus Origin X and Y, and the label rule of slice 1 is evaluated against the inset frame as well.
11. Given a saved file, then the four values are stored with the grid fixture (**(Proposal, lead)** additive keys `padding_top_mm`, `padding_right_mm`, `padding_bottom_mm`, `padding_left_mm` in the grid fixture's params, written only while non-zero, `format_version` 107 as the next free number at merge, golden `fixtures_grid_padding_v107.curvyo`); a file without them opens with all four 0 and writes nothing on open.
12. Given the padding, then it is not the machine profile's, not a new page kind and not an output limit: it changes only what the engraved grid draws and snaps to (`0102` snapping), never where a job may place or cut.

## Out of scope

- Re-flowing numbers into the band, smaller fonts, or moving a number inward to make it fit: the customer said "just leave them out".
- The canvas rulers (`0015`), whose label rule exists.
- A usable-area or safe-margin limit on job output or placement (Frage 9xq3 option B).

## Changes to accepted specs

| Spec | Criterion | Was | Now |
|---|---|---|---|
| `0102` | 17 | numbers 0, 50, ..., 600 on a 600 mm tape (13) | only numbers that fit inside the frame and outside other bands (12 in the example); ticks unchanged |
| `0102` | 15 | the grid row: Spacing, Major every, Tapes on, Origin X, Origin Y | plus four Padding fields in a folded second line (slice 2; default 0, so no existing grid changes) |

## Open customer questions

**Frage 1 [9xq3] (BED-PADDING): What does "padding" of the bed grid mean?**
Checked first: the machine profile (`0026`) and the laser page (`0093`, `0098`, `0131`) have no margin, usable area or safe area; the only offset is the grid's own Origin X and Y (`0102` criterion 15), which shifts the origin but never shortens the grid or the tapes at an edge.
- A: an inset of the **grid** per side (top, right, bottom, left), stored with the engraved-grid fixture; lines and tapes start inside it, the frame stays the bed (slice 2 as written; one new stored value group, no profile or output change).
- B: a per-side usable-area inset in the **machine profile** (a new profile field, copied into the page like the work area), which also limits where parts may be placed and output; larger, touches `0026`, `0029`, `0100`, and a profile editor, a separate story.
- C: not now; slice 1 only. (Reusing an existing setting is not possible: none exists.)
Recommendation: A (matches "the grid may need padding", smallest change, adjustable per grid, existing files unchanged).
Default if unanswered: C; slice 1 is built and slice 2 stays Draft. Slice 1 does not wait for this answer.
Answer: **A** (customer, 2026-12-08).

## Links

Requirements: R-MFG-007. Parent: `specs/0102-laser-fixtures/`. Depends on: `0102`, `0090`. PR: #639
