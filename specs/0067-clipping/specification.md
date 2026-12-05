# Clipping: punch out a bitmap or a vector with another shape, without destroying either

Status: Done (PR #558; slices 1 to 3 in one PR by the customer's decision of 2026-11-30; Fragen 522 to 526 answered 2026-11-30; ADR 0109)
Priority: Should
Origin: Customer (request of 2026-10-17, translated): "I forgot clipping as a feature, so you can 'punch out' bitmaps and other vectors." On 2026-11-30 the customer said clipping may be built independently of the manufacturing and generator work. Everything marked **(Proposal)** is the product owner's and vetoable at the demo.

## User value

As a maker I want to cut a photo to the shape of a heart or a circle, or hide the part of a drawing that lies outside a frame, and still be able to move the shape, move the content, or release the clip later. For an engraving of a photo the clipped bitmap is the usual job; for a cut I want the clipped vector as real outlines.

**What other tools do.**
- **Illustrator**: Clipping Mask (the top object clips what is below; contents stay editable, release is one command) and Pathfinder Crop/Intersect (destructive).
- **Inkscape**: Object > Clip > Set Clip (non-destructive `clip-path`, editable with the Node tool, release unclips); Path > Intersection is the destructive way. A bitmap can be clipped only this way.
- **Affinity**: drag an object onto another to nest it; masks per layer.
- **LightBurn and Cricut**: no live clipping; the user intersects a shape with a bitmap's trace or uses "mask" for images in one case. Cut shapes are always destructive.

**What we do better.** The clip stays live and editable like Illustrator's, the laser job gets real geometry or only the visible dots, and the SVG file keeps a clip path Inkscape reopens as a clip, so the maker never has to Intersect by hand to get a clean cut, and never loses the original to do it.

## Words

- **Clip:** a closed shape (path, compound path, rectangle, ellipse, polygon, star, or a linked clone that resolves to one of these) that limits where another object is visible.
- **Content:** what the clip limits: any object or group, in slice 2 also an image (`0058`) and a shape with a Gradient fill (`0124`).
- **Clip group:** the one object the maker sees after Set clip: it holds the clip and the content. Its one-line meaning (customer rule, a new operation is explained before it is built): "Shows the content only where the clip shape lies; nothing is deleted." Release clip undoes it.
- **Visible region:** the part of the content inside the clip, the area where the output is made.

## Two modes

1. **Non-destructive (Set clip):** the clip and the content stay as they are; the canvas and every output show only what is inside. This entry.
2. **Destructive for vectors (Intersect):** the existing Intersection of `0016`, which already gives real outlines; this entry does not repeat it.

For a bitmap there is no destructive form that is also a bitmap in the file (a bitmap in the project file is the source file, `0058`): the clipped bitmap keeps all its pixels; only the visible area changes (slice 2).

## Slices

Each slice is one PR the customer can try end to end; model, kernel and renderer work is commits on the slice's branch.

| Slice | The customer can | Criteria |
|---|---|---|
| 1 Vector clip | Select two objects, press Set clip, see the content cut by the shape, move it as one, enter it, release it; cut it on a laser page as real outlines and export it to SVG with a clip path; use letters as the clip | 1 to 22d, 3a to 3e |
| 2 Pictures and shades | The same with a bitmap or a gradient-filled shape as content: shown, exported and engraved only inside the clip | 23 to 35 |
| 3 SVG clip paths | Open or import an SVG with `clip-path` and get live clips instead of unclipped objects | 36 to 44 |

A text object as the clip is part of slice 1 (Frage 526 B, criteria 3 and 3a to 3e).

## Acceptance criteria

"Group", "entered group", "context" are as in `0023`; "Objects panel" as in `0050`; "linked clone" as in `0049`; "marking style" as in `0046`; "laser page", "item", "leaf", "Image operation", "raster item" as in `0101`, `0029` and `0123`; "Burns" as in `0166`. All lengths mm. "At the kernel tolerance" means 0.01 mm (`0016`).

### Slice 1: vector clip

**Setting and releasing**

1. Given any state of the app, then **Set clip** and **Release clip** are two symbol buttons in the Select bar (always present; dimmed with a tooltip that says why when they do not apply, the rule of `0016`), with the tooltips "Set clip: the top object clips the others" and "Release clip". Core behaviour: the commands `set_clip` and `release_clip` in the document model, each one undo step ("Set clip", "Release clip").
2. Given a selection of two or more objects of the same context (`0023` criterion 8), when the maker presses Set clip, then the **topmost** object (highest in z-order, as Illustrator does) is the clip and every other selected object is content; the result is one clip group at the z-place of the topmost object, in the same parent, and it is selected. Test: two objects, then Set clip, then Undo: the document equals the one before, byte for byte.
3. Given a topmost object that is not a closed shape or a text object (an open path, a group, a dimension, a registration mark, a guide, a clip group), then Set clip is refused with "Set clip needs a closed shape or a text on top. Nothing was changed." and the offender is outlined red (the refusal style of `0016` criterion 15). A text object is accepted as the clip (Frage 526 B, criteria 3a to 3e). A group as the clip is out of scope (Combine or Union it first).
3a. Given a text object (`0074`) as the topmost object, then it is the clip with its text kept live: the glyph outlines of the text engine are the clip, the text is not converted, and the clip group's clip child is still a text object (Object to path on it afterwards gives the same visible region). Test: the word "CURVYO" in a bold face over a 100 x 40 rectangle: the visible region equals the intersection of the rectangle and the glyph outlines, within 0.01 mm.
3b. Given an entered clip group whose clip is a text, when the maker edits the string, the font, the size, the spacing or the transform of the text (`0074`), then the visible region follows live at every change, and the whole edit is the text's own undo steps (Ctrl+Z of the text edit, `0074`).
3c. Given a text clip whose string is empty, or whose glyphs have no area (spaces only), or whose font is missing, then Set clip is refused ("Set clip needs a closed shape or a text on top. Nothing was changed.") when it happens at Set clip; when it happens later by editing, the clip group keeps the clip and shows an empty visible region as criterion 20 (not deleted, not unclipped), and a missing font draws with the fallback of `0074`.
3d. Given a text clip, then a laser job (criterion 18) uses the glyph outlines (counters of letters like O and A are holes) at the kernel tolerance, and the text itself is not burned (the clip is never output).
3e. Given an **SVG export** of a clip group whose clip is a text (criterion 21), then the `clipPath` holds the glyph outlines as paths, not a `<text>` (a viewer without the font draws the same; Proposal); the text stays live in the project.
4. Given content that holds an image or a shape with a Gradient fill (any depth), then in slice 1 Set clip is refused with "Pictures and shades cannot be clipped yet. Nothing was changed." (Proposal; criterion 23 removes this refusal in slice 2). Text objects, paths, primitives, clones, compound paths, groups and clip groups are content.
5. Given Release clip on a selection that holds clip groups, then each becomes clip and content again as ordinary objects at their positions and z-places (the clip on top, as before Set clip), selected, in one undo step. The clip keeps its own fill and stroke from before (criterion 6 only hides them while it clips). Given a selection with no clip group, then the button is dimmed. Test: Set clip then Release clip gives the document back, byte for byte.
6. Given a clip group, then the clip's own fill and stroke are not drawn and not output; the style of the clip is kept in the file (Proposal; the clip's stroke can be shown while editing the clip, criterion 9).
7. Given Ungroup (`0023`, Ctrl+Shift+G) on a clip group, then it releases the clip (Proposal, one way to undo it); Group on a selection with a clip group makes an ordinary group that holds it.

