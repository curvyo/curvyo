# Node edit overhaul: move with axis lock, nudge, path direction, simplify, remove small paths, and the gaps to the best node tool

Status: Slices 1 to 4 Done (PR #588; built on `story/node-move-lock-nudge`); slice 4 was Ready on 2026-12-05 (`adrs.md`, ADR 0110 and `ux-notes.md` exist and agree with the criteria as amended; Fragen 528 to 533 have recorded defaults and none blocks). Slices 5a (criteria 81 to 84, 95, 96, 98, 99) and 5b (criteria 85 to 89, 96, 98; the DXF half of criterion 89 has no importer to test, the golden uses an SVG laid out as a converter leaves paths) are built on `story/node-position-divide-round` (one PR with 5c, not yet opened). Slice 5 is Specified (2026-12-06: customer answered Frage 531 A, sub-slices 5a, 5b, 5c in this order; criteria 81 to 94 tightened; not yet through architect and UX notes, which the first sub-slice needs). Interplay with `0175` and `0176` and the findings from the PR #588 UX review are at the end of the criteria (Frage 550). Amended criteria are marked **(Amended)**; numbering is unchanged.
Priority: Should
Origin: Customer request 2026-12-05 (translated): "The Node tool is neglected and rough." Six asks: (1) move nodes with an axis lock like the Select tool; (2) automatic node reduction, a simple one and a smart one with an amount; (3) remove paths smaller than a size; (4) show Close path only when the path is open; (5) a switchable direction view and a reverse button; (6) "what else do we need to build the best node tool that exists?". The comparison table, the gap list and every number below are my proposals (Proposal) unless a criterion says "customer".
Depends on: `0002-path-node-editing`, `0006-path-merge-split-and-node-types`, `0031-segment-drag-bending`, `0034-pen-path-extension` (Close path group), `0044-editing-quick-wins` (Select nudge), `0053-node-marquee-selection`, `0055-compound-path-node-editing`, `0010-edit-interaction-polish` (Shift lock), `0110-pen-modes-variable-stroke` (width profile), `0020-undo-redo`.
Related: `0018-stroke-markers` (a style property, not the direction view), `0085-stroke-to-path`, `0036` (cut points), `0057`/`0145` (corner rounding of primitives, R-EDIT-057), `0158` slice 3b (live fit of a pen stroke: its fitter is the one this epic reuses).

## User value

As a maker who traces, imports and draws outlines for a laser, plotter, embroidery machine or mill, I want a Node tool that moves exactly, tells me which way a path runs, and gets rid of surplus nodes and specks without ruining the shape, so that a path is smooth for the machine (fewer nodes means fewer stutters and smaller files) and I do not clean it node by node.

## Field reference (researched 2026-12-05)

"Verified" means read on the vendor's page today. "Unverified" means from memory or not found: do not build against it without checking. The customer wrote "VectorCraft"; I found no product of that name, so the fourth column is **VectorStyler** (vectorstyler.com), the closest node-editing vector app, and Frage 533 asks. Inkscape's and Illustrator's own pages answered 403 or 404 for the fetcher; their column is from search snippets and memory, so rows without a link say "unverified" in their cells.

Sources: [Affinity Node tool](https://affinity.help/designer/en-US.lproj/pages/Tools/tools_node.html), [VectorStyler: editing paths](https://vectorstyler.com/documentation/shapes/editpath), [Adobe: simplify paths](https://helpx.adobe.com/illustrator/using/simplify_paths.html) (search result only), [Affinity: edit curves](https://affinity.help/designer2ipad/en-US.lproj/pages/CurvesShapes/edit_linesAndShapes.html).

| Feature | Inkscape | Illustrator | Affinity Designer | VectorStyler (for "VectorCraft") | Curvyo today |
|---|---|---|---|---|---|
| Move nodes, Shift locks the axis | yes (Ctrl locks, unverified) | yes, Shift (unverified) | yes (unverified) | verified: Shift constrains horizontally or vertically | **no**: Shift is ignored in the drag (`node_tool.rs` `live_drag`) |
| Lock badge and origin axes while moving | partly (unverified) | no (unverified) | no (unverified) | unverified | no (the Select tool has them) |
| Arrow-key nudge of selected nodes, Shift larger, Alt one pixel | yes (unverified) | yes (unverified) | unverified (page defers to a shortcut list) | unverified | **no** (`key_table.rs`: the arrow nudge acts in Select and Offset only) |
| Numeric X/Y of the selected node | yes, in the node bar (unverified) | yes, in the Control panel (unverified) | unverified | unverified | no |
| Simple simplify with a tolerance (Ctrl+L) | yes, threshold in preferences (unverified) | yes, Object > Path > Simplify (verified as a command, slider and options partly) | "Smooth Curve" adds and removes nodes (verified) | verified: Simplify Path dialog, smoothness slider, "higher removes more nodes"; also a Simplify brush over a section | **no** |
| Smart reduction with an amount and live preview | no (unverified) | yes: slider, node count shown, corner-point angle option (partly verified: the 2019 rework is a slider; details unverified) | no (unverified) | smoothness slider (verified) | **no** |
| Simplify only the selected nodes | requested for years, bug (verified via the Inkscape bug list) | yes, a selected segment (verified) | unverified | yes, the brush (verified) | no |
| Remove small paths | no (unverified) | no (unverified) | no (unverified) | unverified | **no** |
| Show path direction | no overlay; the Path direction can be shown with markers (unverified) | unverified | "Show Orientation" shows the end segment in red, winding mode only (verified) | **verified**: start and end nodes get triangles, hover shows a direction triangle | **no** |
| Reverse path direction | yes, Path > Reverse (verified in VectorStyler's docs by name; Inkscape unverified) | yes (unverified) | yes, Reverse Curve (verified) | **verified**, with the Node tool only the selected subpath | helper only (`path_reverse.rs`), no command |
| Insert node (single) | yes, double-click and Insert key | yes | yes | yes (unverified) | yes |
| Insert n nodes into a segment ("divide") | yes, Insert key repeated, a segment split into n is unverified | no (unverified) | no (unverified) | unverified | no |
| Delete node, shape kept | yes, Delete refits and Ctrl+Delete does not (unverified) | yes (unverified) | yes (unverified) | unverified | **no**: `0002` criterion 13 reconnects with the old handles; the shape may change |
| Break at node, cut a segment | yes | yes (scissors) | yes, Break Curve (verified) | yes (unverified) | break at node yes (Split); cut a segment: `0036` cut points |
| Join, close | yes, Join with auto-merge of close ends (unverified) | yes, Join (verified: Average then Join) | yes, Join Curves and Close Curve (verified) | yes (unverified) | yes (Join, Close path); no auto-merge of close ends |
| Merge nodes into one (average) | yes (unverified) | yes, Average (verified) | no (unverified) | unverified | no |
| Node types (corner, smooth, symmetric) | yes, plus auto-smooth | yes, corner and smooth | yes, Sharp, Smooth, Smart (verified) | yes, cusp, smooth, symmetric (verified) | Corner, Symmetric, Asymmetric; no auto-smooth |
| Handle: Shift or Ctrl constrains the angle, Alt breaks symmetry | yes (unverified) | yes (unverified) | unverified | verified: Shift constrains the angle; Ctrl keeps the distance | **no** |
| Retract a handle, handles on or off | yes (unverified) | yes (unverified) | partly (unverified) | unverified | handles of every node: yes (R-EDIT-013); retract: no |
| Convert segment line or curve | yes | yes | partly (unverified) | unverified | yes (Make line, Make curve) |
| Select next or previous node (Tab) | yes, Tab (unverified) | no (unverified) | no (unverified) | unverified | no; Ctrl+A selects all nodes of the editing set (`0053`) |
| Select all, invert, similar | yes (`!` invert, unverified) | Select Same (unverified) | unverified | unverified | all only |
| Align and distribute selected nodes | yes (unverified) | yes, Align panel on anchors (unverified) | yes, alignment handles in Transform mode (verified) | unverified | no |
| Scale, rotate, flip a node selection | yes, Node tool transform handles (unverified) | no (Free Transform on the selection, unverified) | yes, Transform Mode with origin (verified) | unverified | no |
| Round or chamfer a corner node | Live Path Effect Fillet (unverified) | yes, Live Corners widget (unverified) | yes, Corner tool (unverified) | partly: cusp nodes take corner shapes (verified) | no for paths; yes for primitives (`0057`) |
| Snap nodes and handles, own switches | yes | yes | verified: its own node snapping switches (align to nodes, snap to geometry, construction snapping for handles) | unverified | nodes yes (R-EDIT-039, `snapping_points`); handles only by the snapping rule |
| Curvature comb | no (unverified) | no | no (unverified) | unverified | no |
| Path outline preview | yes, Show path outline (unverified) | yes, Outline view | yes, Wireframe view | unverified | no |
| Node count display | yes | yes (unverified) | no (unverified) | unverified | yes, status bar "5 of 120 nodes" |
| Cleanup duplicate nodes, zero-length segments, stray points | partly (unverified) | yes, Clean Up (unverified) | no (unverified) | unverified | no |
| Touch and pen | partly | yes (iPad) | yes (iPad, verified: iPad pages exist) | unverified | pointer events, 3 px dead zone (`0031`); not tuned |

**Reading it.** Everyone offers moving with a lock, simplify with a slider, reverse and a direction cue. Curvyo has none of the five things the customer asked for. Beyond them, the tools with the best node editing (Illustrator for simplify and live corners, Affinity for transform mode and node snapping, Inkscape for keyboard and Tab) share five habits we lack: **a shape-keeping delete, typed node coordinates, Tab to walk the nodes, corner rounding on a path and a one-click cleanup of duplicate nodes.** Those make slice 5.

**What we do better (Proposal).** Every operation here has a written tolerance and a number the maker can read (max deviation in the unit of the document, node counts before and after), and the smart simplify protects corners by angle and tells the maker when it had to remove one. No tool in the table shows both the node count and the deviation while the slider moves. The "remove small paths" operation has no counterpart in the table at all, and it is exactly what a trace or an imported DXF needs before a machine sees it.

## Scope and slices (each ends in something the customer can try in the demo)

| Slice | Delivers | Criteria | Customer ask |
|---|---|---|---|
| 1 | Move nodes and handles with Shift axis lock and the Select tool's badge and axes; arrow-key nudge of selected nodes; Close path shown only for open paths | 1 to 19 | 1, 4 |
| 2 | A switchable direction view (arrows, start marker) and a Reverse direction button | 20 to 33 | 5 |
| 3 | Simplify (tolerance, live preview), Remove small paths (threshold, live preview) | 34 to 60 | 2a, 3 |
| 4 | Smart simplify: amount as percent or node count, live preview, corners protected, deviation readout | 61 to 80 | 2b |
| 5 | The gaps (customer 2026-12-06, Frage 531 A): 5a typed X/Y and Tab; 5b divide a segment, shape-keeping delete, clean up; 5c round a corner node, chamfer | 81 to 94 | 6 |
| findings | After the demo of PR #588: readout of the area guard, remembered bar values, optional deviation stop, controls absent under a bar; 99 display unit in the three older fields (first task of 5a) | 95 to 99 | - |

Order is the customer's. Slices 1 to 4 are one PR each (or two when slice 3 grows); slice 5 sub-slices are one PR each. The customer can stop after any slice. Slice 5 order is the customer's (Frage 531 A, 2026-12-06): 5a, 5b, 5c. 5a needs ux-notes for the X/Y fields and the Tab focus decision (`ux-notes.md` row "Tab") before it is Ready.

**Where it lives.** Node tool bar and the Select bar; the operations also appear in the Path menu where one exists (UX notes decide). No new tool, no new crate expected (the architect confirms: geometry in `curvyo-geometry-core`, the simplify command and the reverse command in `curvyo-document-core`, the drag in `curvyo-ui-core`).

## Acceptance criteria

Distances are in document millimetres unless a criterion says "px" (screen pixels). The Y axis points down. "The editing set" is the set of paths that show nodes in the Node tool today (`0053`, `0055`: selected plain paths and the outlines of selected compound paths; locked and hidden objects are not in it). A "step" is one undo entry (`0020`).

### Slice 1: Move with axis lock, nudge, Close path only when open

**Axis lock (customer ask 1).** The one rule is the Select tool's: `lock_axis` of `select_tool/move_drag.rs`, the same function, not a copy.

1. **(Amended, architect N1.)** Given the Node tool and a node press (one or more nodes selected, the dragged one among them), when the pointer has moved past the drag threshold and Shift is held on a pointer move, then the displacement d from the press point is limited to the axis on which the pointer is farther from the press point (horizontal if |dx| > |dy|, vertical if |dy| > |dx|, on an exact tie, by the `lock_axis` tie rule (1e-12 mm today; one function for every drag, the criterion cites the function, not a number), the previous axis is kept, horizontal when there is none), and every selected node moves by that limited d. Test: press on a node at (50, 50), move to (80, 53) with Shift: the node ends at (80, 50); move on to (82, 90): it ends at (50, 90) (the axis is chosen again on every move, no latch).
2. Given criterion 1, then the handles of the moved nodes keep their offsets (as an unlocked move does today, `0002` criterion 8), and nodes that are not selected do not move.
3. Given Shift pressed at the press itself (the existing "add to selection", `0002` criterion 10), then that meaning is unchanged and the lock starts only when Shift is held on a move after the drag threshold; Shift released mid-drag unlocks on the next move. Where the platform delivers no key-up (WebKitGTK, `0014` plan), the state is corrected at the next pointer move, as `0031` criterion 13 says.
4. Given a handle press (any slot) and Shift held on a move, then the displacement of the handle end from its press position is limited to one axis by the same rule, and the node's other handle follows by the node kind exactly as for an unlocked handle drag (`resolve_handle_pair`, `0002` criterion 9, `0006`). **(Frage 528: the alternative is an angle step.)** Test: a Symmetric node whose outgoing handle is at (+10, +10), handle dragged with Shift to (+25, +12): the handle becomes (+25, +10) and the incoming handle becomes (-25, -10).
5. Given a lock in force, then snapping (R-EDIT-039) acts only on the free axis: a target that would pull the locked coordinate is ignored. Test: lock horizontal, a grid target 0.3 mm above the node's row: the node stays on its row.
6. Given a lock in force (node or handle drag), then the same two indicators as a locked move show: the origin axes through the press point (`render-core/src/move_axes.rs`, drawn as in `session/move_indicators.rs`) and the Lock badge (16 px, 16 px left of and below the pointer, horizontal or vertical double arrow, switching in the frame the axis changes). The live readout "Δ x, y mm" shows the locked axis as "0.0". All of them disappear at release, on Escape, and when Shift is released.
7. Given a lock in force and the release, then one commit is made (`move_anchors` or `set_handle`), with the locked displacement; no other coordinate changes; a net displacement below 1e-9 mm writes nothing. Escape cancels with no write.
8. Given a drag of the marquee (`0053`) or of a segment bend (`0031`), then nothing changes: the bend keeps its own Shift rule (its criterion 13), the marquee has no lock.
9. Given a path of 5000 nodes with 1 node selected, then the locked drag keeps 50 frames per second or better in the desktop build (scripted pointer moves, measured as thread CPU time per frame, never wall time).

**Nudge (customer ask 1, "does not seem to exist": confirmed missing).**

10. Given the Node tool, at least one node selected, the canvas focused, no drag in flight, no entry chip or text field open, the Pen idle, when the maker presses an arrow key, then every selected node moves **1 mm** in that direction (Right +x, Down +y), **10 mm** with Shift, the same numbers and gate as the Select tool's nudge (`0044` criterion 7). Ctrl, Alt or Cmd with an arrow does nothing and the key is not consumed. The distance does not depend on zoom or on the display unit.
11. Given criterion 10, then the handles move with their nodes (as a drag does), the move is one `move_anchors` commit, and a held key forms one step from the first key-down to the key-up with each auto-repeat moving once more (as `0044` criterion 9).
12. Given nodes of a compound path's outlines selected (`0055`), then they nudge like those of a plain path. Given a selected segment or a selected handle and no node, then the arrow does nothing and is not consumed (keyboard bending is not built, see Out of scope).
13. Given a nudge that would put a coordinate beyond ±1e7 mm, then nothing moves, nothing is written and the canvas notice "Too far from the document. Nothing was changed." shows for 2 seconds (`0044` criterion 10).
14. Given the Select tool, then its arrow nudge behaves as before (moves objects). Given the Node tool and **no** node selected but objects selected, then the arrow does nothing (it does not move the objects: in the Node tool the maker edits nodes).
15. **(Amended, UX D4.)** Given a nudge, then the live readout of the Select tool's nudge ("Δ 3.0, 0.0 mm", the same chip and format) shows for the nodes too, as it does after a Select nudge; the node count in the status bar is unchanged.

**Close path only when open (customer ask 4).**

16. **(Amended, UX D8.)** Given the Node bar (the Pen has no Close path group, it closes by a press on its first node, `0034`, and stays unchanged), when the selection (or the Pen's unfinished path) contains no open path and no open outline of a compound path (every selected path is closed, or is a primitive or a clone), then the whole Close path group (its label, its two buttons and the divider before it) is **not in the tree**: not dimmed, not focusable, not announced; the bar's other groups close the gap. Test on a selected rectangle path (closed), an ellipse primitive, a closed compound path: the group is absent.
17. Given a selection that contains at least one open path or open outline, then the group is shown; it is dimmed exactly as today (`closeDimmed`, `0055` criterion 7) when none of the open ones has 3 or more nodes, with its existing tooltip line. Test: an open path of 2 nodes: shown, dimmed; of 3 nodes: shown, enabled; a mixed selection of one closed and one open path of 5 nodes: shown, enabled, and it closes only the open one (unchanged).
18. **(Amended, UX D5.)** Given Close path, then it is the **last group** of the Node bar, so showing or hiding it moves no other control. Given the selection changes from open to closed (the maker clicks Close path), then the group disappears in the same frame the path closes. After a keyboard press, focus goes to the last focusable control left in the bar (UX notes section 3); after a mouse press, to the canvas as today. Never to the document.
19. Given the rail tooltip of the Node tool, then its second line reads "Drag a node to move it. Shift: one axis. Arrows: nudge" (the 0031 second line "Drag a segment to bend it. Shift: one axis" stays as the line for segments; the tooltip may carry both lines, UX notes decide the wording).

### Slice 2: Direction view and Reverse

**The view (customer ask 5).** A view setting, not a document property: nothing is written to the file, undo does not see it.

20. **(Amended, UX D7; architect N4.)** Given the Node tool or the Select tool, then the bar has a toggle "Show direction" next to Reverse (Node bar group Direction; Select bar when the selection holds a path), with a tooltip "Show path direction". It is **session-only view state**: off at start, on until switched off, never written to the document, the file, the settings or the sync, no undo step, and **off again after a restart**. Its pressed state is exposed (`aria-pressed`). In the Select tool the view draws the marks of the selected paths.
21. **(Amended, UX D6.)** Given the toggle on and paths in the editing set (or selected, in the Select tool), then: (a) every segment whose on-screen length is at least 24 px gets one arrowhead at its midpoint by arc length, pointing along the path's direction there (tangent), a 10 px chevron in `--accent`, constant screen size at every zoom, under the nodes and handles and over the stroke; (b) a run of consecutive segments each shorter than 24 px gets an arrow every 96 screen px of the run's arc length, the first 48 px after the run's start, and a run under 48 px gets none (a traced outline zoomed out still shows its direction); (c) a segment whose midpoint is outside the viewport but which crosses it gets its arrow at the middle of its visible part. Test: an open path of three 100 mm segments at zoom 100 %: three arrows, all pointing from the first to the last node; the same path zoomed so its midpoints are off screen: each visible part carries one arrow; a 300-node trace of 0.5 mm segments at zoom 100 %: an arrow about every 96 px.
22. **(Amended, UX D3.)** Given the toggle on, then the **start** of every path in the editing set is marked by a **26 px** ring in `--accent` around its first node (2 px line); the start node keeps its **normal** glyph fill (a filled glyph means "selected" and must not mean anything else); an open path's last node gets a 26 px long, 3 px thick bar across the path (the end). For a closed path there is a start ring and no end bar. The marks do not hide the node glyph, the handles or the selection look.
23. Given the toggle on and the pointer resting on a path of the editing set for 600 ms, then a chip "Starts here" appears at the start ring when the pointer is within 16 px of it (the existing hint chip surface).
24. Given a path of more than 400 visible segments, then the arrows of the 400 segments nearest the viewport centre are drawn and the rest are not (a cap, not a sample), and the start marks are always drawn. The frame rate while panning stays 50 fps or better on a path of 5000 nodes (thread CPU time per frame).
25. Given the toggle on, then the arrows follow live during a node or handle drag, a bend (`0031`) and a nudge (the geometry changes, the arrows are redrawn at the new midpoints in the same frame).
26. Given the toggle on and a compound path (`0055`), then every outline shows its own arrows and its own start ring, in the outline's own direction; an outline that is a hole shows its own direction as stored (no fill-rule reading).
27. Given a stroke marker (`0018`) on the path, then the direction view is drawn independently of it and does not replace it; the two never share state (a marker is a style property; the view is not).

**Reverse (customer ask 5).**

28. Given the Node tool or the Select tool and at least one plain path selected, then the button **Reverse direction** (Node bar, and Select bar once UX notes confirm) is enabled; its tooltip "Reverse direction" with a muted second line "Start and end swap; the shape stays". With only primitives, clones, text, images or nothing selected it is dimmed with the reason in its tooltip ("Select a path.") and stays focusable (as Join does, `0053`). Compound paths are reversible (criterion 31).
29. Given a press, then for each selected plain path the order of its nodes is reversed and each node's incoming and outgoing handle swap (`reversed_anchors`, document-core), so the drawn shape is identical to within 1e-9 mm at every point of the old outline. Exactly one commit for all selected paths (atomic); one step. Test: an open path A(0,0) B(10,0) C(10,10) becomes C B A; the segment A to B is now B to A; a node kind (Corner, Symmetric, Asymmetric) stays attached to the same physical node; selection of nodes stays on the same nodes.
30. Given a **closed** path, then its first node stays the first (Proposal: the start moves only for open paths) and the order of the others reverses, so a closed path's start ring and its dash phase stay at the same place; its shape and fill are unchanged. Test: a closed square A B C D becomes A D C B and A stays at the same position.
31. Given a compound path, then every outline is reversed with the same rule (closed outlines keep their start), so the relation between outer and hole outlines is unchanged and the fill does not change under either fill rule. Given a selection of nodes inside a compound path, then only the outlines that have a selected node are reversed (so a hole can be reversed alone, Proposal).
32. **(Amended, architect N5.)** Given things that follow a path's direction, then they follow the new direction and nothing else is touched: a variable-width profile (`0110`) is mirrored along arc length (a stop at t becomes 1 - t, its width stays); stroke markers swap start and end (`0018`, a style that reads the direction); text on a path keeps its anchor offset measured from the new start, so it flips (as in Inkscape; undo is the way back); a dash pattern starts at the new start; machine output cuts an open path from its new start node. **Things that sit at a physical place stay there:** the laser and mill **tabs** of a path (own tab positions along the outline) and the **start point** of a closed outline's operation entry are mirrored (position x becomes the whole length minus x, 0 stays 0, lists re-sorted) so they stay where they are on the part; the stored direction of an open outline's entry is kept as stored, so "as drawn" now follows the new direction (that is the reason to reverse). Test: a path with an arrow marker at the end gets it at the other end; a path with width stops 0.2 at t = 0.1 and 0.8 at t = 0.9 has them at 0.9 and 0.1; a closed path with a tab at 12 mm of 100 mm has it at 88 mm of the reversed outline, the same point in the plane (within 1e-6 mm).
33. **(Amended, UX D2.)** Given Ctrl+Z, then one step restores the order, handles and the node kinds exactly (golden round trip), and the Reverse command twice gives the identical anchors to the original within 1e-12 mm. There is **no notice after a clean Reverse**; a notice only when something was skipped: a locked or hidden path inside a selected group is skipped and the notice says so ("1 locked path skipped").

### Slice 3: Simplify and Remove small paths

**Simplify (customer ask 2a, "Inkscape's Ctrl+L").** The simple operation: fit fewer segments to the existing outline within a distance; nothing is learned or ranked.

34. **(Amended, UX D1.)** Given a selection with at least one plain path or compound path (Select tool or Node tool), then the **Simplify** button is enabled and opens the **Simplify bar**, an in-place bar that replaces the tool's bar while open (no popover, the app has none; UX notes section 6); with primitives only it is dimmed with the reason "Select a path." Keyboard: Ctrl+L, once per press, in the Node and the Select tool. **Ctrl+L needs a check in a browser build (Chrome, Firefox, Safari): the address bar may take it**; where a browser keeps it, the button and the context menu remain. Ctrl+L in the open bar applies.
35. **(Amended, UX D1.)** Given the Simplify bar, then it has one field "Tolerance" in the document's display unit (stored in mm), default 0.1 mm (Proposal), range 0.001 to 10 mm, typed or by wheel (`0168`), a live preview, **Apply** and **Cancel**; Escape cancels; the preview and the numbers update while the field changes (50 ms after the last key, or per wheel notch). The readout shows "Nodes 240 to 38" (all selected paths together) and "Max deviation 0.070 mm" (as defined in criterion 68, not the tolerance).
36. Given a result, then every point of the new outline lies within the tolerance of the old outline, and every point of the old one within the tolerance of the new one (Hausdorff distance at most tolerance + 1e-6 mm, measured on both outlines flattened to 0.001 mm). Test: a circle of radius 50 mm made of 200 straight segments at tolerance 0.05 gives 8 nodes or fewer; a rectangle with 10 extra collinear nodes per side gives exactly 4; a straight line of 1000 collinear nodes gives 2.
37. Given a result, then the node count never rises (it is never larger than the original; a path that cannot be simplified is left byte-identical and counted as "unchanged").
38. Given corners, then a node whose turning angle (between the incoming and the outgoing tangent, or the chord direction for a straight neighbour) is 35 degrees or more is a corner and is kept exactly in place (within 1e-9 mm) and stays kind Corner; the angle 35 is fixed in this slice (Proposal; slice 4 offers the slider). Test: a star with 5 sharp corners and 20 mid-edge nodes gives its 5 corners at the same positions and no more than 10 nodes at 0.05 mm.
39. Given an open path, then its end nodes never move. Given a closed path, then its first node stays the first node at the same position (so dashes and the cut start stay put), and the path stays closed. An open path stays open.
40. Given the new smooth nodes, then they have the kind Asymmetric (tangent-continuous, independent handle lengths, `0006`), and corners keep Corner.
41. Given a compound path, then each outline is refitted by itself (`refit_outlines` rules, `curvyo-geometry-core`): outlines never merge, never swap, and the result crosses nowhere the old outlines did not cross. An outline that would cross, turn over or change its area by more than the tolerance times its length keeps its nodes ("unchanged").
42. Given a group, then the members that are plain paths are simplified, others untouched; locked and hidden members are skipped. Given primitives, clones, text, images and code objects, then they are skipped and counted, never converted by this command (Object to path first, `0004`).
43. **(Amended, UX D2.)** Given Apply, then exactly one commit (`simplify_paths`, operation name "Simplify") rewrites the anchors of all affected paths atomically; style, transform, name, order in the stack, selection and the Node tool's mode do not change; node selection in the editing set is cleared (the nodes are new). There is **no notice after a clean Apply** (the counts were in the bar before); a notice only for skipped items or side effects: "2 unchanged, 1 locked skipped".
44. **(Amended, UX D1.)** Given Cancel, Escape or closing the bar, then the preview disappears and nothing is written.
45. **(Amended, architect ADR 0110 decision 9.)** Given a path of 5000 nodes, then Apply (and every preview refresh) takes 200 ms or less CPU time on the desktop build and the wasm build; a path of 100000 nodes shows "Working..." and stays cancellable, and the UI thread is never blocked longer than one frame: the work runs **frame by frame in the Rust session** (a resumable job stepped once per animation frame with a budget of about 8 ms thread CPU time), not on a worker.
46. Given the preview, then the old outline stays drawn in black, exactly as committed, and the new outline is drawn over it as the Live preview outline (1.5 px hollow `--preview-new`, white casing over filled artwork), as `0031` criterion 16; the new nodes are drawn as small squares of the same colour (4 px), so the maker sees which nodes remain.

**Remove small paths (customer ask 3).**

47. Given a selection of one or more objects, then the button **Remove small paths** (Select bar, Path menu) is enabled; with nothing selected it is dimmed with the reason "Select objects, or Select all (Ctrl+A) first." This operation never acts on an empty selection (Proposal: removing across a whole page by accident is the risk; Select all is one key).
48. **(Amended, UX D1.)** Given the Remove small paths bar (in place, like the Simplify bar), then it has one field "Smaller than" in the display unit (stored in mm), default 0.5 mm, range 0.001 to 1000 mm, typed or by wheel, a live preview, Apply, Cancel, and a readout "Removes 14 of 212 paths" with "3 locked or hidden skipped" as a second item when above 0.
49. Given a path or outline, then **"smaller" means the diagonal of its bounding box in document millimetres is less than the field** (Proposal, Frage 529): sqrt(w² + h²) of the axis-aligned box of the geometry (curves by their true extent, not their control points) after every transform of the object and its groups. Strictly less removes; equal stays. A single-node path has diagonal 0 and goes at any threshold. The stroke width, fill and style are not part of the measure. Rationale: the diagonal is the same for open and closed shapes and for a sliver (area would be 0 for every open path and nearly 0 for a sliver; length would keep a tiny coil and remove a long thin line).
50. Given the preview, then every path the operation would remove is drawn with the preview colour (`--preview-new` 1.5 px outline over the original, the original dimmed to 35 % opacity) so the maker sees the specks before they go; unaffected paths are untouched; the count line updates live.
51. Given a **compound path**, then each outline is measured by itself (Proposal, Frage 529 notes it): an outline smaller than the threshold is dropped (a speck inside a trace's hole is cleaned out), the others stay, and the object stays a compound path even with one outline left (no silent conversion). If every outline is smaller, the whole object is removed.
52. Given a **group**, then its members are measured one by one; a group is never removed for being small itself; a group left with no members is removed (and the notice says "1 empty group removed"). The group's bounding box is not the measure.
53. Given **locked** or **hidden** objects (and members of a locked or hidden layer or group), then they are never removed and not previewed; the notice counts them ("3 locked or hidden skipped"). Hidden is read by `0050`'s rules.
54. Given **primitives** (rectangle, ellipse, polygon, star), then they are measured by the bounding box of their outline and removed whole like a path. Given **text, images, code objects, generated objects, fixtures, guides and linked clones**, then they are never measured or removed (a clone follows its source; the source is measured if selected).
55. **(Amended, UX D2.)** Given Apply, then exactly one commit "Remove small paths" removes all of them atomically, nothing else changes and the selection becomes the objects that remain selected. There is **no notice after a clean Apply**; a notice only when something was skipped ("3 locked or hidden skipped") or a side effect happened ("1 empty group removed"). Ctrl+Z restores them in their old stack positions and groups in one step.
56. Given a threshold of 0.5 mm and a selection of: a 0.3 x 0.3 mm square path (diagonal 0.424), a 0.4 x 0.4 mm one (0.566), a 200 mm line with a 0.01 mm offset curve (diagonal about 200), then only the first is removed. Given the threshold 0.566 and the second: diagonal exactly equals within 1e-9 mm: the shape stays (strict).

**Slice 3 limits.**

57. Given Simplify or Remove small paths, then neither writes anything to the file format beyond ordinary path geometry: no `format_version` change.
58. Given a document with a page of each kind (laser, plotter, embroidery, CNC), then both operations work in all of them (the operations are document edits).
59. **(Amended, UX D1.)** Given any of the three operation bars open, then it closes when another tool is chosen, the selection changes, or Undo or Redo is pressed, with the preview removed and nothing written.
60. Given the operation names, then the history list (`0020`, R-HIST-001) names them "Simplify" and "Remove small paths".

### Slice 4: Smart simplify

**What "model" means (customer ask 2b).** A **deterministic error-metric model**, not a learned one: for every node, the cost of removing it is the area (in mm²) between the old outline and the outline with that node removed and its two neighbours refitted (a cubic through the neighbours fitted to the removed run, as `fit_piece` does); corner protection by turning angle; the nodes are removed cheapest first, the costs of the two neighbours are recomputed after each removal. The same input always gives the same output, byte for byte. Nothing is trained, downloaded or sent anywhere (Frage 530 asks whether a learned model is wanted later; default no).

61. **(Amended, UX D1.)** Given a selection with a plain or compound path, then the button **Smart simplify** (Select and Node bar; no default key) opens the **Smart simplify bar** (in place, as criterion 34) with: **Amount** as a value field with a slider 0 to 100 % of the nodes to remove (default 30 %, Proposal) and, with a single path selected, a **Nodes** field showing and accepting the target node count (the two always agree); with several paths selected the field shows the total and is read only; a "Keep corners" toggle (on); a "Corner angle" field in degrees (default 35, range 5 to 90, shown only when Keep corners is on).
62. Given Amount x % and a path of n nodes, then the result has n - round(n x / 100) nodes, but never fewer than the floor: 2 for an open path, 3 for a closed one (or n if n is below that). Each path of a multi-selection gets that rule on its own. Typing a node count N into the field sets Amount to (n - N) / n x 100 and rounds to N exactly for a single path.
63. Given Amount 0 %, then the bar's readout says "Nothing to do" and Apply is dimmed; the path is not touched.
64. **(Amended, architect ADR 0110.)** Given the slider moved, then the preview updates within 50 ms CPU time per move on a path of 5000 nodes (the removal order is computed once when the bar opens, in 500 ms or less CPU time for 5000 nodes, and the slider replays it). A longer computation runs frame by frame in the session (about 8 ms thread CPU time per frame, no worker); while it runs the bar says "Working..." and Apply is busy.
65. **(Amended, architect ADR 0110 decision 4.)** Given the removal order, then at a higher Amount the node set is a subset of the node set at a lower Amount (the nodes of 50 % are a subset of those of 30 %): moving the slider back and forth never reshuffles nodes. A removal that would make the outline cross itself is skipped in the order, so the slider may **stop short of 100 %**: the highest reachable amount and its node count are named in the readout ("Reaches 40 nodes"). Test: ten amounts from 10 % up to the reachable maximum, subset relation checked on the survivor ids.
66. Given **Keep corners** on, then no corner (turning angle at or above the field) is removed while a non-corner node exists; corners are removed only after every other node is gone, cheapest first. Test: a star (5 corners) with 20 mid-edge nodes at any Amount that leaves 5 or more nodes: all 5 corners stay at their positions within 1e-9 mm. At an Amount that leaves 3 nodes the corners go cheapest first and the notice says "2 corners had to be removed."
67. Given **Keep corners** off, then all nodes are ranked by cost alone.
68. **(Amended, architect ADR 0110 decision 6.)** Given the readout, then it shows "Nodes 240 to 168" (the totals of all affected paths) and "Max deviation 0.120 mm": the **largest two-sided distance between each replaced stretch of nodes and what replaces it** (flattened to 0.001 mm), per stretch, the worst over the selection. It is **never below the true Hausdorff distance** of the whole old and new outlines (criterion 36 measures that directly), so it is an honest upper bound. The numbers are the real measurement of the shown preview.
69. Given equal removal counts, then the smart result of the fixture set (a circle of 200 nodes, a rounded rectangle of 120 nodes, a traced letter S of 300 nodes, a heart of 80 nodes) has an area difference to the original that is equal to or smaller than the area difference of Simplify (slice 3) reduced to the same node count. This is the reason the operation exists; the tester checks it on the fixtures in `tests/fixtures/`. (If the implementer shows with data that one fixture cannot hold, the criterion says which and why in the PR.)
    **Implementer data (slice 4, `curvyo-geometry-core/tests/path_reduce_golden_0172.rs`):** area between the outlines, both ways, over the node counts Simplify reaches. The rounded rectangle holds down to 30 % of its nodes (smart is far better: 2.4 against 7.3 mm² at 18 nodes). It does **not** hold as written on the other three: the circle (Simplify reaches 8 and 4 nodes; smart loses 1.7 and 2.1 times), the jittered trace (up to 2 times at about 150 of 300 nodes) and the heart (up to 1.4 times at 48 nodes; it wins at 74, 51 and 43). Why: Simplify places its new nodes anywhere, Smart keeps a subset of the old ones (the price of a slider that never reshuffles, criterion 65), and the old nodes of a 200-gon or a noisy trace sit on the outer corners of its facets or on the noise.
70. Given closed and open paths, then they keep their kind, end nodes of an open path and the first node of a closed one never move or go (as criterion 39), the result keeps the kind Corner on kept corners and Asymmetric on smooth nodes (criterion 40), nodes of the result are never added (count only falls).
71. **(Amended, architect ADR 0110 decision 4.)** Given compound paths, groups, locked, hidden objects, primitives and clones, then the rules of criteria 41 and 42 apply (an outline that would cross keeps its nodes, the rest are skipped and counted); a smart removal that would cross is skipped and the slider stops at the reachable maximum (criterion 65).
72. Given the preview, then it is drawn as in criterion 46; the removed nodes are not drawn, so the maker sees which nodes survive. A node about to go is not shown (no clutter).
73. **(Amended, UX D2.)** Given Apply, then exactly one commit "Smart simplify" rewrites the anchors atomically; **no notice after a clean Apply** (the numbers were in the bar); a notice only for skipped items or side effects ("2 corners had to be removed", "1 locked skipped"). Cancel and Escape write nothing.
74. Given the same document and settings on two machines (desktop and wasm), then the resulting anchors are identical to within 1e-9 mm and the node order is identical (deterministic, no hash-order dependence).
75. **(Amended, UX D1.)** Given a document with 200 paths of 100 nodes each selected, then opening the bar takes 2 seconds CPU or less in total and stays cancellable.
76. Given a path with fewer than 4 nodes, then the Amount slider is disabled with "Too few nodes to reduce." Given one of 4 nodes, only 0 or 25 % are reachable by rounding: the slider snaps to reachable counts.
77. **(Amended, UX D1.)** Given the bar open and the selection changed by the maker, then the bar closes without writing.
78. **(Amended, architect ADR 0110 decision 8.)** Given any operation bar with a preview open, then Ctrl+Z and Ctrl+Shift+Z are consumed with no history change (they also close the bar without writing, criterion 59) and the history panel refuses Undo and Redo until the bar is closed: the history is never altered under a preview.
79. Given a closed path whose nodes are all corners (a polygon of 12 corners, angles 30 degrees apart each, field 35), then none is a corner by the rule (angle below 35): the polygon smooths like any outline and the result is exact within the deviation shown; with field 25 all are protected and Amount reduces nothing beyond the floor, the notice says "All nodes are corners at 25 degrees."
80. Given an approved slice, then the Frage 530 default A applies and no model file, download or network call exists (checked by `cargo deny` and a grep for new dependencies in the PR review guide).

### Slice 5: The gaps (Specified, customer 2026-12-06: Frage 531 answered A)

Built in this order, each sub-slice one PR the customer can try: 5a, then 5b, then 5c. The numbers in the criteria (0.05 mm, 0.001 mm, 2 mm, 24 px) stay product owner proposals the customer may veto at the demo; the scope is accepted. "The reference of several nodes" below always means anchors only, handles never count.

**5a Numbers and keys** (Illustrator and Inkscape both have them; cheapest).

81. Given one or more nodes selected in the editing set (several paths allowed), then the Node bar shows two number fields **X** and **Y** in the display unit, rounded to 3 decimals for display, exact in the document. With one node the fields show its anchor position; with several they show the centre of the axis-aligned bounding box of the selected **anchors** (handles and the other nodes of the path are ignored). Typing a value and pressing Enter (or leaving the field by Tab or click) moves **all** selected nodes by the same difference (typed minus shown, per axis; the other axis is not touched), handles go along, as one `move_anchors` commit and one step. Entering the value that is already shown records nothing. Tests: node at (12.5, 40): X shows 12.5; typing 20 gives (20, 40), one step; nodes at (10, 10), (30, 50) show (20, 30); typing X 25 gives (15, 10) and (35, 50); position error at most 1e-9 mm.
82. Given the fields, then they accept what every length field accepts (`parse_length`: a number with point or comma, a sign, an optional `mm`, `cm` or `in` suffix, "2 cm", "0,5in"; no arithmetic), reject non-numbers and values beyond +-1e7 mm with the field's invalid look and no write, keep their value on Escape, and are dimmed with nothing selected. While an operation bar (Simplify, Smart simplify, Remove small paths, Corner radius) is open they are absent (criterion 98).
83. Given the Node tool, the canvas focused, no drag, no entry chip or text field open and at least one node selected, then **Tab** selects the next node of the path that holds the **active node** (the node selected last; with a marquee, the one closest to the first node in stored order) and **Shift+Tab** the previous one; the previous selection is replaced. Order is the stored node order; on a closed path Tab wraps from the last node to the first, on an open path it stops (no change, key consumed) at the ends; it never jumps to another path of the editing set. With no node selected, Tab selects the first node of the first path of the editing set (document order) and Shift+Tab the last node of the last path. The canvas scrolls only if the node lies outside the visible canvas and then by the smallest pan that puts it 24 px inside; it never zooms. Tab inside any text field or bar keeps its field meaning (the gate of `0044`). Tab does not walk nodes while an operation bar is open (it moves the focus as everywhere; a node selected under a bar would close it, criterion 77). Tab is consumed only when it selects a node (so with the Node tool but nothing editable it still leaves the canvas).
84. **Enter** in the Node tool with at least one node selected, the canvas focused, no operation bar and no entry chip puts the focus in the **X** field with its text selected (with no node selected, Enter is not handled; with a bar open it keeps its bar meaning). Given a keyboard-only maker, then Tab, Enter, arrows (criterion 10) and the X/Y fields together reach and place every node of a path of 20 nodes without a pointer (the tester drives it by keys only and checks each node's position).

**5b Insert, delete, clean up** (the three most asked of a node editor after the above).

85. Given a segment selected (both end nodes of the segment selected; with a run of k selected nodes, its k-1 segments) and the new field **Divide into** (integer 2 to 20, default 2; other input is rejected like criterion 82) in the Node bar, then the **one** button **Insert nodes** (the existing Insert node button, renamed; no second button) splits each selected segment into n parts (**Proposal**, vetoable at the demo): for n >= 3 at equal **arc-length** steps; for n = 2 the new node sits at t = 0.5 on a curve (what Insert node does today, accepted behaviour) and at the middle of a straight segment; the shape does not change: the outline stays within 1e-9 mm (de Casteljau), for n >= 3 the split positions are within 1e-6 of the segment length of the exact equal steps, one commit, one step. The new nodes are Corner on a straight segment and Asymmetric on a curve (tangent-continuous); the new nodes are selected afterwards, the old selection is kept. Tests: a straight 90 mm segment divided into 3 gives nodes at 30 and 60 mm (within 1e-6 mm); a quarter-circle curve divided into 4 has four arcs of equal length within 1e-6 of the length and an outline unchanged within 1e-6 mm; two selected segments with n = 3 add 4 nodes.
86. Given nodes selected, then **Delete** keeps today's behaviour (reconnect with the old handles, `0002` criterion 13) and **Ctrl+Delete** (also the bar's second button "Delete, keep shape") removes the nodes and refits each joined run with **one cubic per joined run**, fitted by `span_fit` of Smart simplify and measured by Smart simplify's two-sided deviation, so that the outline stays within **0.05 mm** of the old one, When the fit cannot reach 0.05 mm, the nodes are still removed with the best fit and the notice says "Shape changed by up to 0.31 mm" (the largest sampled deviation, two decimals). A path never drops below 2 nodes (open) or 3 (closed): a delete beyond that keeps today's behaviour for Delete and refuses for Ctrl+Delete. Frage 532 stays at default A (plain Delete unchanged). Test: remove the apex node of a 5-node arc, outline within 0.05 mm; remove a corner of a square (cannot fit) gives the notice with the true deviation.
87. Given the new **Clean up** button (Select and Node bar; dimmed with nothing selected), then for the selected paths (compound members and group children included, locked and hidden skipped and counted) it removes: a run of consecutive nodes whose anchors all lie within **0.001 mm** of the first node of the run (distance to the kept node, so a chain never drifts; the first is kept, its incoming handle stays, the last node's outgoing handle replaces its outgoing handle); on a closed path the last and first node count as consecutive; zero-length segments (both anchors within 0.001 mm and both handles within 0.001 mm of their anchors; a looping curve with equal anchors but long handles stays); and stray single-node paths (a selected path with one node, or all nodes within 0.001 mm of one another). The end node of an open path is never removed to close a gap. One commit and one step, **no notice when something was cleaned** (no success notice, no counts of what came out); with nothing to clean, "Nothing to clean up." and no commit; a notice only for skipped items ("Skipped: 1 locked path, 2 hidden paths.").
88. Given Clean up, then it never moves the outline by more than 0.001 mm (flattened at 0.0005 mm), never changes node kinds except that a merged duplicate takes the kind of the survivor, never changes the open or closed state, and a second Clean up on the result changes nothing.
89. Given an imported DXF and an SVG whose paths have duplicate nodes (fixtures in `tests/fixtures/`), then Clean up leaves no consecutive pair of anchors (closed paths: including last and first) closer than 0.001 mm, and the result equals the golden file (golden test; the counts are checked in the test, not shown).

**5c Round a corner node** (laser and mill outlines need rounded corners; Illustrator and Affinity have it).

90. Given one or more **Corner** nodes selected on paths (not primitives) whose neighbouring segments are straight or curves, then the Node bar field **Corner radius** (an in-place bar like the Simplify bar, with Apply and Cancel; display unit, default 2 mm, range 0.01 to 1000 mm, wheel) with a live preview rounds each selected corner: the corner node is replaced by two nodes on the neighbouring segments at the tangent distance d = r / tan(a / 2) from the corner (a the interior angle) and a cubic arc between them. For straight neighbours the arc is within 0.0003 times r of a true circle of radius r (one cubic up to a sweep of 90 degrees, two cubics, three nodes in all, above that up to 150 degrees; a sharper corner than 30 degrees is skipped, criterion 92). For a curved neighbour the trim points lie at arc-length d from the corner (the curve is cut by de Casteljau, its outline unchanged) and the blend is a cubic that is tangent at both trim points (angle error at most 0.01 degrees, "G1"); here the corner radius is the nominal radius, not a circle (Proposal, the architect confirms the construction). One commit on Apply; Escape cancels; the preview computes within 50 ms CPU time for 200 selected corners.
91. Given a radius that does not fit (d exceeds **half** of the shorter neighbouring segment's length, so two neighbouring rounded corners never meet), then the radius is reduced for that corner to the largest that fits and the readout says "Radius limited to 3.2 mm at 2 corners" (the smallest reduced radius, the number of corners); no node crosses. A corner whose fitting radius is below 0.001 mm is skipped and counted ("1 corner too short"). Test: a 10 mm square with r = 8 gives r = 5 at every corner; a 10 x 40 rectangle with r = 8 gives r = 5.
92. Given a corner of deflection below 0.5 degrees (a straight pass) or sharper than 30 degrees interior angle, an end node of an open path, a Smooth or Symmetric node, then it is skipped and counted in the readout ("3 not corners"); Apply with nothing to round is dimmed.
93. Given the result, then the nodes of an arc are Asymmetric and the neighbouring segments keep their kind; a switch **Chamfer** in the same bar replaces the arc by a straight line between the same two trim points, whose two nodes are **Corner** kind (the field then reads "Distance" inside, accessible name "Chamfer distance, millimetres", and its number is d itself, the setback along each neighbour, same limits as 91). One step.
94. Given a primitive (rectangle with its own corner radius, `0057`), then nothing changes: the primitive's own Rounded handle remains its way; a mixed selection rounds the paths and counts the primitives skipped.

## Interplay with `0175` and `0176` (product owner, 2026-12-06)

Both specs are Draft on main. One owner per key and per surface; neither spec claims the other's.

| Key or surface | Owner | The other spec |
|---|---|---|
| Tab, Shift+Tab, Enter (Node tool, canvas focused; Enter focuses the X field) | `0172` slice 5a (criteria 83, 84) | `0175` uses none of them |
| Arrows, Shift+arrows (nudge nodes; consumed with no effect while an operation bar is open), Shift on a drag (axis lock), Ctrl+L (Simplify) | `0172` slices 1 and 3 | none |
| Delete (as today), Ctrl+Delete (keep shape) | `0172` 5b (criterion 86) | `0175` claims no delete or cut key; Ctrl+X is not claimed by either |
| Ctrl+C, Ctrl+V, Ctrl+Shift+V, Ctrl+D | `0175` slices 1 and 4 (objects and nodes, one clipboard) | `0172` claims none |
| Alt on a lasso or marquee (subtract), Shift (add) | `0175` slice 3 (criterion 12) | `0172` uses Alt on no gesture (Alt-drag stays in Later 3) |
| Node bar: Reverse, Show direction, Simplify, Smart simplify, Remove small paths, X, Y, Divide into, Insert nodes, Delete keep shape, Clean up, Corner radius, Chamfer | `0172` (all of them) | `0175` adds no Node bar control |
| Edit menu entries Copy, Paste, Duplicate, and the Preferences switch "Show the original while moving or scaling" | `0175` | `0172` adds nothing to either |
| CPU budget of a node drag, a move and a scale step | `0176` measures Select move and scale (criterion 1); `0172` criterion 64 owns the preview budgets of its bars | `0176` may add the Node tool drag in its findings, no `0172` change |

Rules that follow, so that no two behaviours collide:

- **Selection after a node paste** (`0175` criterion 15): the pasted nodes are selected, so the X/Y fields show their centre (criterion 81), Tab walks from the last pasted node within that subpath (criterion 83), and Clean up and Corner radius work on them like on any selected nodes.
- **Ctrl+D in the Node tool** duplicates the selected objects as in the Select tool (`0175` criterion 3); it never duplicates nodes (node copy and paste does that). A line in `0175`'s Depends records it.
- **No document change under a preview** (criterion 78): while an operation bar is open (Simplify, Smart simplify, Remove small paths, Corner radius), Ctrl+V, Ctrl+Shift+V, Ctrl+D, Delete, Ctrl+Delete, arrow nudges, Insert nodes and Clean up are consumed with no effect, as Ctrl+Z is; Tab and Shift+Tab do not walk nodes (the focus moves as everywhere, D11); the bar replaces the Node bar, so the Node bar controls are absent, not dimmed, and the canvas context menu stays closed (D12). Ctrl+C stays allowed (it changes nothing). This holds for `0175` slices 1 and 4 too; the tester of `0175` adds one test.
- **The ghost** (`0175` slice 2) belongs to the Select tool's move, scale, rotate and skew. The Node tool's drag and the axis-lock badge of `0172` criteria 1 to 9 are not a ghost and are not switched by it.
- **Alt on Linux** is unreliable (`0031` UX notes): nothing in `0172` depends on it; `0175` criterion 12 is the only Alt gesture in the Node tool.

## Findings after the demo (PR #588, UX review, product owner 2026-12-06)

The UX review of slices 1 to 4 (PR #588, not merged) raised three product questions. Each has a default; new criteria continue the numbering (95 onwards); nothing is renumbered.

**F1. Smart simplify takes a 4-node circle to 3 nodes at 30 % (3.8 mm deviation).** This follows criterion 62 (n minus round(0.3 n) = 3, floor 3 for a closed path) and the readout shows the deviation, so the rule is met; but a result that destroys the shape by a visible amount at the default is a poor first impression. **Resolved by Frage 550 answered A (customer, 2026-12-06):** unchanged, the readout shows the deviation; the slider is the strength control and the result is best effort with the least deviation, no hard stop.

**F2. Simplify at its 10 mm maximum leaves 105 of 240 nodes on a trace.** This is the area guard of criterion 41 working (an outline that would change its area by more than the tolerance times its length keeps its nodes). Decided (no Frage, reversible): the guard stays; 95 makes it visible.

**F3. Smart simplify Amount and Angle are not remembered after Cancel (Rust reopens at the default).** Decided: all values of the four bars are remembered for the session (96). Not stored in the file, not in Preferences.

95. Given Simplify at any tolerance, when the area guard (criterion 41) leaves outlines unchanged or stops short, then the bar's readout says so with a number: "105 of 240 nodes kept: more would change the area" (or the existing "unchanged" wording extended by the reason); the node count never exceeds what the readout names. Test: the traced fixture of PR #588 at 10 mm gives the 105-of-240 readout.
96. Given a Simplify tolerance, a Smart simplify Amount (percent or node count mode) and Angle field, a Remove small paths threshold or a Corner radius (and its Chamfer switch) set in a bar, then closing the bar with Apply **or** Cancel keeps that value and the mode, and the next opening of the same bar shows it, until the app is closed (a Reset button is not needed: the field is typed over). Test: open Smart simplify, set Amount 55 % and Angle 20, Cancel, reopen: 55 % and 20, with the same preview.
97. **Withdrawn, not built (Frage 550 answered A, customer 2026-12-06).** The field "Stop at deviation" is dropped; the number stays so the others keep theirs. The "why it stopped" readout of criterion 95 and Smart simplify's "Reaches n nodes (crossing)" (criterion 65) remain.
98. Given an operation bar open, then the X and Y fields, Divide into, Insert nodes, Delete keep shape and Clean up are **absent** (the bar replaces the Node bar, not dimmed controls), the canvas context menu does not open, and their keys are consumed with no effect (criterion 78's rule applied to the new controls).
99. (First task of 5a.) Given the Simplify, Smart simplify and Remove small paths fields, which show mm today whatever the display unit, then they use the **display unit** like X and Y (typed text parsed by `parse_length`, stored values in mm unchanged, ranges and defaults converted: 0.1 mm shows as "0.1 mm" or "0.0039 in (the field shows 4 decimals in inches)"). Test: with inches, Simplify default shows 0.004 in and typing 0.01in gives 0.254 mm.

**Frage 550 (NODE-SMART-LIMIT), answered A (customer, 2026-12-06): Should Smart simplify stop before it ruins the shape?** At the default 30 % it turned a 4-node circle into 3 nodes with a deviation of 3.8 mm.
- A (chosen): no; the rule of criterion 62 stays and the readout shows the deviation.
- B, C: a field "Stop at deviation" (criterion 97): not chosen, withdrawn.
Customer's words (translated): "A. There should be a slider for how strongly to optimise, and then best effort with as little deviation as possible. Do not stop hard." The Amount slider is that control; nothing cuts it short except the crossing guard (criterion 65).

## Later (not in this epic, recommended order, one line each)

1. **Align and distribute nodes** (R-EDIT-040's idea applied to anchors): needs a numbered UX of its own.
2. **Transform box for a node selection** (scale, rotate, flip about an origin, Affinity's Transform Mode): the largest of the gaps and a new gesture; its own story.
3. **Alt-drag and Ctrl-drag on a handle** (retract, break symmetry, 15 or 45 degree steps; Alt is unreliable on Linux desktops, `0031` UX notes), **Ctrl-click to cycle the node type**.
4. **Retract handle** (one click on a handle's node removes its handles; a Make line on a node, not on a segment).
5. **Join with auto-merge of close end nodes** and **merge nodes** (average).
6. **Simplify only the selected nodes** (a stretch): Inkscape's long-asked bug. Needs the node selection UI; after slice 4.
7. **Select similar nodes** and **invert node selection**.
8. **Auto-smooth** node type.
9. **Curvature comb**, **path outline preview** (wireframe), **node-snapping switches** of their own (Affinity has them), **touch tuning** (a larger drag threshold, a node radius of 24 px).
10. **Keyboard bending of a segment** (`0031`'s proposal) and **Ctrl on bend** (keep handle directions).

## Out of scope

- A learned or downloaded model for the smart simplify (Frage 530).
- Nudge of objects in the Node tool (the Select tool does that), nudge of handles and segments.
- Simplify only a selected stretch of nodes (Later 6).
- Direction view as a document or file property; stroke markers (`0018`) are not the direction view.
- Reversing a primitive, a clone, text, an image: they are not paths. Convert first.
- A new crate, a new file format field or a `format_version` change: expected none in slices 1 to 4 (the architect confirms; slice 5 inserts nodes and rounds corners with existing path data).
- Removing small paths across the whole document with nothing selected (Select all first; Proposal).
- Machine-specific interpretation of the direction (climb or conventional milling): the direction is only drawn and reversed here; `0161` decides what a direction means for a mill.

## Proposals (not accepted until the customer says so; vetoable at the demo)

- All numbers in the criteria: 1 mm and 10 mm nudge (reused from `0044`), 35 degrees, 0.1 mm Simplify default, 0.5 mm small-path default, 30 % smart default, 24 px arrow spacing rule, 400 arrow cap, 0.05 mm shape-keeping delete bound, 0.001 mm cleanup distance.
- Bounding-box diagonal as the measure of "smaller" (Frage 529).
- Shift on a handle locks its displacement to an axis, as the customer wrote (Frage 528 offers the angle step instead).
- A closed path keeps its first node when reversed.
- The direction view and the arrow count, the start ring, the end bar.
- The deterministic cost model of slice 4 and its monotone removal order.
- The numbers of slice 5 (0.05 mm, 0.001 mm, 2 mm, 24 px, 30 degrees) and the whole Later list; the scope of 5a to 5c itself is accepted (Frage 531 A).

## Open questions

Each has a default; nothing blocks slice 1 to 4.

**Frage 528 (NODE-HANDLE-SHIFT): What does Shift do on a handle drag?** The customer asked for "like moving in the Select tool".
- A (default): Shift locks the handle's displacement to one axis, as for a node (criterion 4).
- B: Shift steps the handle's angle to 45 degree steps from the node (Illustrator, VectorStyler: constrains the angle), keeping its length.
- C: A for nodes, B for handles, and Ctrl for the other.
Recommendation: A, because it is exactly what the customer said; B is easy to add later on Ctrl.

**Frage 529 (NODE-SMALL-MEASURE): What does "smaller than" measure in Remove small paths?**
- A (default): the diagonal of the bounding box (criterion 49), per outline for a compound path, per member for a group.
- B: the path length.
- C: the enclosed area (open paths would count as 0).
Recommendation: A. A second question inside: **compound paths** per outline (default) or as one object by their whole box (the two differ for a trace's specks).

**Frage 530 (NODE-SMART-MODEL): Is a learned model wanted for Smart simplify?**
- A (default): no, the deterministic error-metric model (slice 4 definition); nothing downloaded, nothing sent.
- B: later, an optional local model that proposes corner positions; needs an ADR (licence, size, offline) and a new slice.
Recommendation: A: the cost metric is explainable, reproducible and offline; a model has no measured gain here.

**Frage 531 (NODE-SLICE5), answered A (customer, 2026-12-06): Which of the gaps do you want after slice 4?**
- A (default): 5a (typed X/Y, Tab), 5b (divide, shape-keeping delete, clean up), 5c (round corner), in this order.
- B: only 5a and 5b.
- C: you pick from the Later list.
Answer: A, built in the order 5a, 5b, 5c.

**Frage 532 (NODE-DELETE): Should plain Delete become shape-keeping?** It would change accepted behaviour (`0002` criterion 13).
- A (default): no; Delete stays, Ctrl+Delete is the shape-keeping one (criterion 86).
- B: Delete keeps the shape; Ctrl+Delete reconnects with the old handles (Inkscape's way, unverified).
Recommendation: A until you try both.

**Frage 533 (NODE-COMPETITOR): Which product is "VectorCraft"?** I found none; the table uses VectorStyler. Default A: VectorStyler stays, no other column is added. B: name the product and I add a column (the table is the only thing that changes).

Decided by the product owner (change if you disagree): slices cut by demo; Ctrl+L as the Simplify key; in-place bars with Apply and Cancel for the three operations that take a number; strict "less than" for the small-path threshold; nothing on an empty selection for Remove small paths; compound paths are reversed together; the direction view is a view setting.

## UX notes

In `ux-notes.md` (ux-engineer, 2026-12-05, revision 1). Its section 1 lists eight deviations D1 to D8 from the first draft of the criteria; all are applied above and marked **(Amended)** (D1 in-place bars, D2 no success notice, D3 start ring 26 px, D4 nudge readout, D5 Close path last in the bar, D6 arrow density, D7 direction view in the Select tool too, D8 the Pen is unchanged).

## Links

Requirements: R-EDIT-058 (new, `docs/requirements.md`), R-EDIT-001, R-EDIT-013, R-EDIT-014, R-EDIT-016, R-EDIT-020
UX notes: `specs/0172-node-edit-overhaul/ux-notes.md`
Builds on: `specs/0002-path-node-editing/`, `specs/0006-path-merge-split-and-node-types/`, `specs/0031-segment-drag-bending/`, `specs/0034-pen-path-extension/`, `specs/0044-editing-quick-wins/`, `specs/0053-node-marquee-selection/`, `specs/0055-compound-path-node-editing/`, `specs/0110-pen-modes-variable-stroke/`
Code touched or reused (for the architect): `curvyo-ui-core/src/node_tool.rs` (`live_drag`), `curvyo-ui-core/src/select_tool/move_drag.rs` (`lock_axis`), `curvyo-editor-wasm/src/session/key_table.rs` and `nudge.rs`, `curvyo-editor-wasm/src/session/move_indicators.rs`, `curvyo-render-core/src/move_axes.rs`, `curvyo-document-core/src/path_reverse.rs`, `curvyo-geometry-core/src/outline_refit.rs`, `cubic_fit/safe_fit.rs`, `curvyo-ui-core/src/pen_tool/freehand.rs`, `frontend/src/components/NodeToolbar.tsx`, `ClosePathGroup.tsx`, `frontend/src/lib/penText.ts` (`closeDimmed`)
ADRs: `adrs.md` (architect, 2026-12-05, Proposed) and `docs/adr/0110-path-simplify-reduction-order-and-outline-rewrite.md`; no new crate, no new dependency, no `format_version` change
PR: none
