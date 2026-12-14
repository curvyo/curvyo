# Dash corners: a dashed stroke that fits its path, with a dash on every corner and no seam

Status: Slice 1 Done (PR #627); slice 2 (export) Ready (2026-12-14; Fragen 564 and 565 at default A)
Priority: Should
Origin: Customer (2026-12-07, translated, after testing): "dashes are stretchable so that the distribution is even, that no two dash segments meet at the end, and equal corners" (his screenshot: a rounded rectangle whose corners differ and whose closed-path seam shows two dashes touching). The option is on by default.
Related: `0007` and `0017` (Dash presets and custom pattern; extended, not replaced), `0085` stroke-to-path, `0024` svg-import-export.

## User value

As a maker who draws dashed outlines (cut guides, stitch lines, borders) I want the dashes to fit the shape, so that every corner looks the same and no seam shows where the path starts.

**What other tools do.** Inkscape and Illustrator lay the dash pattern from the path start at the pattern's own period, so corners fall anywhere and a closed path ends in half a dash or two touching dashes. Illustrator has "Align dashes to corners and path ends, adjusting lengths to fit" and Inkscape has no such option. Curvyo does it by default and keeps the maker's pattern as the ratio, only slightly stretched.

## Terms

- **Pattern:** the maker's dash list (`0017`), for example `6 4` (dash 6 mm, gap 4 mm); its **period** is the sum of one dash and one gap (for an odd list, the doubled list).
- **Section:** the stretch of a path between two corners (an open path: also between an end and a corner).
- **Corner:** a node whose in and out tangents differ by more than 1 degree (a node that is not smooth), and, on a rounded corner, the whole arc counts as part of the section unless Frage 564 says otherwise.
- **Fitted pattern:** the pattern scaled per section by one factor so that a whole number of periods fits it.

## Slices

| Slice | Delivers | Criteria |
|---|---|---|
| 1 | The option, the fitting on the canvas and in the job, closed and open paths, corners, limit and fallback | 1 to 14 |
| 2 | Export: what SVG and "export as paths" write | 15 to 18 |

## Acceptance criteria

### Slice 1: Fitting

1. Given a stroke with a dash pattern, then the Style tab shows a switch **Fit dashes to corners** (name and place a Proposal, in the Dash row of `0017`, shown only while a pattern is set, hidden for Solid), ON by default for a new dash and for an older document (so an existing dashed object changes its look once; it is not a history step and the switch can turn it off).
2. Given the switch ON and a path of several sections, then each section is drawn with the pattern scaled by one factor so that a whole number n of periods plus one dash fits the section exactly (the section starts and ends with a dash), n at least 1; the factor is within 0.01 % of the exact ratio, and the dash-to-gap ratio of the pattern is unchanged within 1e-6.
3. Given a corner between two sections (Frage 564 A, default), then one dash is centred on the corner: half of it ends the one section and half starts the next, so both sections end in half a dash and the corner has the same look at every corner of the shape.
4. Given a **closed** path with its start node at a smooth point, then the start is not a corner; the sections are the arcs between the real corners; a closed path with no corner (a circle) is one section whose pattern is fitted so that the end meets the start with a gap, never two dashes touching (so no seam shows).
5. Given a closed path with its first and last node coinciding, then the seam is invisible: the gap at the seam equals the other gaps of that section within 1e-6 of the fitted gap length.
6. Given an **open** path, then it starts and ends with a whole dash (Proposal; half a dash is the alternative the customer can choose at the demo), and the sections between its corners follow criterion 3.
7. Given a rounded rectangle (`0013`) of 60 x 40 mm with radius 8 mm and the pattern `6 4`, then the four corners have identical dash sequences up to the rectangle's symmetry (a test compares the dash intervals of corner 1 with corner 2, 3, 4 mirrored: equal within 0.01 mm), and no two dashes touch at the start node.
8. Given a section so short that even n = 1 does not fit (shorter than one dash plus one gap), then it is drawn as one solid dash across the section (no gap), which beats a missing dash.
9. Given the fitting needs a factor outside the **maximum stretch** (Proposal: 0.75 to 1.33, i.e. a period may shrink to three quarters or grow to four thirds, from the maker's pattern), then the section is fitted with the nearest whole n that lies inside the limit and the remaining mismatch is spread as extra length on the **gap** only (never on the dash); if no n lies in the limit, the fallback is the unfitted pattern started at the section's start so that the section ends in a dash.
10. Given a stroke with a width profile or a variable stroke (`0085`, R-EDIT-050), then the fitting uses the path's length, not the outline's.
11. Given a path whose stroke is Solid, or the switch OFF, then the drawing is byte-identical to today's (the golden of the existing dash tests stays unchanged).
12. Given the fitted dashes, then the canvas, Stroke to path (`0085`), the boolean operations that use the stroke's outline and a laser job (the operation burns the stroke, `0166`) all use the same fitted dashes: the dash intervals come from one function and the job's dash intervals equal the canvas's within 0.01 mm.
13. Given a dash pattern of a stroke that changes (pattern, width, path edit) while the switch is ON, then the fitting is recomputed in the same frame; a drag of a node stays at most 16 ms of main-thread CPU per frame on a path of 1,000 nodes (thread CPU time, CLAUDE.md section 5).
14. Given selected objects with different switch values, then the switch shows mixed (neither on nor off); a click sets all.

### Slice 2: Export

15. Given SVG export (`0024`) of a fitted dashed stroke (Frage 565 A, default), then the file keeps the look: the dashes are written as the **computed dash geometry** only where the maker turns on **Strokes as paths** in Export SVG (`0024` criterion 146; the stroke becomes closed filled dash shapes, the fitted ones, as in Stroke to path); otherwise the stroke is written with the plain `stroke-dasharray` of the maker's pattern and the Curvyo attribute `curvyo:dash-fit="1"` (profile v1, `docs/svg-import.md`), and the look in another program is the plain pattern. A stroke with the switch OFF or without a pattern writes no attribute. (Amended 2026-12-14: the existing Strokes as paths switch is the "Export as paths"; the value is `1` like `curvyo:guides`, not `true`; the paths branch already draws the fitted dashes since slice 1 and gets its golden here.)
16. Given an SVG written by criterion 15 and read back by Curvyo, then the switch is ON again for that stroke (the attribute is read when the root says `curvyo:format="1"` and the element has a `stroke-dasharray`); a foreign SVG with `stroke-dasharray`, or one whose attribute is missing or not `1`, reads with the switch OFF (the look in the file is what the file says). (Amended 2026-12-14: the foreign half is built since slice 1, pinned by `dashed_strokes.document.json`; the agreement rule added.)
17. Given Frage 565 B, then the plain dasharray is written and nothing else; given C, the computed dashes are always written as paths. (Amended 2026-12-14: describes the other answers only; with the default A nothing is built for this criterion.)
18. Given a `.curvyo` file, then the switch is a key of the stroke style, `stroke_dash_fit`, written only as `false`: absent (every older file) and a damaged value read ON, nothing is written on open or on the first save. (Amended 2026-12-14: done in slice 1, PR #627, as `format_version` 104, golden `dash_fit_v104.curvyo`, before ADR dqvc froze the number; "the first save writes it" dropped per `adrs.md` decision 4; slice 2 adds nothing to the project file.)

## Out of scope

- Dashes along text outlines as a separate case (they follow the path's rules).
- Animation of dashes, dashes that follow a custom per-corner pattern.
- A second fitting mode (for example "even gaps only"); one option only (no speculative options).
- Changing the preset patterns or the custom dash entry of `0017`.

## Open questions

**Frage 564 (DASH-CORNER-DEF): What counts as a corner on a rounded corner (an arc between two straight lines)?**
- A: the arc is one section end: the dash is centred on the arc's midpoint and the arc is part of the dash pattern like a straight piece (each of the four rounded corners is treated as one corner).
- B: the arc's two end nodes are two corners; a dash is centred on each (two dashes per rounded corner, the arc between them is a section).
- C: the maker picks per object.
Recommendation: A (the customer's screenshot is a rounded rectangle and "equal corners" means one dash per corner; B doubles the dash density at every rounded corner). Default if unanswered: A. Sharp corners (non-smooth nodes) are always corners.

**Frage 565 (DASH-EXPORT): What does export write for a fitted dash?**
- A: the plain `stroke-dasharray` with a Curvyo attribute, and the computed dash paths only when the maker chooses "Export as paths" (criterion 15).
- B: always the plain dasharray (the look in other programs is the unfitted one).
- C: always the computed dash paths (the look is kept everywhere, the file loses its editability as a stroke).
Recommendation: A. Default if unanswered: A.

## UX notes

One switch in the Dash row (criterion 1); no hint label, no panel section that appears on its own (customer rule). A `ux-engineer` check of the row before Ready.

## Links

Requirements: R-EDIT-050 (strokes)  PR: #627