**What the canvas shows and how it behaves**

8. Given a clip group, then the clip clips the **paths** of the content, not its pixels (Frage 527 A, 2026-12-05): the visible geometry (closed content cut like Intersection, open paths trimmed) is what is filled and stroked with the content's own stroke style, full width, caps and joins as usual, so the stroke also runs along the cut edge and reaches half a stroke width outside the clip; nested clips give the doubly clipped geometry. A picture, a gradient or pattern fill and a variable-width stroke keep the pixel clip of the canvas (no stroke is cut off or added there); a hole in the clip (compound path, `0016`) is a hole in what shows; the clip is read with the document's one fill rule (non-zero). Test: a 100 x 50 rectangle clipped by a circle of diameter 40 mm shows exactly the pixels of the circle that the rectangle covers, a ring clip shows a ring; a 100 mm square with a 4 mm stroke clipped by a 40 mm circle draws a stroke that reaches 2 mm outside and 2 mm inside the circle's edge along the whole cut.
9. Given the Select tool, then a clip group is one object: one click selects it, a click on the part of the content outside the clip hits nothing (the hidden part is not hit, not boxed and not marquee-selected), move, scale, rotate, skew, flip, typed values and the arrow keys move clip and content together and keep the relationship (`0019`, `0023` criterion 22). Its box, and so the alignment, snapping, fit-to-page and auto-layout (`0109`), is the box of the **visible region**, not of the hidden content.
10. Given Enter (or a double-click) on exactly one clip group, then it is entered like a group (`0023` criteria 15 to 21): the clip and the content are editable separately, the clip is drawn only as a marking-style line (`0046`, no fill and no stroke of its own: a filled clip on top would cover the content), the content outside it is drawn dimmed so the maker sees what is hidden, and the Node tool edits the clip's nodes while the visible region follows live. Escape leaves it. The dimmed outside is a view state and is not saved.
11. Given an entered clip group, then a new object (Pen, a shape tool, paste) becomes content on top; the clip is exactly one object and cannot be moved out of it by drag in the Objects panel. Deleting the clip makes the group an ordinary group (Proposal, the content stays where it is); deleting the last content object deletes the group (`0023` criterion 14) and so the clip.
12. Given the Objects panel (`0050`), then a clip group is a group row with a clip glyph and the default name "Clip group <id>" (as `0050` names groups; an own name is kept); the clip is the topmost child (the first row of the group in the panel, the last in the stored order, `read_nodes` lists the bottom first) with the clip glyph, in the marking-style colour; hiding the clip's eye does not reveal the content: a hidden clip stays in force (Proposal), hiding the group hides everything, and the opacity of the group applies to the visible region.
13. Given a clip group, then an object of the clip group that is locked stays locked, and a locked clip group cannot be released; Set clip on a locked object is refused as `0023` refuses a group of locked objects.
14. Given Delete, Duplicate and the Ctrl-copy move on a clip group, then the whole group is deleted or copied with new ids and the relationship intact (as for a group, `0023` criterion 13); a clip group inside a copied set that holds a clone and its original follows `0049` criterion 47.
15. Given a nested case, then a clip group may be the content of another Set clip, and the clip of a clip group may not be a clip group (criterion 3); the output of a nested clip is the intersection of both visible regions. Test: a rectangle clipped by a circle, that clipped group clipped by a smaller square: the result is the rectangle, the circle and the square all three at once.
16. Given a linked clone (`0049`), then a clone may be the content or the clip (its resolved outline is used) and is not changed by the clip, and its original is untouched; a clip group itself is not offered Linked clone (as a group, `0049` criterion 4); the clone's own style and matrix stay as they are.
17. Given Boolean operations (`0016`), Combine, Break apart, Split, Cut, Fracture, Flatten and Offset on a selection that holds a clip group, then they are refused as for a group: "<Operation> does not work on groups. Release the clip or Ungroup first. Nothing was changed." (`0023` criterion 28 with a changed hint, Proposal). The destructive way remains Intersection of the two objects before Set clip.

