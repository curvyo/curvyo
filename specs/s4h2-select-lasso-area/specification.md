# Select lasso as a closed area: the Node tool's lasso look and an area rule

Status: Done (PR pending, branch `story/select-lasso-area`; the PR number is set when it opens)
Priority: Should
Origin: Customer (2026-12-07, **Frage n412 (SELECT-LASSO) A, answered**; see "Decision").
Depends on: `0014` (Alt at the press, modifiers, legend), `0175` slice 3 (the Node tool lasso: `curvyo-ui-core/src/node_lasso.rs`, `lasso_line.rs`, `MarqueeOverlay::NodeLasso`), `0023` groups, `0050` hidden and locked, `0067` clipping.
Amends: `0014` criteria 16 to 20 and its UX section "Lasso line styling" (list below). Does not change `0175`.

## User value

As a maker I want the Select tool's lasso to draw a closed area that looks like the Node tool's lasso, and to select what the area crosses or encloses, so that one gesture means the same in both tools and I can pick a group of objects by drawing around them, not by tracing a line through each one.

**What other tools do.** Inkscape's Touch select (`Alt`+drag) is a free line that selects what it touches; Illustrator, Affinity, CorelDRAW and LightBurn have a closed lasso (Illustrator: objects the area touches or encloses). Curvyo keeps Alt+drag from Inkscape and gets the area rule that most vector tools use.

## Decision

**Frage n412 (SELECT-LASSO): Select tool lasso, touch line or closed area? Answered A (2026-12-07).** A = the Select tool's lasso becomes a closed-area lasso with the Node tool lasso's look; B = keep the touch line. The customer, after asking for an opinion, chose A because he likes the Node tool lasso's look (closed red dashed line, light fill, rings on what is selected) and wants the same in the Select tool. The selection rule below is the product owner's **(Proposal)**, accepted as the decision and vetoable at the demo.

## The rule (the one sentence)

An object is selected when the lasso's closed outline **crosses its outline** or the object **lies entirely inside** the area. An object that only **contains** the whole lasso (a big filled background the loop lies inside, no crossing) is **not** selected.

