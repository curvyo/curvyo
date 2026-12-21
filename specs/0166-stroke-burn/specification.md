# Burn the path or the stroke: choose what an operation burns of an item that has a stroke

Status: Done (PR #539; both slices, one PR; Frage 480 open at its default, applied)
Priority: Should
Origin: Customer (2026-11-28, translated, with a screenshot): "When you place a path with a variable stroke (width profile) on a laser bench and assign Cut, then the outer outline (the stroke) AND the base shape are cut. That is not the same behaviour as e.g. a rectangle with a stroke, where the rectangle is cut. If you wanted it differently you had to do Stroke to path so far. But I find the feature cool. Can you make it so that you can choose path or stroke for engraving, cutting or both?" Everything marked **(Proposal)** is the product owner's and vetoable at the demo.
Depends on: `adrs.md` and `ux-notes.md` (both 2026-11-28), `0101` (operations, nearest rule), `0111` (Operations tab rows), `0139` (operation default plus own value per item, the model copied here), `0029` (the job), `0085` (Stroke to path, the geometry reused), `0110` and `0053` (width profiles). Related: `0033` (brushes, stage 1 not built: its criterion 10 already says a brush burns as the union of its pieces; the choice below must be the place where it lands later), `0123` (Image, untouched), `0057` (all-or-nothing override).

## User value

As a maker who draws a tapered or calligraphic line, or a rectangle with a thick stroke, I want to say per operation (and per item where needed) whether the laser burns the path, the stroke's outline, or both, so that I can cut or engrave exactly the shape I see without first running Stroke to path, and can still go back to the plain line.

## Words

- **Item with a stroke**: an item whose style has the stroke on with a width above zero, or a path with a width profile (`0053`). Text, groups, clones and generated parts count per leaf, as everywhere in `0101`.
- **Path**: the item's own outlines, as the job runs them today (`0101` criteria 19 to 22). For a closed outline it is the edge, for an open path the centre line.
- **Stroke**: the closed outline of the area the stroke paints (outer outlines and holes), exactly what Stroke to path (`0085`) would make from the item, caps, joins, dashes and width profile included, markers excluded (markers are appearance only in a job, `0018` Question 5).
- **Burns**: the new setting with the values **Path**, **Stroke**, **Both**. Built-in default (Frage 465 B): **Stroke** for a path with a width profile, **Path** for every other item.

## What happens today (found in the code, 2026-11-28)

1. The job reads only the item's path. `curvyo-editor-wasm/src/session/output/leaf_geometry.rs` turns a leaf into `LeafGeometry::Outlines` from `drawn_path().job_subpaths()` (centre line) or the primitive's drawn outline. `curvyo-laser-core` has no stroke or width-profile code at all. `0101` criterion 24 says "style never changes what runs" and `0110` criterion 6 / OUTPUT A says "machine output keeps the centre line". So a rectangle with a stroke and a path with a width profile burn the same way: the centre path once.
2. The canvas does something else. `draw.rs` (line ~249) expands every profiled path through `width_outlines::push_width_expanded` into two objects, the fill path and the filled outline of the variable stroke, **before** the Operations view and Toolpath look (`operations/look.rs`, `operation_looked_artwork`) restyle the objects. So on a laser page the Operations view draws the base shape and the stroke outline, both in the Cut red. That matches the screenshot ("outline AND base shape are cut") and is, by reading the code, a display that does not match the job, against `0123` criterion 25 ("what the maker sees is what burns"). A plain rectangle has no such expansion, hence the difference the customer sees.
3. **To confirm before building (criterion 1):** the product owner read this from the code, did not run it; criterion 1 is a test written and run first, and the claims in 1 and 2 above hold only once it passes. If the G-code of the customer's file really holds both the outline and the base shape, the cause is elsewhere (for example a path that was already converted) and this section is corrected first.

So the customer's wish is a new capability plus a fix of the Operations view. With the answer to Frage 465 (B) the job's output of existing documents changes for width-profile paths only (see "Changes accepted behaviour"); every other item burns as before.

## The model

One setting **Burns** (Path, Stroke, Both) on the operation row, with an own value per item, built like the options of `0139` (Frage 464):

- **Operation default**: Burns on the unfolded row of every kind except Image. Default: not set, so each item uses the built-in default (Stroke for a width-profile path, Path otherwise; Frage 465 B). A value the maker picks on the row applies to every item of the operation that has no own value. An unset row marks the default value(s) with a dotted ring and a button "Automatic burn" returns a set row to unset (Frage 480 A). A picked value, Path included, is always written; absent means unset (`adrs.md` B2).
- **Own value per item**: an item that runs in the operation may carry its own Burns (all-or-nothing own value, `0057`, `0139` Frage 280 A); the nearest rule of `0101` criterion 12 applies (own value, then the operation's value, then the built-in default); a clone, group or placed page gives every leaf the value of the level that carries it.
- **Items without a stroke** always burn their Path whatever the value (criterion 9; Frage 469).

What each kind burns:

| Kind | Path (today) | Stroke | Both |
|---|---|---|---|
| Cut | the path as lines | every closed loop of the stroke outline as a cut line (a hole loop is a nested inner loop, so it runs before the outer loop, `0029` criterion 22) | both sets |
| Cut-out | the outer contour (+ margin) of the item's area, as today | the outer contour (+ margin) of the stroke's area; holes never run, as today | the outer contour of the union of the path's and the stroke's areas |
| Score | the path as lines | every loop of the stroke outline as a score line | both sets |
| Engrave | hatch of the closed outlines | hatch of the **stroke's area** (a band; nothing inside a ring's hole) | two hatches, the fill's and the stroke's; where they overlap the area burns twice (Frage 467 B) |
| Engrave + Outline | hatch plus traced closed outlines | hatch of the stroke's area plus the loops of its outline traced | both hatches (overlap burns twice) plus the traced loops of the path and of the stroke outline |
| Image | unchanged: raster item, frame; the row has no Burns setting | | |

Tabs, lead-in, lead-out, overcut, start point and direction (`0139`; they exist on Cut and Cut-out only, not Score) treat a stroke loop like any other closed outline of the item; the Tabs, Path options, Start and Direction rows and handles follow the burnt outlines (an open line with Stroke is a closed loop: it gets Start and path options and loses Direction; with Both it has the Start row for the stroke loops and Direction for the open centre line). Tabs and own path options are stored per outline reference (`"<n>"` path, `"s<n>"` stroke loop, `adrs.md` B6); a reference to a stroke loop that no longer exists after a stroke or width-profile edit is ignored and kept, as for a path edit.

## What changes in the demo

- The Operations row of a laser operation (all kinds but Image) shows a three-way pick **Burns: Path | Stroke | Both** as the first row of its lower part, and the selected item (new on Score and the Engrave kinds, which had no item part) shows the same pick as its own value, with a way back to the operation's.
- The Operations view and the Toolpath show exactly what burns: with Path a variable stroke is drawn as its centre line only (today it shows outline and base shape), with Stroke only the outline, with Both both.
- A rectangle with a 2 mm stroke on a Cut with Stroke cuts the 22 x 22 mm outer and the 18 x 18 mm inner outline; a tapered line cuts its tapered outline.
- With Engrave and Stroke the band of the stroke is hatched.
- Nothing changes for a document that has no width-profile path in a laser operation (criterion 3). A width-profile path in a Cut or Engrave now burns its stroke outline instead of its centre line (see "Changes accepted behaviour"); the pick on the operation or the item brings back the centre line.

## Changes accepted behaviour

Frage 465 B (customer, 2026-11-28, "erstmal B") changes output that is accepted today, so it is named here and in the PR description under "Changes accepted behaviour":

- **What changes:** a path with a width profile (`0053`) that runs in a laser operation (Cut, Cut-out, Score, Engrave kinds; not Image) used to burn its centre line (Cut) or its closed edge (Engrave). From this PR it burns the closed outline of its stroke by default (Burns = Stroke). Existing documents change on open without any edit; nothing is written to the file (criterion 3). Items without a width profile, and every item with Burns set to Path, burn as before.
- **Amendments made in this PR:** `0101` criterion 24 ("style never changes what runs") gets an amendment line: except through Burns, and a width profile's built-in default is Stroke. `0110` OUTPUT A and criterion 6 ("machine output keeps the centre line") get an amendment line: the centre line is burnt when Burns is Path, the stroke outline is the default. The Status notes of both specs and of the ADRs that carry them are updated in the same PR.
- **Revisitable:** the customer is not sure about this default. At the demo it can be switched to Path for every item (Frage 465 A) by changing the built-in default alone; the pick, the geometry and the format do not change.
- **Slices:** the default applies to a kind as soon as that kind supports Stroke (slice 1 the line kinds, slice 2 the Engrave kinds).

## Field research (from memory of the tools' behaviour, not re-checked online on 2026-11-28; the lead may have it re-verified)

| Tool | Stroke handling for a laser | What we take |
|---|---|---|
| LightBurn | No stroke concept: an imported SVG's stroke width is dropped, a line runs on its centre. A thick line only becomes a band through Offset Shapes, Convert to Path and then Fill. | Burning the centre line by default stays the expectation of laser people. |
| xTool Studio, Glowforge app | Same: strokes are colour tags; width does not change the cut. Outline-to-area via Contour or Offset tools. | The choice on the operation is better than a separate convert step. |
| Inkscape plus laser plugins (J Tech, Gcodetools) | Cut the path; "Stroke to Path" is the manual step to cut a stroke's edges; the plugin ignores width. | Same result as Burns = Stroke, but live and reversible, and the original path stays editable. |
| Illustrator, Affinity + LaserGRBL / Lightburn export | Outline Stroke / Expand Stroke before export. | As above. |

What we do better: the choice is a setting, not a destructive conversion; the same drawing can have its centre line scored and its stroke area engraved in two operations; variable strokes and dashes work the same way; the Operations view shows exactly what burns.

## Acceptance criteria

Tolerances: lengths and positions 0.01 mm (the flatten tolerance of `0029` criterion 17), areas 0.5 %, hatch counts exact.

Reproduction and compatibility:

1. Given a path with a width profile (a 30 mm line, Taper both, 4 mm at the widest) assigned to a Cut, then before any production change a test is written and run that shows the G-code holds one path (the centre line) and the Operations view draws two red items (fill path and stroke outline); this test is the proof of the claim "today only the path burns, the view draws both" and is committed first, red or green as found. If the G-code already holds two paths, the story stops and the lead is told. After the story the same test is turned into criterion 10 (default Stroke: one closed outline burns and is drawn) and criterion 17.
2. Given every existing golden file in `curvyo-laser-core/tests/fixtures/output/grbl/` and every `0139` golden, then those without a width-profile item are byte-identical; a golden that holds a width-profile item is regenerated in this PR and listed in the Review guide with its diff (Frage 465 B).
3. Given a document of an older `format_version`, then it opens with the built-in defaults (Stroke for a width-profile path, Path for everything else) and nothing is written on open (as `0139` ADR L6); its job differs from the old build's only for width-profile paths.

Burns on the operation and on the item:

4. Given a Cut row, then Burns offers Path, Stroke, Both; it is unset by default and each item uses its built-in default (Stroke for a width-profile path, Path otherwise); setting it applies to every item of the operation without an own value; changing it is one undo step named "Edit settings" (as `0139`).
5. Given a selected item that runs in the operation, then it may carry its own Burns; "Back to the operation's" removes it; the nearest rule of `0101` criterion 12 decides which value an item uses; a group, clone or placed page gives each leaf its level's value (each a test, as `0139` criterion 4).
6. Given Image, then its row and its items show no Burns pick and run as before (`0123`).

Geometry (Cut, Cut-out, Score):

7. Given a 20 x 20 mm closed rectangle with a 2 mm miter stroke in a Cut with Stroke, then the job holds two closed paths, an outer 22 x 22 mm and an inner 18 x 18 mm square, and not the 20 x 20 mm path; with Both it holds all three; with Path only the 20 x 20 mm one. In a Cut-out with Stroke the job holds the one outer 22 x 22 mm contour (+ margin), never the inner loop; with Both the outer contour of the union (also 22 x 22 mm).
8. Given an open 30 mm line with a 2 mm round-cap stroke and Stroke, then the job holds one closed path (a stadium) of length 2 x 30 + 2 x pi x 1 = 66.28 mm (+/- 0.05 mm); with Butt caps 2 x 30 + 2 x 2 = 64 mm; with Square caps the 32 x 2 mm rectangle (68 mm).
9. Given an item with no stroke (stroke off, or a stroke with no outline such as zero length) whose Burns, own or the operation's, is Stroke in an operation with Output on, then it burns nothing, is drawn in the muted look (dashed outline) in the Operations view, and the Checks show one warn line "<n> items have no stroke and burn nothing." (singular "1 item has no stroke and burns nothing."; Frage 469 A). An image's frame and a placed page's frame count as items without a stroke. With Both such an item burns its Path. A width-profile path with the stroke off has the built-in default Path.
9b. Given a Cut or Cut-out with Stroke or Both and an item with an outer stroke loop whose box's longer side is under 1 mm (typically a short dash), then the Checks show one warn line "<n> items have dash pieces under 1 mm that may fall out." (singular "1 item has dash pieces under 1 mm that may fall out."; Frage 468 A); not on Score or Engrave. One test.
10. Given a path with a width profile (the 30 mm taper of criterion 1) in a Cut with Burns untouched, then it burns as with Stroke (default, Frage 465 B), and with Burns set to Path on the operation or on the item it burns the centre line only as before. With Stroke the job holds the closed outline the canvas draws (the variable-stroke artwork of `0053`, the one Stroke to path makes, `0110` criterion 6), area 0.5 % equal to it; with Both it holds that outline and the centre line.
11. Given any item without markers with Stroke, then the written paths equal move for move (same bytes except the item's own id and name) the G-code of the same document after Stroke to path (`0085`) on that item with Path, for each of a rectangle, an open line, a taper, a dashed stroke (Frage 468 default) and a text with an outline stroke. This is the guard against two outline implementations.
12. Given Stroke, then the stroke loops take part in the nesting of `0029` criterion 22 (a hole loop before its outer loop, inner paths before outer ones), and on Cut and Cut-out in the tabs of `0139` (a Tabs count above 0 makes gaps in the stroke loops by the same rules) and in lead-in, overcut and start points (a closed stroke loop is a closed path). The Tabs, Path options, Start and Direction rows and handles follow the burnt outlines (see "The model").
13. Given Burns changes while a width profile or stroke width is edited, then the job and the preview follow in the same step (`0029` criterion 9, one builder writes both).

Engrave kinds:

14. Given an Engrave with Stroke on the 20 x 20 mm rectangle with a 2 mm stroke, interval 0.1 mm, then the burnt hatch length times the interval equals the stroke's area 160 mm2 (22 x 22 - 18 x 18) within 2 % and no hatch line crosses the 18 x 18 mm hole beyond the overscan of the operation; with Path it hatches the 400 mm2 square as today.
15. Given Both on an Engrave of that rectangle (fill on), then the job holds two hatches, the fill's (400 mm2) and the stroke's (160 mm2): burnt hatch length times interval is 560 mm2 within 2 %, and the 76 mm2 where the stroke overlaps the fill (20 x 20 minus 18 x 18) is hatched twice (Frage 467 B). Nothing is merged.
16. Given an Engrave + Outline with Stroke, then the stroke's area is hatched and the loops of its outline (22 x 22 and 18 x 18 mm) are traced in the same operation, once per item. With Both the 20 x 20 mm path loop is traced as well, and both hatches run.

Views:

17. Given the Operations view and the Toolpath, then for each item they draw exactly the geometry that burns by its Burns value: Path the centre line or edge, Stroke the outline loops, Both both, one red or pale-orange look as `0101` criterion 18; a width-profile item is no longer drawn as outline plus base shape: by default (Stroke) only its outline, with Path only its centre line, with Both outline and centre line; its fill is drawn only in an Engrave with Path or Both (the visible change of this story). A test per value compares the drawn geometry with the job's burn moves within 0.01 mm.
18. Given the normal drawing view, then the canvas draws the stroke as the maker styled it, never changed by Burns.
19. Given Frame (`0118`) and the work-area check, then they read the job's moves, so a stroke wider than its path counts in the extent.

File and budgets:

20. Given save and reopen, then the operation's Burns and each item's own Burns survive; absent means unset, so the built-in default (Stroke for a width-profile path, Path otherwise); a picked value, Path included, is always written, because unset and Path differ (`adrs.md` B2). A damaged `burn` value reads as damaged settings and runs nothing, never a wrong shape.
21. Given an older build opens a file that uses Burns, then it refuses it with the newer-version message (it would burn the wrong shape).
22. Budget (thread CPU time, release build, limits of `adrs.md` B9; a miss goes back to the architect before any limit changes): (a) `curvyo-editor-wasm/tests/job_builder_budget.rs`: the job of 200 stroked items of 20 nodes each with Stroke (loops precomputed) is built within 3 x the same job with Path and at most 60 ms (on Engrave with Both only the 60 ms hold: customer, Frage BOTH-RATIO A, 2026-12-21); (b) new `curvyo-editor-wasm/tests/stroke_burn_budget.rs`: the session's page job of those 200 items cold within 400 ms, and after a power edit (memo warm) within 16 ms (`0029` criterion 36 (d)). The stroke outline is cached per item and stroke style, not rebuilt on every preview frame.

## Golden fixtures (new, `curvyo-laser-core/tests/fixtures/output/grbl/`)

- `burn_stroke_cut_rect.nc` (criterion 7, Stroke) and `burn_both_cut_rect.nc` (Both).
- `burn_stroke_cut_line_round.nc` (criterion 8).
- `burn_stroke_cut_taper.nc` and `burn_both_cut_taper.nc` (criterion 10).
- `burn_stroke_engrave_rect.nc`, `burn_both_engrave_rect.nc` (two hatches, criterion 15), `burn_stroke_outline_rect.nc` (criteria 14 to 16).
- `burn_default_cut_taper.nc` (criterion 10, Burns untouched) and `burn_path_cut_taper.nc` (Path set; equals today's output).
- `burn_stroke_cut_tabs.nc` (criterion 12, 4 tabs on the outer loop).
- Document fixtures in `curvyo-document-core/tests/fixtures/`: `laser_burn_v<N>.curvyo`, `laser_burn_damaged_v<N>.curvyo` (a bad operation value, a bad item value) and the matching old-format file that opens unchanged. `<N>` is the next free `format_version` at merge.
- `burn_stroke_cut_out_rect.nc` (criterion 7, Cut-out).

## Format

`format_version` takes the next free number at merge (main wrote 70 on 2026-11-28; `story/machine-families` may take 71 first), one bump for both slices; fixtures are named `v<N>` after it. New optional key `op_options.burn` (`"path"`, `"stroke"` or `"both"`, absent = unset, so each item's built-in default) on Cut, Cut-out, Score and the Engrave kinds, and the item record family `burn.<key>` on the operation node (`adrs.md` B2, B3, B10). An older build would read the file and burn the centre line, so it must refuse it. A file of 70 or lower opens unchanged but its width-profile paths now burn Stroke (criterion 3). A key on an Image row is damage like any key on a kind that does not take it (ADR 0069 §13).

## Slices (Proposal)

- **Slice 1: Cut, Cut-out, Score** with constant and variable strokes, the operation pick, the item pick, the Operations view and Toolpath fix, the format bump, the operation pill's extra padding (criteria 1 to 13, 17 to 21, 22 for Cut; 9b), including the changed default for width-profile paths on those kinds. The customer can try it with his tapered path.
- **Slice 2: the Engrave kinds** (criteria 14 to 16). Builds on slice 1; no new format number. Both slices are commits of one PR (the customer prefers fewer PRs); a slice-1 build meeting `burn` on an Engrave reads damaged settings, never a wrong shape.

## Out of scope

- Stroke markers (arrowheads and so on) never burn (`0018` Question 5).
- Brush strokes of `0033` (stamp, pattern): they will use this pick when built (`0033` criterion 10 says union of pieces); not built here.
- Kerf compensation, offset of the stroke, a Burns value "Stroke inside" or "Stroke outside only" (a later offset story).
- Changing Stroke to path, Object to path or the SVG export.
- Image operations, test grids and fixtures (`0103`, `0112`).
- Other machine families (plotter, vinyl, CNC): the same idea may apply later; no abstraction before the second family (`CLAUDE.md` §6).
- A global default per document or per machine profile.

## Decisions (answered by the customer 2026-11-28; see Answers)

**Frage 464 (BURN-LEVEL): Where does the choice live?**
- A: Operation default plus an own value per item (as the tabs and path options of `0139`, Fragen 279 A and 280 A). A thick rectangle and a hairline path can sit in the same Cut.
- B: On the operation only. Simpler; mixing needs two operations and a re-assignment.
- C: On the item only, the operation has none. Every item must be set; assignment of many items is tedious.
Recommendation: A (the customer chose this model twice). Customer: **A**.

**Frage 465 (BURN-VARIABLE-DEFAULT): What is the default for a path with a width profile?**
- A: Path for every item, variable or not (today's job bytes; the maker picks Stroke for the taper). One rule, existing documents unchanged, matches "a rectangle with a stroke cuts the rectangle".
- B: Stroke for a path with a width profile, Path for the rest. Matches what the maker sees, but changes the job of every existing document that has a variable stroke and breaks `0110` OUTPUT A (accepted behaviour).
- C: Path in old documents, Stroke for a width profile assigned after this story. Two rules by file age; hard to explain.
Recommendation: A, because it keeps accepted output and the Operations view will now show what burns. Customer: **B** (changes accepted behaviour, see above; revisitable).

**Frage 466 (BURN-ENGRAVE): What does Engrave do with Stroke?**
- A: Hatches the stroke's own area (a band, a ring has a hole), as `0085` would give the filled outline. Matches the customer's "engraving ... stroke".
- B: Engrave only has Path; Stroke and Both appear only for Cut, Cut-out and Score. Smaller, but the customer asked for engraving too.
Recommendation: A, slice 2. Customer: **A**.

**Frage 467 (BURN-BOTH-AREA): What does Both do on an Engrave when the stroke overlaps the fill?**
- A: One hatch over the union of both areas, nothing burnt twice.
- B: Two hatches, the fill's and the stroke's, so the overlap burns twice (stronger mark where they meet).
Recommendation: A (a laser doubles the depth on overlap, the maker did not ask for it). Customer: **B** (two hatches, overlap burns twice). (On Cut, Both is simply both line sets, as the customer described; lines that coincide are not merged.)

**Frage 468 (BURN-DASHES): What happens to a dashed stroke under Stroke or Both?**
- A: The outline of the dashes as drawn, many small closed pieces (what Stroke to path gives; what you see burns). The Checks warn when a piece is under 1 mm that a cut piece may fall out.
- B: The dashes are ignored: the stroke is burnt as if continuous. Never tiny pieces, but not what you see.
Recommendation: A, with the warn line, and criterion 11 holds for it. Default if unanswered: A. Path stays as today: dashes never change the path. Customer: **A**.

**Frage 469 (BURN-NO-STROKE): What does an item without a stroke do in an operation set to Stroke?**
- A: Burns nothing, is drawn dimmed in the Operations view, one warn line in the Checks. Explicit, no surprise cuts.
- B: Falls back to Path. A fill-only shape in a "Stroke" operation still cuts its edge; the setting no longer means what it says.
Recommendation: A. Default if unanswered: A. (Both: the Path is burnt, nothing is added.) Customer: **A**.

## What `adrs.md` needs (architect)

1. Where the stroke outline is made: the session builds it into `LeafGeometry` (core stays free of `curvyo-ui-core`, which owns the variable-stroke artwork) versus a new leaf kind with the outline and the kind (path, stroke, both) so the core can nest, tab and hatch it. One implementation shared with Stroke to path (criterion 11); dependency direction `laser-core` to `geometry-core` only.
2. How a leaf with Burns Both is represented (two outline sets under one leaf identity, with the tabs and own records keyed by outline reference) and how the stroke loops get stable outline references.
3. Engrave Both: two hatches of two areas in one operation, no union (Frage 467 B); how the stroke area is hatched (fill rule, ring holes, tolerance 0.01 mm), and where the built-in default (Stroke for width-profile paths) lives so Frage 465 A can be restored by changing one place.
4. The key and its place: `op_options.burn` and the own item record (`cut_item_records.rs`), damage rules, `format_version` 71, the key on Image as damage, and how an explicit Path is stored where the default is Stroke.
5. Caching and invalidation: stroke outline per (item, stroke style, width profile, transform, tolerance) and the CPU budget of criterion 22; the job fingerprint (`job_fingerprint.rs`) must include Burns and the stroke.
6. How the Operations view and the Toolpath draw the burn geometry instead of `push_width_expanded` (which today also feeds the fill-plus-outline pair to the operation look), and that the normal view keeps it.
7. Amendments to `0101` criterion 24 ("style never changes what runs", amended: except through Burns and the width-profile default) and `0110` OUTPUT A and criterion 6 (centre line only when Burns is Path), both made in this PR, `0029` criterion 9 and 22 if the nesting rule needs a words change, and the Status notes in the ADRs that carry them.
8. Whether the brush story `0033` stage 1 later plugs in as a third geometry source of the same setting.

## What `ux-notes.md` needs (ux-engineer)

1. The Burns control on the unfolded row (`0111`), including how the unset state (built-in defaults) shows: a three-way segmented control Path, Stroke, Both, no hint label on the surface (an explanation only in the tooltip and the info panel), its place relative to Tabs and path options; absent on Image rows.
2. The own value on the selected item (the item part of the Properties or Operations tab, as the own blocks of `0139`): the pick, the inherited value shown dimmed, "Back to the operation's".
3. The Operations view: the look of a Stroke outline (red line or pale-orange hatch, two colours only), a width-profile item drawn as its centre line with Path, the dimmed look of an item with no stroke under Stroke, the Both look.
4. The Toolpath: nothing new to draw; confirm the moves show the loops and the band hatch; start arrows per loop.
5. The Checks lines of criteria 9 and Frage 468 (wording, "<n> items ..." forms, as `0139` criterion 10).
6. Names of the undo steps ("Edit settings", "Own burn", "Back to the operation's") and the accessibility names of the three segments.
7. Frage 464 follow-up: how the maker finds which items carry an own Burns (a marker on the row as the own tabs, no new text).

## Decided by the lead (Proposal)

Reconciled with `adrs.md` (spec issues 1 to 10) and `ux-notes.md` section 16 (issues 1 to 6); each accepted, none contradicts Fragen 464 A, 465 B, 466 A, 467 B, 468 A, 469 A. Vetoable at the demo.

- ADR 1: Cut-out burns the outer contour (+ margin) of the union of the selected areas, holes never run (table, criterion 7). UX 1 agrees.
- ADR 2: a reference to a vanished stroke loop is ignored and kept ("The model").
- ADR 3: absent = unset, a picked value incl. Path is always written (Burns on the operation, criterion 20, Format).
- ADR 4: stroke off gives built-in Path; a stroke with no outline counts as no stroke (criterion 9).
- ADR 5: criterion 11 names items without markers.
- ADR 6, UX 6: tabs, leads, overcut, start exist on Cut and Cut-out only; rows follow the burnt outlines ("The model", criterion 12).
- ADR 7: image and placed-page frames count in the no-stroke warn (criterion 9).
- ADR 8: criterion 22 split into two cases with the architect's limits.
- ADR 9, UX 2: dash warn is criterion 9b, Cut and Cut-out, an outer stroke loop whose box is under 1 mm. Difference: UX words it for dashed strokes only; the ADR wins (any such loop).
- ADR 10: fixtures `laser_burn_v<N>.curvyo`, `N` = next free at merge.
- UX 3: warn wording "<n> items have no stroke and burn nothing." (covers an own Stroke in a Path operation).
- UX 4: no marker on the row for items with an own Burns.
- UX 5: the item part is new on Score and the Engrave kinds ("What changes in the demo").
- Slice plan: both slices in one PR; Status Ready for both.

## Open question 2026-12-07 (customer test)

**Frage 567 (LASER-VIEW-STROKE): Does the remark about the laser view still stand?** No options. The customer first said that "the laser view does not show the real stroke correctly" and then corrected himself that engraving a stroke already works. Which of these does he mean: the Operations view or Toolpath drawing the burn of a stroke differently from what the job does (thickness, caps, dashes), or nothing any more? What did he see (a screenshot of the object, its stroke width and the operation settings would settle it)? Default if unanswered: the remark is withdrawn, no work is planned.

## Links

Requirements: R-MFG-LASER (laser operations), R-MFG-005. PR: none yet.
Origin: product owner draft, 2026-11-28 (the lead moves it to `specs/0166-<slug>/specification.md`).

## Answers (customer, 2026-11-28)

- Frage 464 BURN-LEVEL: **A** (operation default plus own value per item).
- Frage 465 BURN-VARIABLE-DEFAULT: **B** (Stroke for width-profile strokes; the customer is still unsure, "erstmal B": revisitable at the demo). This changes the output of existing documents with width-profile paths in a laser operation: the PR names it under "Changes accepted behaviour", and `0101` criterion 24 and `0110` OUTPUT A get amendment lines.
- Frage 466 BURN-ENGRAVE: **A** (Engrave with Stroke hatches the stroke's area).
- Frage 467 BURN-BOTH-AREA: **B** (Both on Engrave: two hatches, the overlap burns twice).
- Frage 468 BURN-DASHES: **A** (dashes as drawn, warn for pieces under 1 mm).
- Frage 469 BURN-NO-STROKE: **A** (burns nothing, dimmed, one warn line).

**Frage 480 (BURN-UNSET-LOOK): How does the unset operation row look?** (from `ux-notes.md`) Open, default applied.
- A: Three segments; the value(s) items get by default are marked with a dotted ring, nothing pressed; a button "Automatic burn" returns a set row to unset.
- B: A fourth segment "Automatic" next to Path, Stroke, Both. Explicit, but a longer strip.
- C: No unset state: the row always holds a value. Simplest, but a width-profile path then needs Stroke set by hand or the operation forces one rule.
Recommendation: A. Default if unanswered: A (applied).

## Also in this PR

- Operation pill: 4 px more padding left and right than `0165`, i.e. 6 to 10 px (customer 2026-11-28, with a screenshot: "the pill is still a bit tight"); in slice 1.