**What the outputs get**

18. Given a clip group in a **laser job** (`0029`), then every leaf of the content burns only inside the clip: the job builder reads the clip group by its visible region (a closed outline: the intersection of the content's own outline and the clip, at the kernel tolerance; an Engrave hatch fills the visible region; the stroke of a stroke burn (`0166`) is the stroke's area inside the clip). It does not add the clip's own outline. Test, using the geometry of `0016` Intersection as the oracle: for ten fixtures of content and clip (rectangle and circle, ring clip, star, compound content with holes, a clone, text content, a rotated clip group, nested clip groups), the Cut outline of the clip group equals the outline of the Intersection of the same two objects within 0.01 mm, and the Toolpath view shows no other geometry.
19. Given an **open path** as content, then the output holds the pieces of the line inside the clip as open paths, not a closed outline (Intersection closes open outlines, `0054`; clipping trims them). Test: a 100 mm line through a circle of diameter 40 mm gives one open piece 40 mm long within 0.01 mm; a zig-zag that enters the circle three times gives three pieces; an open path wholly outside gives nothing.
20. Given a clip group whose visible region is empty (the content lies outside the clip), then it draws nothing and the output holds nothing from it; the group stays in the document and the Objects panel. Set clip is not refused in this case (Proposal; the maker may move the clip next).
21. Given an **SVG export** (`0024`) of a clip group (Frage 525 B, narrowed by Frage 527 A), then content that has an outline (shapes, paths, text, criterion 8) is written as its clipped geometry in its own style, as ordinary paths with no `clip-path`, so the stroke follows the cut; a picture, a gradient or a pattern fill is written in its own place inside a group with a `clip-path` to a `<clipPath>` that holds the clip's outline (paths, the clip's own style is not written), with the group's name, so that Inkscape reopens it as a clip (slice 3 reads it back); the project keeps the live clip. This is the file export only: the laser job and every machine output keep real geometry (criterion 18). The export's info panel carries one line (a tooltip-level hint, no label on the surface): "Some laser and cutter programs ignore clip paths." Test: the file of a clipped shape holds no `clipPath` and one path of the clipped outline; the file of a clipped picture holds one `clipPath` and the picture is not intersected; a browser renders the same pixels as the canvas.
22. Given performance (thread CPU time, `curvyo-editor-wasm/tests/cpu_time/`; the architect confirms the limits; Proposal): Set clip of a 200-node clip over a 5,000-node content finishes within 200 ms, and the visible region of the same clip group for the output within 500 ms; moving a selected clip group of that size redraws within the budget of `0050` for a group of that size.

