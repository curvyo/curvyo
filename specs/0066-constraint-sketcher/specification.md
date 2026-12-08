# Constraint sketcher: construct geometry from constraints, dimensions and formulas

Status: Part A Done (revisions 1 to 5: (PR #228, #237, #241; revision 5 merged 2026-11-01); revision 6 (2026-11-19, AC53 to AC63: count parameters, Repeat, Mirror axis) Draft (Fragen 275 and 276 decided A; not Ready: architect addendum and UX notes for the new tools missing); not finished (customer 2026-12-08): revision 6 is still to be built
Priority: Should
Origin: Customer (2026-10-17; expanded and accepted 2026-10-30).

The customer wants editable constrained construction for laser cutting and CNC,
comparable to a SolveSpace sketch or FreeCAD Sketcher. The accepted feature
includes the complete criteria below, including named parameters and formulas;
it is not the original lines/circles-only alternative. The accepted shell uses a
Vector/Sketch workbench selector above Properties, sketch-specific left tools,
one existing floating tool-options bar and a Sketches Properties tab. The
customer's final UI correction removes the demo's bottom state bar: all sketch
states and diagnosis belong in Sketches.

## User value

As a maker cutting and milling parts that must fit, I want to specify dimensions
and geometric relationships once and edit them later, so that changing a plate
width or hole-spacing formula updates the constrained part and its linked clones
without manually repositioning nodes.

## Accepted operations

- **Page sketch:** edit the single Sketch object on its own source page, containing
  construction entities, constraints, dimensions and parameters. No New sketch
  action or multi-sketch picker is required.
- **Compose sketch:** place a Linked clone of the source-page sketch on a composition
  page; edits to the original propagate through the existing clone mechanism.
- **Edit sketch:** enter its Sketch workbench to change its entities and rules.
- **Vector / Sketch:** switch editing context without converting or discarding
  the sketch; switching context alone does not change the document.
- **Apply constraint:** add the selected geometric relationship between valid
  selected sketch entities.
- **Driving dimension:** set a length, distance, radius, diameter or angle that
  the solved geometry must satisfy.
- **Reference dimension:** display a measured value without driving geometry.
- **Parameter / formula:** name a typed value or expression that drives dependent
  parameters and dimensions.
- **Polyline:** create a connected open or closed chain of lines and arcs, switch
  construction mode with Alt, and continue from an explicitly chosen open endpoint.
- **Circle / ellipse variant:** construct the same analytic entity using the
  explicit point-picking method selected in the tool-options bar.
- **Straight slot:** create a centreline-and-width shape with tangent straight
  sides and semicircular caps that remain constrainable.
- **Fillet:** replace a corner with a radius-controlled tangent rounding while
  preserving constraint intent, or refuse the edit without changing the sketch.
- **Inspect:** locate a constraint's entities or inspect the selected geometry's
  freedom, fixing relationships and diagnosis.
- **Remove constraint:** delete the selected relationship and solve the remaining
  sketch; the edit is undoable.
- **Convert to paths:** replace the parametric sketch with ordinary solved paths
  in one undoable edit.

## Acceptance criteria

1. Given a new or existing sketch, then the maker enters **Sketch** using the workbench selector above the right Properties panel and draws points, lines, polylines, arcs, circles, ellipses, rectangles and straight slots. Every resulting entity is constrainable. Selecting **Vector** returns to ordinary document editing with the sketch still editable as one object; re-entering restores its entities and relationships.
2. Given a valid entity selection, then coincident, horizontal, vertical, parallel, perpendicular, tangent, equal, fixed, symmetric and midpoint are discoverable named constraint tools in the existing **left tool rail**, with settings in the existing single top tool-options bar. Sketches Properties inspects existing relationships rather than presenting a wall of creation actions. ~~Settings in the existing single top tool-options bar.~~ *(Superseded in part by AC24 and AC34, revision 2, 2026-10-31: the rail is the one home of constraint tools; no tool-options bar for Sketch tools where avoidable.)* Tool eligibility and invalid selections are explicit. Applying a valid action adds that relationship and updates the solved result.
3. Given dimensions, then distance, length, radius, diameter and angle support unit-aware values (mm by default), direct double-click editing and an equivalent keyboard-accessible editor in Sketches. Driving dimensions and reference measurements are distinguished. Named parameters and formulas are included in a dedicated **Parameters** Properties tab with an fx symbol: names, expressions, units and resolved values are inspectable, and dependencies propagate into driving dimensions and solved geometry. For example, length parameters `width = 80 mm`, `edge_margin = 10 mm` and `hole_spacing = width - 2 * edge_margin` resolve to 60 mm; changing width to 100 mm resolves to 80 mm. Unknown names, cycles, incompatible units and invalid expressions identify the entry to fix and preserve the last valid values and geometry.
4. Given a newly created page sketch, then its local origin (0, 0) is initially at the page centre (page width / 2, page height / 2), independent of viewport pan/zoom. It is fixed by default and may be explicitly moved or released. Existing geometry is not silently repositioned by page resizing; initial placement and later explicit edits remain distinct.
5. Given the sketch, then the **Sketches** Properties tab shows its inspectable DOF count and text diagnosis. Under-constrained, fully constrained, redundant, conflicting and solver-failure states are distinct. Geometry uses matching visual cues, with colour never the only signal; a valid zero DOF means fully constrained. If no valid count exists, show unavailable rather than a misleading zero. No bottom demo-state bar or separate diagnostic strip is added to the product.
6. Given a drag of free sketch geometry, then the remaining geometry follows its hard constraints at pointer speed (under 16 ms of thread CPU per frame for the 100-entity workload, to be verified by the feasibility spike). A request beyond feasible movement stops at the constraint limit; it does not break constraints. Numerical failure retains the last valid solution and is diagnosed as failure rather than falsely as over-constraint.
7. Given conflicting or redundant constraints, then Sketches identifies the affected constraints, links them to highlighted geometry and allows an explicit edit or removal. Redundancy alone does not imply contradiction. Solver failure does not prove a conflict. A contradictory change retains the last valid shape while the affected relationships remain inspectable; repairs are undoable. No globally minimal conflict-set guarantee is implied without solver evidence.
8. Given Convert to paths, then the result is ordinary paths, with analytic curves approximated as Béziers within 0.01 mm and closed where sketch loops close. Constraint symbols, dimension annotations and parameter controls are not output geometry. Conversion is one history step and undo restores the editable sketch.
9. Given a sketch on its own source page, then composition on another page uses Linked clones. Changing a source dimension or parameter updates those clones under existing placement/style rules. A clone does not become an independently editable constraint system; entering its Sketch editing context opens the source page and original. Composition does not require moving or independently copying the original graph onto the composition page.
10. Given saving and reopening, then geometry, constraints, dimensions, named parameters, formulas and the information needed to restore the last valid editable result survive. The architect decides the authoritative model, format version and reader behaviour in the model ADR before implementation. Curvyo is unreleased SID: no migration or retrofit into existing old readers is required, and no unsupported older-reader fallback is promised.
11. Given a completed geometry creation, constraint edit/removal, dimension edit, parameter/formula edit, fillet or drag, then it creates one named history step. Undo/redo restores geometry and associated relationships and values. Preview, diagnosis and workbench navigation add no document history step.
12. Given identical sketch data and starting configuration, then native and WASM solve results agree within 1e-6 mm; the same condition applies to repeated runs on supported platforms. The feasibility evaluation verifies this independently of upstream claims.
13. Given Polyline, then successive clicks create a continuous connected chain of lines and arcs with shared endpoints, without returning to a new unrelated start after each segment. Alt changes the applicable mode once per key press (key repeat ignored) without losing pending input *(extended by AC25 and AC34: this includes the first segment; customer decision Q1)*. Modes cover free line, perpendicular line, tangent line, tangent arc and left/right perpendicular arcs, with angle available as numeric direction. Clicking an eligible existing open line/arc endpoint resumes from that endpoint without a near-coincident duplicate. Clicking the chain start closes it. Enter finishes open when not confirming a numeric step; Escape or right-click discards the live unfinished step and ends continuation, retaining committed segments. Open and closed chains remain constrainable; selected mode intent produces the corresponding valid relationships. The standalone Arc tool also continues from an explicitly picked open line/arc endpoint in its start-first construction, reusing that endpoint identity; a centre-first variant keeps its explicit centre role and offers a discoverable start-first continuation route.
14. Given Circle or Ellipse, then construction variants are explicitly named ~~in the existing floating tool-options bar~~ *(superseded by AC35: variants cycle with Alt inside one rail tool and the active variant is named by the on-canvas label)*. Circle supports centre/radius and three-point construction; Ellipse supports centre/axes and axis-endpoints/third-point construction. Previews identify the centre, axes or construction picks. Degenerate input refuses completion without discarding earlier picks needed to correct it. The result remains analytic, constrainable geometry; choosing a construction method alone does not silently create persistent external-reference constraints.
15. Given Slot, then the maker picks its two centreline ends and width to create a straight slot with connected tangent line/arc boundaries. Width and centre spacing are editable, constrainable values. Curved slots are outside this feature.
16. Given a valid corner, then Fillet previews a radius-controlled rounding while preserving applicable constraints and dimensions through explicit entity-reference remapping. If the rounding cannot preserve existing relationships, it identifies affected constraints in Sketches and leaves the sketch unchanged; it never silently drops constraints. Cancellation restores the original corner; commit and undo preserve the associated topology and relationships as one edit.
17. Given constraint inspection, then selecting a constraint locates its entities and selecting geometry allows inspection of remaining freedom or the relationships fixing it. Sketches contains the corresponding status, DOF and diagnostic controls; the canvas highlights the geometry and annotations. Conflict, redundancy and numerical failure remain distinguishable without colour. Exact per-entity classification and conflict diagnostics must be verified in solver evaluation.
18. Given the Sketch workbench, then the existing canvas, rulers, Properties tab strip and floating tool cards remain the application shell. The selector above Properties identifies **Vector / Sketch**; **Sketches** identifies the active page sketch and inspects existing constraints, dimensions and all state/diagnosis; named parameters/formulas live in a separate **Parameters** tab (fx). The left floating tools change with workbench; ~~construction variants and active-tool settings use the existing single floating top bar~~ *(superseded by AC34/AC35: Sketch tools show no tool-options bar where avoidable; modes and variants are cycled with Alt and named by an on-canvas label)*. There is no additional app header, breadcrumb/Finish bar, second constraint toolbar or bottom state bar. Ordinary Bézier Pen, Star and Polygon are not copied into Sketch by default. Active editing scope and the route back to Vector are explicit. Future work contexts do not authorize implementing manufacturing, simulations or an extension framework here.

19. Given a page, then Sketch workbench directly edits that page's one owning Sketch object, without New sketch or an active-sketch picker. Changing page changes editing scope and cancels only unfinished input. Navigating existing workbench/page contexts creates no history step. Creating a dedicated source page from a populated Vector page is a separate reversible document operation under Proposal A in the revision plan, preserving all existing content. The first durable graph edit can atomically materialize an absent page sketch, including defining a parameter before drawing geometry. Save/reopen, undo/redo, deletion/recreation and concurrent first creation preserve the singleton and stable references. Linked clones remain derived objects under AC9, not additional editable sketch systems. Exact copy/paste/clone reconciliation belongs to ADR0026 and must not silently merge or discard graph intent.
20. Given Sketch construction, then Tab enters its numeric entry *(placement superseded by AC33: the entry is anchored at the object on the canvas, not in a separate bar; all other behavior of this criterion stays)* with the relevant value selected and Tab/Shift+Tab cycle the visible fields (line length/angle, circle/arc radius/angle as applicable, rectangle width/height). Enter confirms the valid current step; invalid input retains focus and last valid geometry. Escape/right-click never commits geometry. Escape works with canvas, numeric draft, drag and all multi-pick phases; completed operations remain. A subsequent Escape returns to Select. Right-button press/release/contextmenu cannot masquerade as a left click or cancel twice; idle context-menu behavior remains.
21. Given Sketch, then Vector snapping settings, targets, axis masks and held-Alt inversion do not affect Sketch drawing or moving. Automatic inference is limited to local sketch axes: a proposed axis relationship is visible before commit and becomes an inspectable constraint on confirmation (X axis fixes local y = 0; Y axis fixes x = 0; their intersection fixes both). Explicit endpoint connectivity/closure and tangent/perpendicular mode intent are retained, not treated as general snapping. Alt changes modes in drawing context (key repeat ignored; AC25/AC34); established Alt selection behavior and native text/system chords remain context-scoped.
22. Given selection, then point/endpoint, analytic edge and dimension/constraint are distinct selectable targets with consistent hover/selection feedback. Shift toggles membership; marquee containment/crossing and Ctrl removal follow existing Curvyo conventions. Tied overlapping targets can be disambiguated without accidental dragging. Constraint tools accept preselection or collect eligible references and do not silently ignore incompatible members. Selecting a relationship highlights its participants; selected geometry can be inspected. Selection is preserved across successful compatible edits and cleared only when its targets cease to exist or the user changes it.
23. Given the dimension tool and selected geometry, then it offers the relevant length, distance, angle or radius/diameter ~~in the existing tool-options bar~~ *(superseded by AC34: the kind follows the selection and alternatives cycle with Alt, labelled on canvas)*; alternatively it collects references interactively. A circle/arc selection makes radius editing directly discoverable. The maker positions the annotation and enters a value/expression using the existing numeric-entry style; reference output remains read-only. Existing dimensions edit their expression without adding a duplicate relationship. Constraint creation stays in the existing tool rail and single top bar; no additional floating constraint toolbar is introduced.

## Customer revision 2 (2026-10-31)

Origin: Customer feedback after trying the revision build. Items marked *Proposal*
are product-owner details the customer has not accepted yet. AC6 and AC13 are
extended, not replaced, by AC25-AC29. The angle stops in AC28 are the product's
one table (multiples of 15 and of 22.5 degrees, `curvyo-ui-core/src/angle_snap.rs`),
as the Pen uses them (R-EDIT-047, `0072`). Field reference: FreeCAD Sketcher shows
dimensions and constraint symbols permanently on the canvas; SolveSpace does the
same; LightBurn has no constraints. We do better by keeping the numeric entry at
the object, one key (Alt) for every mode and variant, and no options bar in Sketch.

24. Given the Sketch workbench, then every constraint tool of AC2 (coincident, horizontal, vertical, parallel, perpendicular, tangent, equal, fixed, symmetric, midpoint) and the dimension tool appear as buttons in the left tool rail, grouped as draw, constrain and dimension, each with a tooltip naming the tool (no shortcut letters, UX notes Revision 2; lead 2026-10-31). Choosing one with a valid preselection applies it as in AC2. No constraint can only be created from Properties.
25. Given a polyline with its start point placed and no segment committed, when the maker presses Alt (once per press, key repeat ignored), then the mode of the first segment changes to the next applicable mode, the preview and the on-canvas label update at once, and pending numeric input is kept. Cycling works identically for the first, second and every later segment; a test cycles all applicable modes on segment 1.
26. Given a polyline of any length (tested at segment 1, 2, 3, 5 and 8) in tangent-arc or perpendicular-arc mode, when the cursor moves to either side of the tangent or start direction, then an arc preview is always visible: the inner side produces a concave arc (opposite sweep to the outer side) and the outer side a convex one, and the preview switches sides continuously with no frame without an arc. Only when the cursor lies on the tangent line itself is the arc degenerate; the preview then shows a straight segment marked as degenerate and refuses commit.
27. Given line, polyline or arc construction and the cursor within the capture radius of an existing open endpoint, or of the chain start, then the point under construction is pulled onto that endpoint and a capture marker (ring plus "Endpoint" label) shows on it before the click; outside the radius there is no pull. Commit reuses the existing endpoint identity (no duplicate near-coincident point; closing a chain yields one shared point). Capture starts at 12 and releases at 16 screen pixels at any zoom (*Proposal*, lead 2026-10-31, as UX notes). The pull ignores all Vector snapping settings; when several endpoints are in range, the nearest wins.
28. Given a Sketch drawing step with a free direction (free line, polyline free-line mode, slot centreline), when Ctrl is held, then the direction from the segment start to the pointer snaps to the nearest angle stop, measured from the sketch local X axis, keeping the pointer distance as length; the angle shows in the live readout; releasing Ctrl restores the free direction. Ctrl has no effect in tangent or perpendicular modes, whose direction is fixed by the mode. When an endpoint capture (AC27) is in range, the capture wins. Customer decision Q2 (B): when the locked angle is 0, 90, 180 or 270 degrees the commit also adds a Horizontal (0, 180) or Vertical (90, 270) constraint, shown before commit exactly like the axis inference of AC21 and inspectable afterwards; at every other angle stop the lock only positions the point and adds no constraint. A test commits at 0, 90, 180, 270 and 45 degrees and asserts the constraint list.
29. Given unconstrained geometry of every entity kind (point, line, circle, arc, ellipse, rectangle and slot members), when the maker drags it with the mouse in Select, then it moves with the pointer: a point moves itself; a line, circle, arc or ellipse dragged by its edge translates as a whole, an endpoint or centre moves only that point; remaining geometry follows hard constraints, stops at the constraint limit as in AC6, and fixed geometry does not move. The 16 ms budget of AC6 applies to each kind. One drag is one history step; Escape mid-drag restores the start state. Tests drag each kind, including an arc and a circle, before and after adding a constraint.
30. Given Select in Sketch, when the pointer hovers geometry that can be dragged, then the cursor is an open hand; while a drag is in progress it is a closed hand; over fully fixed geometry, over non-draggable annotations or during a drawing tool it is the tool's normal cursor. The cursor state is asserted in the actual event path for hover, press, drag, release and Escape.
31. Given driving or reference dimensions, then each stays permanently visible on the canvas in the Sketch workbench (no selection or hover needed) as an annotation: linear (length or distance) with two extension lines, a dimension line with arrowheads and the value text on or beside it ("50 mm"); radius with a leader from the arc or circle ("R 25 mm"); diameter ("⌀ 50 mm"); angle with an arc between the lines and arrowheads ("45°"). Text uses the display unit and shows the resolved value of an expression. A reference dimension is distinguishable without colour (parentheses and a dashed line, "(50 mm)") from a driving one. Text keeps constant screen size at every zoom; label position is draggable and persists (existing dimension label position). Hover or selection highlights the annotation and the dimensioned entities; double-click edits as in AC3. Annotations are never output geometry (AC8).
32. Given geometric constraints, then each shows a small symbol next to the constrained geometry: horizontal, vertical, equal, tangent, coincident, perpendicular, parallel, fixed, symmetric, midpoint and the axis relations of AC21. Symbols keep constant screen size, do not overlap each other (stacked or offset when several share a place), carry an accessible name, and selecting one selects that constraint and highlights its participants (AC22). A conflicting or redundant constraint's symbol also carries the AC5 non-colour marker. The icon source and its licence are recorded in the repository attribution before the story is accepted (lead). There is no display switch (customer decision): above 150 annotations (symbols plus dimensions) in one Sketch the display thins automatically (UX notes decision A), and a test with 151 annotations asserts that selected, hovered and conflicting annotations stay visible. *Proposal (not vetoed):* geometry the solver reports as fully constrained is drawn green, with a non-colour marker in Sketches per AC5.
33. Given Tab or a dimension edit, then the numeric entry fields appear on the canvas directly at the object being drawn or edited, in the existing Curvyo entry style (`0052`): line length near the segment midpoint and angle near its start, circle or arc radius at the radius leader, rectangle width and height at the matching edges, slot width at its edge, fillet radius at the corner, an edited dimension at its text. Fields stay inside the visible canvas (they move to the other side near an edge), do not cover the live cursor point, follow pan and zoom, and keep AC20's Tab, Enter and Escape behavior. There is no separate numeric bar.
34. Given any Sketch tool, then there is no polyline mode dropdown and no tool-options bar for Sketch tools unless a tool has a setting that cannot be expressed by Alt or an on-canvas field (such a bar is named in the PR). Pressing Alt (customer decision Q1: there is no M key) cycles the drawing mode once per key press (key repeat ignored) among the applicable modes of AC13 and, for the dimension tool, among the dimension kinds the selection allows. A small label at the start of the current segment names what is being drawn ("Line", "Perpendicular line", "Tangent line", "Tangent arc", "Arc left", "Arc right"), updates on each press and disappears on commit or cancel. Alt cycles all modes, drawing modes and variants; one press moves one step, key repeat is ignored, and AltGr or Alt chords typed into a numeric or text field are text or system input, not a mode change. Alt alone never changes the selection. The label and the mode add no history step and are no output geometry. There is no backwards key; Shift+Alt is left to the established selection behavior.
35. Given the Arc, Circle and Ellipse tools (customer decision Q3, A), then their variants (Circle centre/radius and three-point; Arc start-first and centre-first; Ellipse centre/axes and axis-endpoints/third-point) are cycled with Alt inside the one rail tool, the active variant is named by the on-canvas label, and the rail has no separate variant buttons. Alt is available before the first pick; after a pick it shows a hint to finish or press Escape to change the method, and earlier picks are never discarded silently (AC14).

### Superseded criteria

- AC13: nothing is superseded; the Alt mode key stands and is extended by AC25/AC34 (Q1).
- AC14: variants in the tool-options bar (replaced by AC35, Q3).
- AC18: "one existing floating tool-options bar" for Sketch (replaced by AC34/AC35).
- AC20: the placement of the numeric entry (replaced by AC33); Tab, Enter, Escape stand.
- AC21: nothing is superseded; Alt mode switching, axis-only inference and no Vector snapping stand (Ctrl lock constraints per AC28).
- AC2 and AC23: settings and dimension kind in the options bar (replaced by AC24/AC34).
- AC6: extended by AC29 to all entity kinds; the performance and limit rules stand.

### Customer decisions (2026-10-31)

- **Q1 Drawing-mode key:** no M key. Alt cycles all modes (drawing modes and variants), once per press, key repeat ignored, AltGr and text fields unaffected (AC13, AC21, AC25, AC34, AC35).
- **Q2 Ctrl angle lock:** B. Locks at 0, 90, 180 and 270 degrees add Horizontal or Vertical, visible before commit; other stops only position (AC28).
- **Q3 Variants:** A. Variants cycle with Alt inside one rail tool (AC35).
- **Symbols switch:** none; automatic thinning above 150 annotations (AC32).
- **Dimension text:** "R 25 mm" for radius, "⌀ 50 mm" for diameter (AC31).
- **Fully constrained geometry drawn green:** accepted as Proposal, not vetoed (AC32).

## Customer revision 3 (2026-10-31)

Origin: Customer feedback after trying the revision 2 build (H1-H4). Items marked
*Proposal* are product-owner details the customer has not accepted yet. Extended
earlier criteria: AC2 (Coincident and Symmetric targets), AC3/AC14/AC20/AC33
(creation by click and numeric entry), AC13/AC21 (tool variants), AC24 (selection
first), AC27 (capture applies to every point-creating pick). Field reference:
FreeCAD uses Coincident for point-on-object and Symmetric about a line or point;
SolveSpace has separate point-on-line and point-on-circle constraints; LightBurn
has no constraints. We do better by one Coincident tool for every point-on-thing
case, with the kind named in the result, and by creation that does not require
holding the button.

36. Given any Sketch tool that creates a point (Point; Line; Polyline in every mode, including resumed chains; Arc start-first, centre-first and every pick of both, including the end pick; Circle both variants; Ellipse both variants; Rectangle; Slot), when a pick is within the AC27 capture radius of an existing open endpoint or the chain start, then that pick, not only the first, is pulled onto the endpoint, shows the capture marker before the click, and commits by reusing the existing point identity (no duplicate near-coincident point). Regression test for the reported case: a chain of polyline arc, tangent line, tangent arc, tangent arc back to the start, with the second segment deleted, then an Arc (centre-first) with start pick, centre pick and end pick on the two existing free endpoints leaves exactly two shared endpoints (no new points at the start or end) and no unintended extra constraints. A parametrised test runs the end pick of every tool and variant above against a nearby endpoint. Extends AC27.
37. Given Coincident, then it accepts these targets, each creating one constraint with its kind named in Sketches and in the symbol's accessible name: point and point (as today); point and line, in which the point lies on the infinite line of the segment (*Proposal:* the segment extent is not enforced); point and the sketch X axis or Y axis (axis relations of AC21); and (*Proposal*, customer to confirm) point and circle, arc or ellipse, in which the point lies on the full analytic curve. Solving, diagnosis, dragging (AC6, AC29), save/reopen (AC10), undo (AC11) and Convert to paths (AC8) treat these constraints like every other. Given Symmetric, then it accepts two points and a point (as today), two points and a line, or two points and a sketch X or Y axis; the line or axis is the mirror. A test per target combination asserts the solved position within 1e-6 mm and the DOF change. Extends AC2.
38. Given a creation tool with a press-release-press interaction (Line, Polyline segment, Rectangle, Slot, Circle, Ellipse, Arc picks), when the creation press is released at less than 4 screen pixels from the press point (*Proposal:* 4 px, constant at every zoom), then the tool continues without the button: the shape's preview follows the pointer until the next click, which commits that step (or sets the next pick for multi-pick tools). When the release is at 4 or more pixels, the press-drag-release interaction behaves exactly as today and the release commits. Escape during the follow state cancels the shape and adds no history step. AC27 capture, Alt mode cycling (AC25, AC34, AC35) and Ctrl angle lock (AC28) work in both interactions. A test drives each tool through both paths with identical resulting geometry for identical end points.
39. Given the follow state of AC38, when the maker presses Tab, then the AC33 on-canvas entry opens for the sizes of the shape being drawn (rectangle: width then height; slot: length, angle and width; circle: radius; ellipse: both radii; line: length and angle), Tab moves between fields, and Enter commits. On commit every typed value becomes a driving dimension constraint (or the AC20 expression) and every untyped value stays free, so the DOF count of Sketches reflects exactly the typed fields. Escape in the field cancels as in AC20. The same fields open from the press-drag interaction. A test types the width only for a rectangle and asserts one width dimension, no height dimension, and the matching DOF count. Extends AC20 and AC33.
40. Given geometry selected before a constraint tool is chosen (selection first), when the selection is a valid target of that tool, then choosing the tool applies it immediately in one named history step with no further pick, leaves the tool's normal state unchanged afterwards, and selects nothing new; when the selection is not valid, nothing is applied, no history step is added, and the tool waits for picks with an on-canvas hint naming what it needs. Valid selections, each tested once for result, history step count and undo: Coincident: point + point, point + line, point + X or Y axis, point + circle, arc or ellipse (*Proposal*, as AC37); Horizontal and Vertical: one line, or two points; Parallel: two or more lines; Perpendicular: two lines; Tangent: line + circle or arc, circle or arc + circle or arc, line + ellipse, or two curves meeting at a shared endpoint; Equal: two or more lines, or two or more circles or arcs; Fixed: one or more points or entities; Midpoint: point + line; Symmetric: two points + point, two points + line, two points + X or Y axis; Dimension: whatever the selection allows per AC34 (one line gives length, two points distance, circle or arc radius or diameter, two lines angle). Extends AC24 and AC2; the point + line Coincident case of the customer report is covered by AC37 and tested here.
41. Given a Sketch and each criterion of AC36-AC40, then all new behaviours are exercised in the real event path (pointer press, move, release, key presses) rather than through tool-level helpers, as in AC30.

### Superseded or extended in revision 3

- AC2: Coincident and Symmetric targets extended by AC37; applying with a preselection by AC40.
- AC20 and AC33: numeric entry also reachable in the click-to-continue follow state (AC38, AC39).
- AC24: "valid preselection" is now defined per tool in AC40.
- AC27: capture applies to every point-creating pick of every tool and variant (AC36); radius and release distances unchanged.
- No earlier criterion is replaced; all of the above are extensions.

### Open questions for the customer (revision 3)

- **R3-Q1 Point on curve:** A. Coincident also accepts point and circle, arc or ellipse (recommended, FreeCAD parity); B. only point-on-line and axis now. Default if unanswered: A.
- **R3-Q2 Point on line extent:** A. infinite line (recommended, as FreeCAD); B. segment only. Default if unanswered: A.
- **R3-Q3 Drag threshold:** A. 4 screen pixels (recommended); B. another value. Default if unanswered: A.

## Customer revision 4 (2026-10-31)

Origin: Customer feedback after PR #228 was merged. Decisions R4-SELECT (A) and R4-HV (C) are the customer's; the annotation look is left to UX notes. Extended earlier criteria: AC13 (Polyline end), AC22 (two-point selection), AC31 (annotations), AC34 (Alt cycling), AC40 (selection first). Field reference: FreeCAD Sketcher has separate Horizontal distance and Vertical distance constraints next to the aligned distance, and returns a tool to idle after use unless continuous mode is on; SolveSpace has one distance and a horizontal/vertical toggle; LightBurn has no constraints. We do better by Vector-like tool return (the new shape is selected and draggable at once) and by naming the kind in the annotation.

42. (R4-SELECT) Given any Sketch drawing tool (Point, Line, Arc, Circle, Ellipse, Rectangle, Slot, Fillet) and a completed shape, when the shape commits, then the active tool becomes Sketch **Select** and exactly the new geometry (all entities the commit created, including slot and rectangle members) is selected, as in Vector. Polyline is the exception while its chain is open: each segment continues the chain and the tool stays Polyline; it returns to Select with the whole chain selected only when the chain ends by closing on the start, by Enter, or by Escape after at least one committed segment. Escape with no committed segment returns to Select with the previous selection (AC20). Tests (real event path, AC41) for each tool: draw, assert tool is Select, assert selection equals the created entities, drag one created entity (AC29), and assert the commit is one history step. The tool-change and the selection add no history step.
43. (R4-SELECT) Given the Dimension tool or any constraint tool of AC24, when it applies a dimension or constraint (by pick completion or by selection first, AC40), then the tool returns to Select; the selection afterwards is the geometry the relationship refers to (AC22), the new dimension is not left in an edit state unless its value entry is open (AC33), and the application is one history step. Invalid or cancelled use leaves the tool active, as in AC40. A test per tool asserts the tool is Select after a successful apply and unchanged after a refused one.
44. (R4-HV) Given the Constraints rail card, then it contains two additional dimension tools, **Horizontal distance** and **Vertical distance**, each with a symbol-only button, tooltip and accessible name, grouped with the Dimension tool (AC24). They create driving dimensions measured along the sketch local X axis (horizontal) or Y axis (vertical), as absolute values, for: point and point; point and the origin or the X or Y axis (the distance of the point to that axis along the measured direction); and one line, whose projection length on the axis is dimensioned (the line's two endpoints). Selecting a line and choosing the tool gives its projection length at once (AC40). The existing **Dimension** keeps the aligned (diagonal) distance and is unchanged. Alt is not used to choose horizontal or vertical (AC34 stays for the other kinds).
45. (R4-HV) Given a horizontal or vertical distance dimension, then its annotation (AC31) shows two extension lines, a dimension line parallel to the measured axis with arrowheads, and a value text that names the kind with a symbol, in the style of "↔ 30 mm" for horizontal and "↕ 30 mm" for vertical (exact glyph and placement decided in UX notes; the kind is not conveyed by colour alone). It is editable by double-click and as an expression (AC3), a reference variant is parenthesised (AC31), and it appears in Sketches with its kind named. Driving: changing the value moves the geometry so that the projection onto that axis equals the value within 1e-6 mm, the other axis free. A test sets "30 mm" on a diagonal line between two points and asserts a 30 mm horizontal projection, an unchanged vertical component, and the DOF reduced by exactly one. Save/reopen (AC10), undo (AC11), solve agreement (AC12) and Convert to paths (AC8, annotations not output) treat it like every other dimension.
46. (R4-HV) Given a signed solution, then the dimension keeps the side that the geometry had when it was created (a point to the right of another stays to the right); the value is entered as a positive number. A test dimensions two points, enters a new value, and asserts the order is preserved. Zero is allowed (it makes the points vertically or horizontally aligned) and a negative value or an invalid expression refuses with the entry kept, as in AC3.
47. (R4-HV) Given Sketch Select, then two points can be selected together: Shift-click adds a point to the selection (AC22), a marquee or lasso selects the points inside it together with the edges that qualify under existing Curvyo conventions, and Ctrl removes. Points that are the endpoints of one line may be selected without selecting the line. A test selects two points by Shift-click and another pair by marquee, each in the real event path, and asserts the selection holds exactly those two points.
48. (R4-HV) Given exactly two points selected, then choosing Dimension creates the aligned (diagonal) distance, choosing Horizontal distance creates the horizontal one and choosing Vertical distance the vertical one, each applied at once (selection first, AC40) in one history step; the tool returns to Select (AC43). Choosing a tool with a selection that does not fit it (for example three points) applies nothing and shows the hint of AC40. A test applies each of the three tools to the same two points and asserts the resulting dimension kinds, values and one history step per application.

### Superseded or extended in revision 4

- AC40: the "leaves the tool's normal state unchanged afterwards" for selection-first application is replaced by AC43 for constraint and dimension tools: they return to Select.
- AC34: Alt cycles the dimension kinds the selection allows among aligned, radius, diameter and angle; horizontal and vertical distance are separate tools (AC44).
- AC13, AC20: Polyline ending and Escape behaviour extended by AC42; no other criterion is replaced.

### Customer decisions (revision 4)

- **R4-SELECT:** A. After a completed shape, a dimension or a constraint, the tool returns to Select with the new geometry selected; Polyline only at the end of its chain (AC42, AC43).
- **R4-HV:** C. Horizontal distance and Vertical distance are new tools in the Constraints card; Dimension stays aligned distance; annotations "↔"/"↕" style, UX defines (AC44-AC48).

## Customer revision 5 (2026-11-01)

Origin: Customer feedback on the revision 4 build (screenshots `target/0066-rev5/customer-glitch.png`, `customer-symmetry.png`). AC49 and AC52 are defects against AC45 and AC37; AC50 and AC51 contain Proposals, which stay out of Ready until the customer accepts them. Field reference: FreeCAD picks points before edges and uses the last picked point as the Symmetric centre for three points; SolveSpace picks points before edges; Inkscape and LightBurn have no constraints.

49. (R5-GLITCH) Given a horizontal or vertical distance annotation (AC45), then it draws, per UX notes Revision 2 section 7, exactly: two extension lines that start at the measured points (with the gap defined there) and end at the dimension line, one dimension line with arrowheads between the extension lines, and the value text; no other segment. This holds in every case: text inside the dimension line, text outside because the span is too short, the dimension line placed on either side, the span crossing the origin, the sketch X or Y axis or another point, the measured point on an axis, a zero value, and zoom from 10 % to 1000 %. In the customer's screenshot the horizontal text sits outside the extension line with a stray line segment, and the vertical line breaks near another point and the origin; both must be gone. Tests: a geometry oracle per case lists the drawn segments (count, endpoints within 0.5 screen px, no segment outside the hull of the two extension lines plus text leader) and a pixel oracle renders each case and asserts that no coloured pixel lies outside the expected segments' 1 px neighbourhood, with the text box masked out.
50. (R5-PICK, Proposal) Given Sketch Select, a constraint tool or the Dimension tools, when the pointer is within 10 screen px of a point and also within reach of an edge, then the point is picked, even when the edge is nearer; an edge is picked only when no point is within 10 screen px. The point radius is in screen px, independent of zoom. Tests (real event path): a click 6 px from a point and 1 px from an edge selects the point; a click 14 px from the point and 1 px from the edge selects the edge; with two points inside 10 px the nearer wins; this holds at 25 % and 400 % zoom. Alt cycling (AC34) still reaches the edge underneath.
51. (R5-SYMCENTRE, Proposal) Given three points and the Symmetric tool, then the middle point is the centre and the other two are mirrored about it. Rule: with selection first (AC40) the centre is the point nearest to the midpoint of the other two, independent of selection order, and a tie within 1e-6 mm refuses with the hint of AC40 naming the ambiguity; with the rail pick flow the last picked point is the centre (as in FreeCAD) and the tool hint says so. The resulting constraint is the same in both flows. Tests: points A(0,0), B(10,0), C(4,0) selected in all six orders create a constraint with C as the centre; the same three picked in the rail flow in order A, B, C and in order C, A, B give centres C and B respectively; each application is one history step and the tool returns to Select (AC43).
52. (R5-SYMAXIS) Given two points and a sketch axis (X or Y) or a line, then Symmetric about an axis or a line works in the real UI in both flows (AC37, AC41): by selection first (two points plus the line or axis, then the tool) and by rail picks (tool, first point, second point, then the line or axis, and the line or axis first in any order). The result is one constraint, one history step, the tool returns to Select, the DOF drops as for the same constraint made through the model, and undo, save and reopen keep it. The customer's current build refuses or ignores this; the cause is found and fixed, not worked around. Tests drive the real event path (no direct model calls): (a) two points and the Y axis, (b) two points and the X axis, (c) two points and a construction line, (d) two points and a drawn line, each in both flows, asserting the constraint kind, the mirrored position within 1e-6 mm after dragging one point, DOF, and a refused selection (two points and a circle) showing the hint of AC40 with nothing applied.

### Superseded or extended in revision 5

- AC45: AC49 makes its annotation drawing testable per case.
- AC22, AC40: AC50 sets the point pick radius; AC51 and AC52 fix the Symmetric inputs for both flows.
- AC37: not replaced; AC52 adds the end-to-end tests it lacked.

### Open questions for the customer (revision 5)

- **R5-PICK:** point pick radius. A: 10 screen px (recommended). B: 6 px. C: 14 px. Default: A.
- **R5-SYMCENTRE:** A: geometric centre for selection first, last pick for rail picks (recommended). B: last pick only. C: geometric rule only. Default: A.

## Customer revision 6 (2026-11-19)

Origin: Customer ideas of 2026-11-19 (translated): (5) count parameters, e.g. a Christmas tree with a parameterised number of tiers; (6) axis symmetry, so only one half is drawn. Decision of the product owner: both **extend this spec** (the sketch grows two features) and are not new entries; the tilings of `0069` and the pattern fill of `0071` are the nearest relatives and stay unchanged (they work on finished objects, these work inside the sketch under the solver). Status of this revision: Draft, not built. Everything marked **(Proposal)** is the product owner's and vetoable at the demo. The parameter handles on a placed instance are in `0099` (revision 2026-11-19, criteria 23 ff.).

Words: **Repeat:** a sketch feature that repeats a chosen group of sketch entities (the **seed**) a number of times, each repeat shifted, turned and scaled by a fixed **step** from the previous one. **Count parameter:** a whole-number parameter (kind "count") that may drive a Repeat's count. **Mirror axis:** a sketch line or the X or Y axis that mirrors everything drawn on one side.

53. (R6-COUNT) Given a named parameter, then its kind may be **Count** (whole number, 0 to 200, default 1; typed values are rounded to a whole number, above 200 clamped with a notice, below 0 become 0; permit over refuse). A count may be used in formulas like any parameter (`n - 1`, `n * 2`); a formula that gives a fraction for a count use is rounded to the nearest whole number.
54. (R6-REPEAT) Given a selection of sketch entities (the seed) and the Repeat tool in the sketch rail (second constraint-card group or the geometry card **(Proposal)**), then the maker sets Count (a number or a count parameter or a formula), Offset X and Offset Y (mm), Rotation (degrees) and Scale per step (percent, default 100; 85 % gives a tree whose tiers shrink), applied step by step to the previous repeat; the repeats appear as generated geometry drawn like the seed, labelled with a small "x5" chip; one undo step "Add repeat". (Frage 275 A: offset, rotation and scale per step.)
55. (R6-SEED) Given a Repeat, then only the **seed** is solved; each repeat is the solved seed transformed by the accumulated step, so the number of unknowns never grows with the count (the solver does not run per repeat). The seed's constraints and dimensions are the only ones the maker edits; constraints from outside to a repeat are refused with the named reason "Repeated geometry cannot be constrained" **(Proposal; no silent no-op)**.
56. (R6-OUTLINE) Given a Repeat, then the repeats and the seed form the sketch's outline: an entity of one step that touches the next step within 0.01 mm joins into one closed or open chain with it (a Christmas tree of triangles that touch becomes one outline); entities that only overlap stay separate loops. A count of 0 shows no seed either, count 1 only the seed.
57. (R6-DRIVE) Given a count parameter and the Repeat's Count field linked to it, then changing the parameter (typing, a clone's own value from `0099` criterion 24, a formula change) rebuilds the repeats within 16 ms of thread CPU time for 200 repeats of a seed of 20 entities (tested in `curvyo-editor-wasm/tests/cpu_time/`).
58. (R6-SYMAXIS) Given a **Mirror axis** (a sketch line chosen with the Mirror tool, or the X or Y axis), then entities drawn on one side are mirrored to the other **live**: the mirrored side is generated geometry, drawn lighter, not editable, with a small mirror symbol on the axis; the maker draws and constrains only the **source side** (anything drawn on the far side of the axis is moved to the source side by reflection with a notice **(Proposal)**, so the maker never loses what he drew).
59. (R6-SYMJOIN) Given a Mirror axis, then source entities whose end lies on the axis (within 0.01 mm) join their mirror image at that end into one chain, so a half outline closes into the whole outline; an open end that does not lie on the axis stays open on both sides. The mirror image is part of the sketch's outline for output, clones and Convert to paths.
60. (R6-SYMFIX) Given a Mirror axis, then a point of the source side may be constrained to lie **on** the axis (Coincident point to line, `AC37`) and its mirror twin is then the same point; that is how the join of AC59 is kept exact when the maker drags it.
61. (R6-SYMLIMIT) Given one sketch, then it has at most one Mirror axis and, per sketch, Repeat and Mirror combine in the order Repeat then Mirror **(Proposal)**; a second Mirror axis is not offered (hidden, not disabled).
62. (R6-REALISE; **revisitable**, Frage 276 A built, customer unsure: C, the generated half without Make editable, is the cheaper fallback if this criterion proves costly) Given Mirror or Repeat, then a command **Make editable** turns the generated geometry into real sketch entities (with Symmetric constraints about the axis for a mirror) in one undo step; after it the feature is gone. **(Proposal)**
63. (R6-SAVE) Given save and reopen, then count parameters, Repeats and the Mirror axis and their values survive; a file without them opens unchanged; `format_version` change by the architect.

### Decisions (revision 6)

Customer, 2026-11-19:

- **Frage 275 (COUNT-STEP): A.** A Repeat's step carries offset, rotation and scale (AC54).
- **Frage 276 (SYM-OUTPUT): A.** The mirrored half is generated and live, joined at the axis (AC58, AC59), with Make editable (AC62). Customer unsure ("maybe C is enough"): **revisitable**; build A, and if Make editable proves costly, C (A without Make editable) is the cheaper fallback.

## Model and solver readiness

A sketch is an editable document object with stable references between entities,
constraints, dimensions and parameters; its solved outline feeds ordinary vector
selection, styling, transforms and output. The exact authoritative representation,
placement rules, derived geometry and reference repair belong to the model ADR;
this accepted product contract does not substitute for that architectural decision.

The solver/evaluator must run without UI, filesystem, network or clock access in
core and build for native and `wasm32-unknown-unknown`. Parameter evaluation and
geometric solving are distinct responsibilities; a converged numerical result
still requires validation before committing document geometry.

**Evaluation history:** the reproducible ACS0.1.19 spike established a viable
adapter, including auxiliary-contact ellipse tangency, native/WASM agreement and
the measured 100-entity workloads. ADR0025 records its provisional selection;
`solver-spike.md` includes difficult-case latency rather than claiming universal
16 ms performance. Original implementation evidence remains in
`acceptance-core-report.md`, `acceptance-session-report.md` and the architecture
reviews. The customer-authorized interaction revision has separate independent
native and actual-host evidence in `acceptance-revision-report.md`; fresh runtime
parity, performance and the final gate must be completed for that revision.
ADR0026 governs document integration; the source-scaling decision remains pending.
These milestones do not reduce the accepted scope.

## Out of scope

- 3D sketches, assemblies, parametric 3D parts and a general CAD kernel.
- General object/grid/angle snapping in Sketch and unrestricted automatic
  constraint inference. Only the axis inference and explicit construction
  relationships specified in AC13/21 are included.
- Curved slots, patterns, ordinary Star/Polygon tools and imported DXF/SVG
  constraint recovery.
- Spline constraints beyond coincident/fixed control-point relationships.
- The general Measure tool and every guide workflow of `0070`; 0066 includes
  the driving/reference dimension foundation required by the sketch.
- Manufacturing, simulation and extension-workbench implementations.
- Migration of previously saved unreleased files or retrofitting old readers.

## Customer decisions

- **SKETCH-HOME:** built into core, not an extension (2026-10-17).
- **SKETCH-SCOPE:** the complete revised criteria 1–18, including Polyline,
  circles/ellipses, straight slots, constraint-preserving fillets and inspectable
  states; the original reduced first slice is superseded (2026-10-30).
- **SKETCH-PARAMETERS:** named parameters and formulas are included, following
  clarification of “parametric” and the customer's agreement (2026-10-30).
- **SKETCH-UI:** existing shell, Vector/Sketch selector above Properties,
  workbench-specific left tools, one active-tool options bar and Sketches tab;
  all state/diagnosis stays in that tab, with the demo bottom bar removed.
- **SKETCH-START:** implementation is authorized; the pending ACS evidence and
  architect-owned ADRs are prerequisites for committing the production model,
  not a request to reconfirm the accepted feature.

- **SKETCH-SOURCE-PAGE:** a sketch requires its own page; composition on another
  page uses Linked clones (customer, 2026-10-30). The entry action on an already
  populated Vector page is being clarified separately; existing content is preserved.
- **SKETCH-REVISION:** implement the interaction revision after the rejected UI;
  one owning Sketch object per page, origin initially at page centre, no Sketch
  snapping, axis-only automatic inference, Alt mode switching, Tab numeric entry,
  continuous mixed polylines/endpoint continuation, left-rail constraint tools,
  lean inspector and a dedicated fx Parameters tab (customer, 2026-10-30).

- **SKETCH-REVISION-2:** customer feedback of 2026-10-31 (F1-F11) is recorded as
  AC24-AC35; Q1-Q3 are decided (see "Customer decisions (2026-10-31)").

The entry flow on a populated Vector page has an explicit safe proposal in the
revision plan; it does not block independent work. Solver selection and model decisions
remain with their documented evaluation/ADR process; there is no default
presumption in favour of an own Newton/LM solver.

## Links

Requirements: R-EDIT-042
Depends on: `0049-linked-clone`, `0016-boolean-operations` (kernel tolerance)
Related: `0070-measure-and-dimension` (shared dimension foundation), `0057-clone-overrides`, `0060-snapping` (Vector only; Sketch uses AC21 axis constraints), `0063-manufacturing-workbenches`
ADRs: `docs/adr/0025-sketch-core-and-solver.md`, `docs/adr/0026-parametric-sketch-nodes-and-workbench.md`; source scaling uses the `needs-customer` process
PR: #228 (revision in progress; not customer-accepted)