- **Test geometry: the outline, not `object_bounds` (Proposal).** The marquee's touch mode uses the (oriented) bounding box (`0014` criterion 9) because a box drag is a rough gesture; a lasso is a drawn shape, and a box test would select a long diagonal stroke whose box merely overlaps. The outline test is also what `0014` criterion 20 uses today (outline proximity, filled interior never counts), so "a loop inside a filled object selects nothing" stays true. Consequence: unlike the marquee, a lasso inside a big rectangle's fill never selects the rectangle.
- **Outline of an object:** its path flattened to 0.01 mm, the centre line (stroke width and fill are ignored); a compound path: all its subpaths; a text object: the outline of its glyphs as laid out; an image (and any object without a path): the four edges of its oriented box; a group: all outlines of its leaves; a clip group (`0067`): the clip shape's outline and the outlines of the leaves where they are inside the clip (what is visible).
- **Crossing:** the lasso line (closed back to the press by a straight segment, criterion 5) and the outline share a point, or come within **0.001 mm** (the node lasso's line tolerance; zoom-independent, replacing the old 8 px proximity).
- **Entirely inside:** no crossing, and the object's outline lies in the even-odd interior of the closed lasso. One outline point tested is enough (no crossing means all of it is on the same side); a self-crossing lasso's holes are outside, as in the Node tool.
- **What is a candidate:** the top-level objects of the context (`0023` criterion 9; a group is one object), effectively visible and not locked (`0050` criteria 19, 20, 42).

## Acceptance criteria

### Gesture and look (all numbers from `0175` slice 3 and its ux-notes section 5)

1. **Arming (`0014` 16 and 17 kept).** Given the Select tool, when Alt is held at the press and the pointer then moves more than 3 px, then the drag is a lasso, also when the press landed on an object or a handle; Alt pressed after the press does nothing (decided at the press); the lasso cursor shows as soon as Alt is held over the canvas, as today.
2. **Look.** Given a lasso drag, then the drawn line is 1.5 px, dashed 4 on / 3 off, in `--marquee-contain` (red), the closed area is filled with `--marquee-contain-fill` (12 %), and no part of it uses the old green (`--marquee-touch`). The line, fill and cursor are the `MarqueeOverlay::NodeLasso` overlay's own (reused, not copied).
3. **Rings.** Given a lasso drag, then every object the rule of this spec selects at the pointer's current position shows the node marquee's pre-selection ring look (`--hover-box`, 65 %, white casing; the Select tool's own hover box, since an object has no node), live in every frame; they vanish at release.
4. **Legend (wording to be reused).** The modifier-state legend shows next to the pointer: `5 objects · Replace`, `5 objects · +Add`, `5 objects · −Remove`; `1 object`, `0 objects` for the counts 1 and 0; Shift and Ctrl change the word and the minus badge live (Ctrl shows the minus badge, also with Alt). Same placement rules as the node lasso's legend.
5. **Closing side.** The straight line from the pointer back to the press point has the same look, so the shape always reads closed; points are stored at 2 screen px spacing at least.
6. **Screen reader and accessibility.** After the release the canvas status region (`role="status"`, polite) says `Selected 5 objects.` / `Selected 1 object.` / `Selection cleared.` / `Removed 3 objects from the selection.`; the legend is `aria-hidden`; the single-pointer and keyboard alternatives are the box marquee, Ctrl+A and Tab (WCAG 2.5.1); contrast and halo are the node lasso's.

### Selection rule

7. **Crossing.** Given two rectangles 20 x 20 mm at (0, 0) and (60, 0) and a lasso that crosses only the first one's right edge, then exactly the first is selected.
8. **Entirely inside.** Given a 20 x 20 mm rectangle at (0, 0) and a lasso polygon (-5, -5), (25, -5), (25, 25), (-5, 25) (no crossing), then the rectangle is selected; given the same lasso with its corner (25, 25) moved to (19, 25) (cuts the rectangle), then it is selected by crossing; given the lasso (5, 5), (15, 5), (15, 15), (5, 15) lying entirely inside the rectangle, then the rectangle is **not** selected (container rule).
9. **Container not selected.** Given a filled 400 x 300 mm background rectangle and a 30 x 30 mm lasso inside it that crosses a small circle, then the circle is selected and the background is not; given the same lasso crossing nothing, then nothing is selected and a plain lasso clears the selection (criterion 15).
10. **Concave polygon.** Given a C-shaped lasso (the polygon (0,0), (40,0), (40,10), (10,10), (10,30), (40,30), (40,40), (0,40)) and a 6 x 6 mm square placed in the notch at (20, 15) that does not touch the line, then the square is **not** selected (it lies outside the area); a square at (2, 2) inside the C is selected; a square straddling the C's inner edge at x = 10 is selected (crossing).
11. **Self-crossing lasso.** Given a figure-eight lasso, then an object in either loop is selected; given a lasso that crosses itself and leaves a hole, an object only inside the hole is not (even-odd, as the node lasso).
12. **Tolerance.** Given an object outline 0.0005 mm from the lasso line, then it counts as crossing; 0.005 mm away it does not. The result is the same at zoom 25 % and 800 % (no pixel tolerance).
13. **Hidden, locked.** Given an effectively hidden or effectively locked object (own flag or an ancestor's, `0050` 19 and 20) fully inside or crossed by the lasso, then it is not selected and gets no ring; it does not count in the legend.
14. **Groups, clip groups, compound, text, image.** Given a group of two squares, then a lasso crossing one leaf selects the group as one object (never a leaf, outside an entered group); a lasso that encloses only one of the two leaves, without crossing, does not select the group (it is not entirely inside); given a group entered (`0023`), only its children are candidates; given a clip group (`0067`) whose leaf extends 50 mm beyond its 20 mm clip square, a lasso 10 mm outside the clip square but inside the clipped-away part selects nothing; given a compound path of a ring (outer 40 mm, hole 20 mm), a lasso entirely inside the hole selects nothing (a lasso inside the hole contains no outline) and one crossing the hole's edge selects it; given a text object, a lasso crossing a glyph outline or enclosing the whole text selects it, a lasso only between two letters does not; given an image 40 x 30 mm, a lasso crossing one edge of its box or enclosing the whole box selects it, a lasso inside it does not.

### Combine, nothing, Escape

15. **Combine (`0014` 19 and 20 kept, the node lasso's keys).** Given the result at the release: none held replaces the selection; Shift adds; Ctrl removes strictly (an object not selected before is never added by Ctrl); Ctrl wins over Shift; Alt only arms the lasso (Alt+Shift adds, Alt+Ctrl removes, as `0014` criterion 19 says today). Test with five rectangles of which 1 to 3 are selected: a lasso around 2 and 3 with Ctrl removes exactly those, Shift adds, plain replaces.
16. **Nothing.** Given a lasso that selects no object, then a plain lasso clears the selection, Shift and Ctrl leave it as it was (as `0014` criterion 20 and the node lasso, `0175` criterion 25).
17. **One step.** One lasso gesture is exactly one selection change and one entry for undo of the selection if selection steps exist in history, none otherwise (as the marquee); a drag that never leaves the 3 px zone is a click and unchanged.
18. **Escape.** Given a lasso drag in progress, when Escape is pressed, then line, fill, rings and legend vanish in the frame of the key and the selection is exactly as before the press.

### Performance

19. **Cost.** Given 2 000 objects of 20 nodes each and a lasso of 500 stored points, then the result of one pointer event is computed in under 8 ms of thread CPU time (measured as `CLAUDE.md` §5 says, never wall time), computed once per event and read by the draw, the legend and the release.

## Amends `0014`

| `0014` criterion or section | Change | Marker in `0014` |
|---|---|---|
| 16 (lasso arms at the press, free line follows the pointer) | arming and Alt-at-press **kept**; "a freehand line" becomes the closed lasso of criteria 1 to 5 here | (Amended) |
| 17 (Alt-press on an object is a lasso, never a move) | **kept** unchanged | (kept; cross-reference only) |
| 18 (selects every object whose outline is within 8 px of the line) | **replaced** by the rule of this spec (crossing or entirely inside, 0.001 mm, criteria 7 to 14) | (Amended) Superseded by `s4h2` |
| 19 (Shift adds, Ctrl removes, Ctrl wins) | **kept** | (kept) |
| 20 (nothing touched: plain clears, Shift or Ctrl no-op) | **kept**, text "never comes within tolerance" becomes "selects nothing by the rule of `s4h2`"; a lasso entirely inside a filled interior still selects nothing | (Amended) |
| UX "Lasso line styling" (green dashed, `--marquee-touch`) | **replaced**: red dashed closed line with fill, rings, `--marquee-contain` (criterion 2 here) | (Amended) Superseded by `s4h2` |
| Out of scope "Filled-interior-based ... lasso tests outlines only" | still true; now also says "lies entirely inside" counts | note |
| Section "Lasso (freehand touch-line)" heading, Modifier-state legend (`Touch · Replace` for the lasso) | legend wording for the lasso becomes `<n> objects · Replace` (criterion 4 here); marquee legend unchanged | (Amended) |

Edits to `0014` in the same PR: add the markers above, one "Superseded by `s4h2` (Frage n412 A, 2026-12-07)" note under the section heading and criterion 18, no rewrite of the old text (it stays as the record). `0175` criterion 23 ("the Select tool's lasso is a touch line and stays unchanged") and ux-notes U3 get one line: "Superseded: the Select tool's lasso is a closed area since `s4h2`."

## Out of scope

- A fill-aware lasso (select by touching the filled interior), a stroke-width-aware test, a lasso that selects whole contained containers; a mode toggle between touch line and area (Frage n412 B was not chosen).
- Lasso for touch screens, auto-pan at the canvas edge, keyboard-only lasso (as `0014`).
- Changing the marquee (box) rule, the Node tool lasso or `0175`.
- Selecting a leaf inside a group without entering it.

## UX notes

Reuse, do not restyle: the look and legend of `0175` ux-notes section 5 with "objects" for "nodes"; the Select tool's own hover ring replaces the node ring. The ux-engineer checks only the Select-specific parts (ring on a large object, legend flip near the tools, minus badge with Alt) before the build.

## Slices

1. **Slice 1 (this Ready slice):** criteria 1 to 19, the look, the rule, the amended `0014` text. End to end: Alt+drag in the Select tool draws the red area and selects.

## Links
Requirements: R-EDIT-010, R-EDIT-011 (`docs/requirements.md`)
PR: none yet