22a. **(Proposal)** Given a clip group selected (not entered), then a style edit (fill, stroke, opacity of the style area) reaches the content leaves only; the clip keeps its style (criterion 6); mixed values show "Mixed" as for a group.
22b. **(Proposal)** Given an entered clip group, then the content outside the clip is dimmed but live: it can be hovered, clicked, marquee-selected and edited; outside an entered clip group a press on the hidden part hits nothing (criterion 9).
22c. **(Proposal)** Given a clip group whose visible region is empty (criterion 20) and that is selected, then the clip is drawn in the marking style and the selection box is the clip's box, so the maker sees where it is; not selected, nothing is drawn.
22d. **(Proposal)** Given the Select tool with the canvas focused on desktop, then **Ctrl+7** (Cmd+7) is Set clip (once per press, gated like Ctrl+G, `0023` criterion 7; not in the browser build); Release clip has no own key: **Ctrl+Shift+G** (Ungroup, criterion 7) releases a clip group.

### Slice 2: pictures and shades

23. Given slice 2, then criterion 4's refusal is removed: an image (`0058`) and a shape or text object with a Gradient fill (`0124`) may be content, alone or inside a group, and the clip is any clip of criterion 3.
24. Given an image as content, then the canvas, the preview and the zoomed view show only the part of the picture inside the clip (the clip's anti-aliased edge at the zoom's resolution); the picture's pixels, its frame and its asset stay whole in the file and the working image of `0058` is not cropped, resampled or re-encoded; Release clip shows the whole picture again. Test: Set clip then Release clip leaves the asset bytes and the image object's registers unchanged.
25. Given a Gradient fill (`0124`) as content, then the shade is drawn inside the clip only and its handles are still shown when the shape is selected inside the entered clip group; the gradient is not re-fitted to the visible region.
26. Given a hole in the clip, then it is a hole for images and shades as for vectors (criterion 8).
27. Given an image in a clip group in a **laser Image operation** (`0123`), then only the dots whose centre lies inside the visible region are burned; the dot grid is the one the unclipped image would have (the same positions, same dither result inside), so a clip never shifts or re-dithers the picture. A gradient-filled leaf in a clip group is a raster item (`0123` criterion 23) with the same rule. Test (golden dot maps, `curvyo-laser-core/tests/fixtures/raster/`): a 16 x 16 ramp image clipped by a circle: the dots inside the circle equal those of the unclipped image at the same positions; none outside; the clipped runs fit in one row start and run lengths, no extra rows.
28. Given an image in a clip group in **Cut, Score, Cut-out, Engrave or Engrave + Outline** (`0123` Frage 271 A: an image is its frame rectangle there), then the output geometry is the frame rectangle intersected with the clip, as a closed region at the kernel tolerance (Engrave hatches it, Cut traces it). This is Frage 523 option A (answered). Test: a 100 x 50 image clipped by a circle of diameter 40 mm cuts as the intersection of that rectangle and that circle.
29. Given a clip group with an image in an operation, then the job gate (`0029`) warns nothing extra; given an image whose visible region is empty, then it burns nothing and is not counted as "outside the bed" (`0123` criterion 31 reads the visible region's box, not the frame).
30. Given an **SVG export** of a clip group with an image, then the picture is written as `<image>` inside a group with a `clip-path` to a `clipPath` of the clip (the only way to keep the pixels; `0024` image export), at the same placement as on the canvas; a vector inside the same clip group follows criterion 21 (the same `clipPath`).
31. Given the page pictures and thumbnails the app draws (there is no page PNG export), then they show a clip group as the canvas does: only the visible region, the rest as the background; the picture's own opacity applies.
32. Given an image or a shade clipped, then Set clip and Release clip on it are undone and redone as in criterion 1, and the images' own Select-bar group (`0058` criterion 34) shows for a selection that holds a clip group with an image only when the image itself is entered (the clip group shows the clip buttons).
33. Given Trace (`0094`, `0109`) on an image inside a clip group, then it traces the picture's visible region only (Proposal; it is the part the maker sees).
34. Given the performance of a clipped 16-megapixel image (thread CPU time; the architect confirms; Proposal): the canvas redraw of a clipped image adds at most 16 ms per frame to the unclipped image's, and the dots of a 200 x 200 mm clipped raster item at Interval 0.1 mm build within the budget of `0123` criterion 37 plus 10 %.
35. Given the file, then slice 2 takes a `format_version` bump (an older build would engrave the whole clipped picture): the next free number at merge (`specs/README.md`, format plan). The asset and the clip group are as in slice 1. Golden files: an image clip group (a PNG with alpha, a circle clip, a ring clip, a rotated image) as `.curvyo` fixtures with the expected dot map and the expected SVG.

### Slice 3: SVG clip paths

36. Given an SVG file (Open or Import, `0024`) with `clip-path="url(#id)"` on a group, a path, a primitive or an `<image>`, and a `<clipPath id>` whose children are shapes (`path`, `rect`, `circle`, `ellipse`, `polygon`, `polyline`-closed, `line` is ignored), then the element becomes a clip group (an element that is a `<g>` becomes the clip group itself, so an export and an import give the same structure, with no extra group inside): the content is the element as it imported before, the clip is the clipPath's children as one clip (a compound path when several, their union as the SVG says), at the placement the SVG gives. Test: each of the six cases in a fixture opens as a clip group whose visible region equals what a browser renders, within 0.01 mm.
37. Given `clipPathUnits="objectBoundingBox"`, `transform` on the `<clipPath>` or on its children, and the target's own transform, then they are all applied by their SVG rules (the clip is placed by matrices, no approximations, so there are no "transform tricks" to leave out).
38. Given `clip-rule` on the clipPath's children, then it is the fill rule of the clip shape (the rule of `0024` criterion 43, `clip-rule` was ignored; this criterion amends it).
39. Given a `<clipPath>` whose child is a `<text>`, a `<use>`, an unsupported element, a `clip-path` of its own (a clip of a clip), a missing id, a reference in another file, an empty clipPath, or a child with `display:none`, then the clip is **ignored without a message** and the object comes in unclipped (the rule of `0024` criterion 13; an empty clipPath clips everything in SVG, but that is shown as unclipped here and listed in the amendment). Test: a fixture with six such cases opens with six unclipped objects and the rest unchanged.
40. Given a `clip-path` on a layer group (Inkscape layers, `0050`), the `<svg>` root, or a `<symbol>` through `use`, then it is ignored (a layer cannot be a clip group; Proposal), and the same for `mask` and `filter` (still ignored, `0024` criterion 48).
41. Given a `clip-path` on an element inside a `<defs>`, `symbol`, `pattern`, `marker` or `mask`, then it follows the rule of that element (not drawn, so nothing is imported).
42. Given a linked clone of `0024` criterion 47(a), then a `use` of a clipped path stays a copy (the original's clip is part of the copy; a clone cannot be a clip group, criterion 16).
43. Given the golden files (`0024` criterion 74), then slice 3 updates `unsupported.svg` (its clip path now gives a clip group; mask and filter stay ignored), `images.svg` (the image in a clipped group becomes a clip group with the image; `0024` criterion 102's clause for `clip-path` on an image is replaced by criterion 36 here), and adds `clip_paths.svg` with the cases of criteria 36 to 41, Inkscape-made, plus their expected `.document.json`.
44. Given the amendment, then `0024` criteria 13 and 48 and its out-of-scope list lose the word "clip paths" as ignored, and its decision "CLIP A" of 2026-10-16 (clip paths are ignored) is replaced by this entry's Frage 524 A (answered 2026-11-30: slice 3 is part of the story). This is made in the slice-3 PR and recorded in `0024`'s status line.

## Out of scope

- Soft masks with transparency (luminosity masks) and gradient masks (a gradient is a fill, `0124`; a gradient as a mask is not a clip).
- A group as the clip.
- "Crop bitmap" as a destructive change of the source image.
- A clip with a feather or a stroke-aware clip.
- Clipping by Pattern fill or Tiling (`0069`, `0071`): they can reuse Set clip later and are not changed here.
- A destructive Intersect that keeps a bitmap (a bitmap stays whole, criterion 24).
- Output of the other machine families (`0159` cutting plotter, `0160` embroidery, `0161` CNC): each will read a clip group by its **visible region** (criterion 18), the same closed outlines and open pieces of the laser; this entry changes none of those specs and builds no machine output but the laser's and SVG's.
- A live link between an SVG's clip and the document after import (it is imported once).

## Open questions (customer; each has a default)

**Frage 522 (CLIP-KIND): How is a clip stored?** Proposal, decides the ADR (document model, `needs-customer`).
**Answered by the customer 2026-11-30: A.**
- A (default, recommended): a group whose first child is the clip (no new idea for the user; the Objects panel shows it as a group with a clip glyph). Groups, Enter, Delete, Duplicate, hit-testing, the box and the opacity already exist for groups and are reused.
- B: a clip reference on any node (more flexible; each node kind must handle it, and a clip would need its own place in the tree).
- Default was: A.

**Frage 523 (CLIP-OUTPUT): What does a clipped bitmap give to the machine?**
**Answered by the customer 2026-11-30: A.**
- A (default, recommended): in an Image operation only the dots inside the clip are burned (criterion 27); in every other operation kind the picture is, as now, its frame rectangle, and with a clip the frame rectangle intersected with the clip (criterion 28).
- B: in the other kinds the clip is ignored and the whole frame rectangle is used (the clip is for the picture only).
- C: the other kinds refuse a clipped picture ("Nothing to cut here").
- Default was: A.

**Frage 524 (CLIP-SVG): Import clips from SVG?** Revokes the customer's earlier "clip paths are ignored" (`0024`, CLIP A of 2026-10-16).
**Answered by the customer 2026-11-30: A** (slice 3 is in the story).
- A (recommended): yes, slice 3 (criteria 36 to 44; the importer keeps ignoring what it cannot place).
- B: no, keep ignoring; slice 3 is dropped.
- Default was: B until slice 3 is accepted (not used, answered A).

**Frage 525 (CLIP-EXPORT): How does an SVG export write a clipped vector?** A picture can only be written with a `clipPath` (criterion 30).
**Answered by the customer 2026-11-30: B** (an SVG file export writes `clip-path` and `clipPath` for vectors too; the laser and plotter job stays real geometry).
- A (default, recommended): real geometry (the sketch's criterion 21): every cutting and plotting tool, LightBurn and Cricut included, reads it right; the clip is not recoverable from the file.
- B: a `clip-path` plus a `clipPath` for vectors too: Inkscape reopens it as a clip, but many laser and cutter tools ignore a `clipPath` and would cut the whole content.
- Default was: A.

**Frage 527 (CLIP-STROKE): Is the stroke of clipped content cut at the clip's edge?**
**Answered by the customer 2026-12-05: A** (a clip group clips the paths, then the stroke is drawn normally around the clipped result).
- A (recommended): clip the geometry, then stroke it: the stroke runs along the cut and reaches half a stroke width outside the clip; canvas, SVG export and the laser job show the same shape.
- B (was criterion 8): cut the pixels, so the stroke is cut off at the clip's edge; the SVG `clip-path` and the canvas stencil already do this, the laser job did not.
- Default was: B.

**Frage 526 (CLIP-TEXT): Letters as the clip ("a photo in the shape of a word")?**
**Answered by the customer 2026-11-30: B** (text object as the clip in slice 1, criteria 3 and 3a to 3e).
- A (default, recommended): not now; the maker runs Object to path on the text first (`0074`) and then Set clip works (a group is refused as the clip, criterion 3; Combine the letters first).
- B: slice 1 accepts a text object as the clip, with live text (the glyph outlines are the clip; editing the text moves the visible region).
- C: a later slice 4 after slices 1 to 3.
- Default was: A (not used, answered B).

## UX notes

(filled in by ux-engineer before Ready; they decide the glyphs, the dimmed-outside look when entered, the Objects panel row and whether Set clip is also a context menu entry.)

## Links

Requirements: R-EDIT-043
Depends on: `0023-groups`, `0016-boolean-operations`, `0058-bitmap-import` (slice 2), `0124-gradient-fill` (slice 2), `0123-raster-engraving` (slice 2), `0029-laser-job-preview-and-output` (criterion 18)
Related: `0024-svg-import-export` (criteria 13, 43, 48, 102; amended by slice 3), `0037-fracture-and-flatten`, `0046-document-shapes` (marking style), `0049-linked-clone`, `0050-layers-and-objects-panel`, `0074-text-objects`, `0109-page-autolayout` (a clip group is one object), `0166-stroke-burn`, `0159`, `0160`, `0161` (read a clip group by its visible region, not changed here)
ADRs: a note on the node kind in `adrs.md` when this becomes Ready (document model, `needs-customer`; `format_version` bump from the then-current version, 75 on main on 2026-11-30)
PR: -

## Amended 2026-11-30 (product owner)

What the sketch of 2026-10-17 said that was no longer true or was missing:
- "No gradients in the model" and "no text before text exists": both exist now (`0124`, `0074`). Gradients are content in slice 2, text is content in slice 1 (as outline) and, by Frage 526 B, also the clip.
- Criterion 9 of the sketch ("a clip on a linked clone belongs to the clone"): a clone is a leaf and may be content or the clip, but a clip group itself is a group and has no linked clone (`0049` criterion 4); reworded (criterion 16).
- Criterion 10 ("Fracture and Flatten treat a clipped object like a group"): `0023` criterion 28 refuses groups; the clip group is refused the same way (criterion 17).
- "Applied as a boolean intersection": an open path would be closed (`0054`); clipping trims it instead (criterion 19).
- SVG export of a clipped picture cannot be real geometry (criterion 30); the question moved into Frage 525 (answered B: vectors too use a `clipPath` in the file export).
- CLIP-OUTPUT is now decided against the built `0123` (an image is its frame rectangle in every kind but Image).
- Slicing and numbering of criteria are new; the three original questions are Fragen 522, 523 and 524 (CLIP-KIND, CLIP-OUTPUT, CLIP-SVG); 525 and 526 are new.
