# CNC operations: the fourteen operations the customer wants on a CNC page, and V-carve roughing

Status: Draft (slices 1 and 2 are `bn46-cnc-flat-and-round-operations`, their meaning lines of Face, Bore, Chamfer and Dogbone Slot confirmed by the customer 2026-12-09 (Frage npax A; Frage eesn B confirmed with it); base `0161` slices 12 to 14 in build; epic overview; each slice becomes its own spec when the customer has signed off its meaning lines; Fragen a48e, 6qek, eesn, 4ryg run on their defaults, the customer was told 2026-12-07)
Priority: Should
Origin: Customer 2026-12-07 (translated): the operation list of another CNC program (MillMage's operation settings reference) "copied straight from MillMage" as the CNC operations he wants: V-Carving, 3D Relief Roughing, 3D Relief Finishing, Texturing, Fluting, Dogbone Slot, Pocket, Rest Pocket, Profile, Chamfer, Surfacing, Face, Bore, Drill. Plus: "for the V-carve, roughing would be a practical add-on to take load off the fine V-carve bit." Everything marked **(Proposal)** is the product owner's and vetoable at the demo. Builds on `0161` (cnc-output), `hhhm` (cnc-materials), the controller story (tool-change output).

## User value

As a maker who cuts signs, parts and reliefs on a CNC mill I want the usual set of operations in one place, each with a one-line meaning I can read before I use it, so that I do not need a second program for facing a board, rounding a corner for a fitting part, or clearing a V-carve with a sturdy tool first.

This is an **epic overview**, not fourteen full stories. It fixes what each operation means (the customer signs each meaning line off, CLAUDE.md section 3), what exists, and the order of slices. Criteria are written per slice, later, in that slice's own spec.

**What other tools do.** MillMage, Carbide Create, VCarve and Fusion 360 all offer this family. Reading of the public MillMage reference (own words): operations are "assign shapes, pick a tool from the library filtered for the operation, set start and final depth, depth per pass, step-over, entry type (plunge or zig-zag ramp), feeds and speeds". Curvyo already has the common part (page tool list, depths, step-over, entry, tabs, simulation, controllers); the new operations are mostly new toolpath builders on top of it. What we do better: the virtual machine with the 2.5D height map and 3D view shows every operation's effect before any metal is cut (the customer has no CNC machine, `0161` Frage 426 C).

## What exists today (reading of `curvyo-cnc-core` and `0161`, 2026-12-07)

- `OpKind` has **Profile** (outside, inside, on the line, tabs), **Pocket** (offset rings; slices 13 to 15 Ready: Adaptive and Plunge clearing, signed Offset, several passes with several tools, Edge radius with a ball), **Drill** (plunge in pecks at the centre of each item) and **V-carve** (V-bit along the medial axis, depth from the bit angle; slice 12 Ready: Max depth limited to the bit's cutting length).
- Tool kinds: Flat, Drill, Ball, V-bit. Tool changes (M0 pause, probe, `M6`), grouping by tool, dialects, virtual GRBL, 2.5D height map and 3D view (`0161` slices 6 to 10) are Done. Optional stock (slice 11) Done.
- No height-map **input** exists: the height map in `curvyo-cnc-core` is the simulation output, not a model to carve.
- Not in the code: Face, Surfacing, Bore, Chamfer, Dogbone, Rest pocket, Fluting, Texturing, 3D relief, V-carve roughing.

## The operations (the customer confirms each meaning line)

"Takes": C closed paths, O open paths, P points (centres of items), H height map. "Have": Done = built, Ready = specified and Ready, Missing.

| Operation | One-line meaning (plain words) | Have | Takes | Tools | Main settings |
|---|---|---|---|---|---|
| Profile | The tool follows an outline, outside, inside or on the line, and cuts the part free, with tabs that hold it. | Done (`0161` 1, 4) | C, O | flat, ball | side, depth, step-down, tabs, direction |
| Pocket | Removes all material inside a closed outline down to a depth. | Done (`0161` 3); Ready slices 13 to 15 (clearing, offset, passes) | C | flat, ball | depth, step-over, clearing, offset, passes |
| Drill | Plunges straight down at the centre of each item, in pecks. | Done (`0161` 3) | P (centres) | drill, flat | depth, peck, retract |
| V-Carving | A V-bit follows the middle of a closed shape (or an open line) and goes deeper where the shape is wider, so the walls get sharp slanted sides. | Partly: closed shapes Done (`0161` 4), depth limit Ready (slice 12); open lines missing | C, O (Proposal) | V-bit | max depth, step-over, finish step-over, flat bottom |
| V-carve roughing | A flat end mill first clears the wide areas the V-bit would otherwise have to dig out slowly, then the V-bit cuts only what is left. | Missing | C | flat + V-bit | rough tool, leave, depth |
| Rest Pocket | A smaller tool cleans the corners and narrow spots that a bigger tool in an earlier Pocket could not reach. | Missing (`0161` Out of scope "rest machining") | C | flat, ball | previous tool diameter, leave, depth |
| Chamfer | A V-bit cuts a slanted edge of a chosen width along an outline. | Missing | C (O Proposal) | V-bit | side, chamfer width, tip offset, tabs |
| Dogbone Slot | Cuts a little extra into each inside corner of a rectangular slot so a square-cornered part fits into it. | Missing | C (rectangles) | flat | style (inline, side, minimal), depth |
| Surfacing | Levels the whole machine bed (the waste board) with a big tool so it is flat to the machine's axes. | Missing | C or the work area | large flat (face mill) | area, depth, step-over, pattern |
| Face | Takes the top of the workpiece down to a flat surface and the wanted thickness inside chosen shapes. | Missing | C | flat | area, final depth, raster angle, step-over |
| Bore | Cuts a round hole larger than the tool, by circling the tool around inside a circle, usually in several turns down. | Missing | C (circles only) | flat, ball | direction, stock to leave, depth per turn |
| Fluting | Carves a groove along a line or an outline, with a gentle slope in and out, for decorative grooves. | Missing | O, C | ball, V-bit | width, depth, ramp in/out style and length |
| Texturing | Fills the inside of a closed shape with back-and-forth cuts that dip in and out of the material, for rough surface look. | Missing | C (limiter C) | ball, V-bit | raster angle, segment length, depth range, step-over variance |
| 3D Relief Roughing | Quickly removes most of the material around a 3D shape with a bigger tool, leaving a little for the finish. | Missing | H (+ C limit) | flat, ball | step-over, depth per pass, leave, pattern |
| 3D Relief Finishing | Cuts the fine surface of the 3D shape with a small ball tool following the height map. | Missing | H (+ C limit) | ball | step-over, pattern, depth range |

Differences to MillMage, own choices (**Proposal**): Pocket, Profile, Drill keep their `0161` meaning; Curvyo's Profile "on the line" and tabs stay. MillMage's Drill offers Spot and Countersink types: `0161` Drill has Plunge and Peck only; the other two are **Out of scope** here unless the customer asks.

**Surfacing versus Face in MillMage's sense.** Surfacing is a Pocket-style operation for the machine's bed: it flattens the waste board so everything later is cut parallel to the axes, with a big tool; Face works on the workpiece: it removes material inside shapes to a flat top at the wanted thickness, with a flat end mill (plunge or ramped entry, raster angle). The toolpath is the same (clear an area in passes); the difference is the target, bed versus part.

## V-carve roughing, written out

Problem: a V-bit cuts a wide area only slowly and wears at its fine tip; deep, wide shapes make it plough through all the material.

1. Flat tool **clears the area** inside the shape down to a **rough depth**, the deepest level where the flat tool (width = its diameter) does not cut beyond what the V-bit's walls would remove at the same depth; so the roughing never goes through a V-bit wall (ruining the sharp slanted sides). Geometry: at depth d the V-bit leaves a wall that stands back from the outline by `d * tan(angle/2)`; the flat tool may clear the area offset inward by that amount plus its own radius plus the **Leave** (default 0.3 mm, **Proposal**), at depth d. It repeats per level, to the V-carve's max depth (or the flat tool's cutting length).
2. The **V-bit pass** then runs as today, but only where the flat pass did not already take the material: the carve axis is cut at full depth (the narrow parts and the walls), the wide flat areas have no material left above the rough depth.
3. In the job: one operation "V-carve" with an option **Roughing** and a **Roughing tool** (flat end mill from the page's tools); it appears as two steps in the Toolpath view (flat pass first, then V-bit pass), with a **tool change** between them (`0161` slice 6: M0 pause on GRBL, `M6` on other dialects, probe), grouped by tool like other passes (`0161` criterion 73's Group by tool never moves a pass before the one it depends on, as slice 15 handles passes). The simulation (height map, 3D view) shows both tools' result; a warn check if the flat tool is wider than the narrowest part of the shape (nothing to clear there, it is skipped, no error). Whether this is an option or its own operation is Frage 6qek.

## Proposed build order (slices, each tried on the virtual machine; Proposal, Frage a48e)

Sizes S small, M medium, L large. Each slice later becomes its own spec; each ends with a demo on the virtual GRBL and the 3D view.

0. **Already there or Ready** (no work here): Profile, Pocket, Drill, V-Carving; `0161` slices 12 to 15 are built first, they are the base the rest uses.
1. **Flat areas** (S): Face and Surfacing (Pocket-style raster of one area; Frage eesn decides one or two entries).
2. **Round and corner details** (S to M): Bore (circles), Chamfer (V-bit, reuses Profile's offsetting and tabs), Dogbone Slot (rectangles).
3. **Rest and rough** (M): Rest Pocket (needs the previous tool's diameter and the material model of `0161` slice 9), V-carve roughing (needs slice 12, tool change and the material model).
4. **Grooves and surfaces** (M): Fluting (ramped groove along a path), Texturing (raster with ramping; step-over variance).
5. **3D relief** (L, last): the height-map input (Frage 4ryg), 3D Relief Roughing, then 3D Relief Finishing. The 3D relief builds on the 2.5D height map (simulation) already in the crate; the input and the surface-following paths are new.

## Dependencies

- `hhhm-cnc-materials`: every new operation takes feed, spindle speed, depth per pass and step-over from the material's row of its tool kind (flat, ball, V-bit, drill); Face, Surfacing and 3D roughing need the step-over; Surfacing needs a "large flat" row (the flat row serves). Build order: slices 1 to 2 of `hhhm` before slice 1 of this epic so no operation gets its own numbers (**Proposal**).
- Controller story (`*-cnc-controllers`): tool-change output (M0, `M6`, probe) per dialect; V-carve roughing, Rest Pocket and 3D relief (two tools) use it; they work on GRBL with the manual change of `0161` slice 6 without it.
- `0161` slices 12 to 15 (V-carve depth limit, clearing, offset, passes) first: roughing and Rest Pocket reuse their depth limit and passes.

## Acceptance criteria

Written per slice, in each slice's own spec, after the customer has signed off the meaning lines (Frage 6qek and the table above). This overview has no criteria of its own beyond:

1. Given the customer has confirmed every meaning line of the table (or changed it), then the slice spec for that operation quotes the confirmed line verbatim as its first criterion (Frage 428 pattern of `0161`).
2. Given a slice spec, then no operation is built before its line is confirmed.

## Out of scope

- Operations beyond the fourteen plus V-carve roughing; 4th axis, 5-axis, lathe; tool-length probing beyond `0161`.
- MillMage's own file format, project import or its Tool Library; copying its text or look.
- Drill types Spot and Countersink, helical or spiral entry for every operation (each slice decides its entry; plunge and ramp first), cutter radius compensation.
- Automatic recognition of shapes (Bore takes true circles and regular polygons of 16 or more sides; Dogbone takes rectangles; others get a notice, no guess).
- True rest machining from arbitrary earlier operations (Rest Pocket needs one earlier Pocket and its tool diameter, or the material model).
- STL slicing, 3D modelling or sculpting; the model input is Frage 4ryg.

## Questions for the customer (2026-12-07)

Frage a48e (CNC-OPS-ORDER): Build order
- A: as in "Proposed build order": flat areas, round and corner details, rest and rough (with V-carve roughing), grooves and surfaces, 3D relief last.
- B: V-carve roughing first (your stated priority), then A's order.
- C: another order, named by you.
Recommendation A: the cheap slices are quick demos; roughing needs the V-carve depth limit (`0161` slice 12) and the tool change first anyway. Default if unanswered: A.

Frage 6qek (VCARVE-ROUGH): V-carve roughing is
- A: an option of V-Carving ("Roughing" with a flat tool), one operation, two tools, two steps in the job.
- B: its own operation next to V-Carving, which the maker adds first and then V-Carving cuts the rest.
Recommendation A: the two steps depend on each other (the V-bit pass only cuts what the flat tool left); one operation cannot be put in the wrong order and the shape is picked once. Default if unanswered: A.

Frage eesn (FACE-SURFACING): Surfacing and Face
- A: two operations as MillMage has them (Surfacing levels the bed, no shape needed and the area is the work area; Face flattens the workpiece top inside chosen shapes).
- B: one operation "Face", its area is a shape or, when none is picked, the whole work area.
Recommendation B: the toolpath is identical and the maker sees one name; the bed case is "Face with the whole work area". Default if unanswered: B.

Frage 4ryg (RELIEF-INPUT): What 3D relief takes
- A: a grey-scale image as height map (white high or low, switch; the image is an object on the page) in the first slice; STL later.
- B: an STL model (top-down height from it) in the first slice; images later.
- C: both in the first slice.
Recommendation A: it needs no 3D file reader or new dependency (the image kind and its import exist), it covers reliefs and heightmaps from other programs; STL then follows as a conversion into the same height map. Default if unanswered: A.

## Follow-ups after bn46 (product owner, 2026-12-12)

The customer asked for "the plotter, CNC and embroidery side of the bn46 follow-ups". `bn46` names no plotter or embroidery follow-up; it names CNC findings and CNC out-of-scope items. The candidates below come from `bn46` (Findings from the build, Out of scope), this epic, `0161`, `0159`, `0160`, `docs/technical-debt.md` and `docs/requirements.md`. "Meaning" = a new operation or behaviour whose one-line meaning the customer confirms before it is built (`CLAUDE.md` §3). No criteria are written for any of them.

| # | Family | Candidate | Size | Needs meaning confirmation |
|---|---|---|---|---|
| 1 | CNC | `bn46` build findings: Chamfer's sloped face measured on the height map (criterion 29), the frame budgets of Face, Chamfer, Dogbone, Bore (15, 32, 41), the cutting-length warn for Pocket and Bore (`0161` criterion 143), an island inside a hole of a Face; two modules over 500 lines (`docs/technical-debt.md`) | S to M | no (fixes and tests) |
| 2 | CNC | Rest Pocket (this epic, slice 3) | M | yes: the table's line "A smaller tool cleans the corners and narrow spots that a bigger tool in an earlier Pocket could not reach." is not yet confirmed |
| 3 | CNC | V-carve roughing (Frage 6qek, default A: an option of V-Carving) | M | yes (the Frage is unanswered; the customer asked for it on 2026-12-07) |
| 4 | CNC | Fluting and Texturing (slice 4) | M | yes, both lines |
| 5 | CNC | 3D Relief Roughing and Finishing (slice 5; Frage 4ryg input) | L | yes, both lines and the input |
| 6 | CNC | V-Carving of open lines (table: "O (Proposal)") | S | yes |
| 7 | CNC | Out of `bn46`: a ramp or helix entry for Profile, Pocket, Drill and V-carve; Face patterns (one-way, spiral); Chamfer of open paths; Drill Spot and Countersink | S to M each | yes (they change accepted behaviour or add operations) |
| 8 | Plotter | Cutting plotter: slice 11 Maker 3 direct drive (parked, waits for the customer's USB captures); registration marks for print-then-cut (R-MFG-CUT-002, Could; `0121` slice 1 is Done but "something is still missing", slices 2 and 3 Later) | L / M | direct drive: no, it waits for data; print-then-cut: yes |
| 9 | Embroidery | `0160` slices 16 (stitch font tile specimen and Install all, S), 17 (Lettering operation, L) and 18 (Select bar ">>" and "<<", S): Ready, already specified; the four Frage 515 items | S, L, S | no (already Ready) |

**Frage s40h (BN46-FOLLOWUPS): what does "the plotter, CNC and embroidery side of the bn46 follow-ups" mean, and in what order?**
A: only the work that needs no new meaning: row 1 (bn46 findings and tests, CNC) and row 9 (embroidery slices 16 to 18); plotter has nothing without hardware data or a meaning line (rows 8). B: A plus the CNC operations of rows 2, 3 and 4 after you confirm their lines (Rest Pocket, V-carve roughing as an option of V-Carving, Fluting, Texturing), in the order of the epic's build order; then plotter print-then-cut if you confirm its meaning. C: everything but row 5 (3D relief, large) and row 8's direct drive. Recommendation: A now, with the meaning lines of rows 2 to 4 put to you at the same time so B can start right after. Default: A.

### Built for Frage s40h default A (implementer, 2026-12-12, `story/machine-followups-hooks`)

- **Row 1 built.** Chamfer's sloped face is measured on the height map (`bn46` criterion 29). The frame budgets of criteria 15, 32 and 41 have tests. The cutting-length line of `0161` criterion 143 exists for Pocket and Bore; neither kind takes a V-bit yet, so it is quiet. An island inside a hole of a Face is faced and gets its own contour. `session/cnc/job.rs` and `operation_symbol.rs` are split. Details are in `specs/bn46-cnc-flat-and-round-operations/plan.md`, "Follow-ups (b2jm row 1)". The `unmeasured` key of `service.json` is the Cut metres counter of `zxzg`, not a frame budget, so nothing uses it here.
- **Row 9.** Slices 16 and 18 were already built (commit `f840d7529`, on `main`). Slice 17 (Lettering) is built except the Size field of criterion 188 and Lettering being created on Sew (criterion 189). Of the two remaining Frage 515 items, "Licence was X" is built. The source words stay open, because they need a shared-name pass over the whole font library. Details are in `specs/0160-embroidery/plan.md`, "Slice 17".

## UX notes

Filled in by the ux-engineer per slice (the Select bar's operation picks and the Value fields exist: `0161`).

## Links

Requirements: R-MFG-CNC-001, R-MFG-CNC-002, R-MFG-CNC-006, R-MFG-CNC-008, R-MFG-CNC-010, R-MFG-CNC-012  `specs/0161-cnc-output/`, `specs/hhhm-cnc-materials/`  PR: -
