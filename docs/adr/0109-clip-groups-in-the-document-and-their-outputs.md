# ADR 0109: Clip groups in the document and their outputs

**Status:** §1 **Accepted by the customer 2026-11-30** (Frage 522 CLIP-KIND A; document model,
file format, `needs-customer` answered). §2 to §10 Proposed 2026-11-30 (architect), items marked
**(Proposal)** vetoable at the demo; they follow the customer's answers of the same day to Fragen
523 A (CLIP-OUTPUT), 524 A (CLIP-SVG, slice 3 in scope), 525 B (CLIP-EXPORT: `clipPath` for
vectors too) and 526 B (CLIP-TEXT: a live text as the clip, slice 1). Amended 2026-12-05 to 527 A (CLIP-STROKE: the
clip cuts paths, the stroke is drawn around the clipped geometry; §4 and §8). Amended 2026-11-30
(architect, second pass): §2 one bump for the one PR of all three slices, §5 how the visible box
is computed, cached and reached, §10 the box budgets. Asked by
`specs/0067-clipping` (three slices). Builds on ADR 0002 §5 (the tree, sibling order is z-order),
ADR 0003 §3 (the boolean kernel), ADR 0009 and ADR 0015 §4 (merge residue), ADR 0020 (text engine,
no measured layout in the file), ADR 0030 (a group that carries a register), ADR 0045 (clones of
groups) and ADR 0064 §1 and 0068 §2 (job input, dot grid). No new crate, dependency or trait.

**In plain words (for the customer).** A clip is an ordinary group with one extra note: "this
child is the clip". Everything a group already does (select, move, enter, copy, delete, undo,
Objects panel) keeps working. The clip may be a closed shape or a live text. The canvas hides
what lies outside the clip with the graphics card, so moving a clip group costs nothing extra.
Every machine output cuts the content to the clip with the Intersection engine at 0.01 mm and
keeps open lines open; the SVG file keeps the clip as a clip path. A clipped picture keeps all its
pixels and its dot grid; only the dots outside the clip are left out.

## Context

Clipping must be live (spec criteria 2, 5, 10), work for vectors, pictures, shades and text
clips, survive concurrent editing and copying, and reach every output exactly. Today a group is a
tree node with `group: true`, no style and no transform; its children are its members in z-order
(`curvyo-document-core::group_tree`). A tiling (ADR 0030) and a layer (`0050`) are groups plus a
register. There is one fill rule, nonzero (`0016` criterion 4, `0024` EVENODD A). A text's glyph
outlines are never stored: the session lays the text out through `curvyo-text-core` and attaches
the result to `TextSnapshot::outline` (ADR 0020 §1).

Options for §1 (Frage 522):

- **A. A group whose `clip` register names its clip child (chosen by the customer).** Reuses the
  group node with every walk, write, copy and history path. The clip is identified by id, not by
  position: a concurrent reorder (Loro fractional index) can change which child is first, and a
  position rule would then silently make another shape the clip and change a cut.
- **A', the clip is the first child by position.** Rejected for that merge reason.
- **A'', a marker `clip: true` on the clip leaf.** A merge or a paste that lands a marked leaf in
  another group would turn that group into a clip group. Rejected.
- **B. A clip reference on any node.** Every node kind would handle it and the clip shape would
  need a place outside the drawn tree. Rejected by the customer's answer A.
- **C. A new container kind beside the group.** Every group walk would need a second branch.

Options for the canvas (§4): a GPU stencil pass (chosen) versus cutting the tessellation with the
kernel on every change (too slow while dragging or typing in a text clip, impossible for image
quads), versus a mask texture per clip group (memory, resolution-bound edges).

## Decision

1. **Stored shape (customer, Frage 522 A; format, protect this).** A clip group is a group
   (`group: true`) whose meta map also holds `clip: "<peer>:<counter>"`, the id of one of its
   direct children, the clip: a path, compound path, primitive, linked clone of one, or a text
   object (Frage 526 B; a text on path and a text clone of `0080` included). The writers keep the
   clip as the topmost child. No other register; the name "Clip group" is derived, not written.
   Damage, refused at open: `clip` on a node that is not a group, or a value that is not an id
   string. Tolerated merge residue, read as a plain group and stripped by the next write to that
   group: the named node is not a direct child, is a group, image, dimension or other kind without
   a fill area, or the group is a layer. A clip that lost its area after a merge or an edit (an
   opened path keeps its straight closing line, `0054` criterion 21; an empty text, spaces only, a
   single-line face) clips everything away: an empty visible region, never an unclipped one
   (criteria 3c, 20). Copy paths (duplicate, clipboard, library and fragment insert, tiling
   copies) remap the id with the id map they already keep for `clone_link` and text sources.
   Object to path on a text that is a clip (`0074` criterion 22 makes a group of glyph paths,
   which cannot be a clip) writes **one compound path** of all its glyph outlines instead, at the
   text's place with its style, as a new node; in the same commit the parent's `clip` register is
   rewritten to the new id (one undo step, "Object to path"). Enforced in
   `curvyo-document-core::text_paths` (the conversion reads whether the text is its parent's
   clip), so every caller gets it; the visible region is unchanged (criterion 3a). A merge that
   still names the deleted text is residue (plain group), as above.
2. **`format_version` (amended 2026-11-30: one PR, one bump).** The customer ships all three
   slices in one PR (decision of 2026-11-30), so no build of slice 1 alone ever writes a file from
   main: slices 1 and 2 share **one** bump, text clips, clipped pictures and clipped shades
   included (an older build would draw, cut and burn the whole content). Slice 3 writes only the
   slice-1 register and takes none. The number is the next free one at the rebase onto main:
   **101** (rebased 2026-12-05; main's machine families took 76 to 100, the dev
   builds of this branch wrote 87 and 96 before the rebases). The goldens
   carry the number taken (`clip_group_v101.curvyo` with a shape clip, a text clip, a nesting and a
   clipped picture; `clip_group_damaged_v101.curvyo`), and the `CURRENT_FORMAT_VERSION` paragraph
   names both slices. The earlier text (two numbers, one per slice PR) is superseded.
3. **The clip region.** The nonzero fill area of the clip's resolved outlines: a shape's outline,
   a clone's resolved outline (`0049`), a text's `TextSnapshot::outline.glyphs` (the compound path
   of every glyph, counters as holes, criterion 3d). Nested clip groups intersect their regions
   (criterion 15). The clip leaf is never drawn as artwork and never an output leaf; its hidden
   flag does not lift the clip. `curvyo-document-core` reads give each leaf its clip chain (the
   clip leaves of its enclosing clip groups, innermost first); the clone-picture read (ADR 0045)
   carries the chain through clones of groups, so content placed on a laser page (`0100`) and
   tiling instances are clipped as on their drawing page. A text clip that is not laid out yet
   clips everything away until it is; the session lays out every text clip before it builds a
   job, as it already does for text content; a missing face lays out in the `0074` fallback.
4. **Canvas: clipped geometry for vectors, GPU stencil for the rest (amended 2026-12-05, Frage
   527 A).** A leaf with an outline (path, shape, clone, laid-out text) with a plain fill and a
   uniform stroke is drawn as its visible geometry: the session replaces it, for the frame, by a
   path of the pieces `curvyo-ui-core::clip_visible` already holds for the box (closed content cut
   like Intersection, open paths trimmed; a live drag maps them by the affine fit) in the leaf's
   own style, and `ClipPlan::unclip` takes it out of its clip spans. Its stroke is full width,
   follows the cut and reaches half a stroke width outside the clip; nested clips give the doubly
   clipped pieces. No kernel runs per frame: the pieces are the cached ones of §5. For the rest
   (a picture, a gradient or pattern fill, a variable-width stroke, and the content of a clip group
   that is entered, whose clip changes every frame of a Node drag) `curvyo-render-core` emits, per
   clip group, the clip's fill tessellation (lyon, nonzero; for a text the glyph compound path it
   already tessellates) as a clip span around its content's artwork layers, with its nesting depth.
   `curvyo-editor-wasm` draws the span into the stencil buffer (increment), draws the content
   (triangles, image quads, gradient spans) with stencil test equal to the depth, then decrements.
   The depth format changes from `Depth32Float` to `Depth24PlusStencil8` (core in WebGPU and
   WebGL2); with MSAA the clip edge is anti-aliased (criterion 24). No kernel per frame or per
   keystroke; render-core keeps its single dependency on document-core (ADR 0011 §3). Thumbnails
   and page pictures use the same renderer. The stencil cuts the pixels, strokes included, only
   in those cases.
5. **Hit-testing and box (`curvyo-ui-core`; box design amended 2026-11-30).** A content leaf is
   hit only where the point is also inside every clip of its chain (winding test on the flattened
   clip or glyph outlines, no kernel); the lasso tests each of its line samples the same way
   (`ClipMask::shows`). A clip group that is not entered counts by the box of its visible region
   (criterion 9) in: the selection box, its handles and typed values, the group drag's start box,
   the move drag's box that snaps, align, distribute and grid arrange, Fit page, snapping's box
   targets, page ownership by centre (`0109`) and the marquee. The leaves of an entered clip group
   count by their own boxes (criterion 10).
   - **Only the box changes, never the objects.** Every consumer keeps reading and writing the
     real snapshots; a scale, rotate, skew, flip or typed size maps the whole real content, hidden
     part included, by the affine taken from the visible box, so nothing is cut. Rejected:
     stand-in snapshots of the visible pieces, because the Select tool clones its drag's start
     snapshots from the same list it boxes, so a stand-in would be written back (destructive).
     Rejected: the intersection of the content's box and the clip's box (no kernel), because it
     is wrong for any curved clip (a circle cutting a rectangle).
   - **Computed in** a new module `curvyo-ui-core::clip_visible` (the visible box of each leaf of
     one clip group). `GroupVisible::new(clip, members)` holds the inputs as read (each member
     leaf with its clip chain from its innermost clip group up to this group, text glyphs
     attached) and computes on first demand, once (`OnceLock`), a `LeafBox` per member with
     `clip::visible_pieces` and `pieces_box` at geometry-core's `CLIP_TOLERANCE` (0.01 mm):
     `LeafBox::Box(min, max)`, or `LeafBox::Hidden` for a clip leaf and for a leaf with no visible
     part. When no member is visible, the group's clip leaf counts by its own box (criterion 22c).
   - **Cached and invalidated** by the session (`session/clips.rs`: `HashMap<NodeId,
     Arc<GroupVisible>>`, refreshed with each new document read, groups no longer read dropped)
     through `GroupVisible::reuse(old: &Arc<Self>, next: Self) -> Arc<Self>`: `old` when every
     input outline is unchanged (a style or name edit); `next` with `old`'s boxes moved when every
     input outline moved by one translation within 0.01 mm and `old` was computed (move, arrow
     keys, typed X and Y, align, a page carrying its objects); else `next`, uncomputed. A rotate,
     scale, skew or flip of the whole group recomputes on the next demand (§10's 500 ms). A text
     clip's layout change shows in its glyph outlines, so no layout key is needed, and
     document-core gets no subtree revision. Nothing runs before a consumer asks; typing in an
     entered text clip asks nothing, so it never runs the kernel.
   - **Reached through `ClipMask`** (already built per context and held by `Units`):
     `add_group(clip, members, visible: Arc<GroupVisible>)` and
     `counted_box(&self, leaf: &ObjectSnapshot, own: impl FnOnce(&ObjectSnapshot) ->
     Option<(Point, Point)>) -> Option<LeafBox>`: the entry of the outermost clip group not
     entered at the context, else `own(leaf)` (today's artwork-aware box; `None` keeps its "artwork
     not ready" meaning). A `Hidden` leaf stays in its unit (it moves, aligns and goes with its
     page) but adds nothing to the box. API changes: `GroupSelection::from_objects_with_artwork`,
     `SelectTool::group_of_with_artwork` and the group-handle queries, `unit_boxes_with_artwork`,
     `SnapTargets::gather_pages_with_artwork` and `page_contents_with_artwork` gain
     `clips: &ClipMask` (their plain variants pass an empty mask); `Units::clip_mask()` is added;
     marquee and lasso already take `Units`. No trait, no generic; boxes stay the document's mm
     `Point` pairs as everywhere in ui-core.
   - Snapping to nodes is unchanged: anchors of hidden content stay node targets **(Proposal)**.
6. **Output geometry (`curvyo-geometry-core`, one new module `clip_region`).** On the boolean
   kernel at 0.01 mm (`0016`): the clip area (intersection of the chain); a closed content cut by
   it is the Intersection of the content's region and the area (criterion 18's oracle), an empty
   result an empty list, not an error; an open content is trimmed by `i_overlay`'s string clip,
   already used by `weld`, into open pieces (criterion 19); a stroke-burn area (`0166`) and an
   image frame rectangle (criterion 28, Frage 523 A) are closed contents. Results are polylines in
   the kernel's canonical form.
7. **Laser job (`curvyo-laser-core`).** `LeafInput` gains the leaf's clip area in page mm (`None`
   when unclipped), computed by the session with §6; the job builder applies §6 per leaf in every
   block kind (Cut, Score, Cut-out items, Engrave hatch, Burns). An Image block keeps the raster
   item's own scan frame and dot grid: the grid is built from the unclipped frame or outline, tone
   and dither run over the whole grid, then each row's stretches are intersected with the clip
   area's spans on the same scan line (criterion 27). Rows left empty are dropped; row index `k`
   and column positions stay, so the Bayer phase and the diffusion inside are identical. The bed
   check reads the visible region's box (criterion 29). Every machine output keeps real geometry,
   whatever the SVG export writes (Frage 525 B).
8. **SVG export (Frage 525 B, narrowed by Frage 527 A).** `curvyo-ui-core::svg_export` writes
   content that has an outline (the same set as §4) as its clipped geometry: one `<path>` per leaf
   in its own style from the visible pieces of the leaf inside every enclosing clip group, no
   `clip-path`, so the stroke follows the cut. A leaf that needs the pixel clip (a picture, a
   gradient or pattern fill, a variable-width stroke) keeps the form of slice 2: its group has the
   group's name and `clip-path="url(#clip-<peer>-<counter>)"` with one `<clipPath
   id="clip-<peer>-<counter>">` in `<defs>` with `clipPathUnits="userSpaceOnUse"` holding the
   clip's outline as one `<path>` in absolute document mm, no style (criterion 21), `clip-rule`
   omitted (nonzero). In a clip group that holds both, the geometry is written outside the
   clipped runs, in z-order, so the `clip-path` never cuts it again. A text clip is written as
   its glyph outlines, never a `<text>` (criterion 3e); a clipped text leaf is written as its
   glyph outlines too. A nested clip group is a nested `<g clip-path>` when it holds a picture.
   `curvyo-svg-core`'s writer gains the `clipPath` element and the attribute. The info panel's
   hint is the UX notes' concern.
9. **SVG import (slice 3, Frage 524 A).** `curvyo-svg-core`'s reader resolves `clip-path` to the
   clipPath's child outlines with every transform and `objectBoundingBox` applied exactly;
   `curvyo-ui-core`'s importer writes them as one compound path, each child rewound to positive and
   an even-odd `clip-rule` handled as EVENODD A (overlapping children give their union, curves
   kept, no kernel), then the same write as Set clip. A `<g>` with `clip-path` becomes the clip
   group itself with its children as content (no extra group inside), so §8's export reads back as
   the same structure, the clip as a path (a text clip comes back as its outlines). A `<text>` in a
   `clipPath` stays ignored (criterion 39). It amends `0024` CLIP A; no new ADR 0018 limit (a
   clipPath's own `clip-path` is not followed, so there is no recursion).
10. **Performance budgets (thread CPU time, `curvyo-editor-wasm/tests/clip_cpu_time.rs` on the
    existing `cpu_time` helper).** Set clip of a 200-node clip over 5,000-node content, command
    plus draw list: 200 ms. §6 visible region of the same group: 500 ms (`0016` does 1,000 x 1,000
    nodes in 100 ms). A 40-character text clip in a bold face over the same content: visible
    region 500 ms; one keystroke in the entered text clip, layout plus draw list: within `0074`'s
    typing budget plus 5 ms. Draw-list build of a clipped 16-megapixel image: at most 16 ms more
    than unclipped (GPU time not measured). Dots of a 200 x 200 mm clipped raster item at Interval
    0.1 mm: `0123` criterion 37 plus 10 %. Box (§5, amended 2026-11-30): the first selection
    box of that group after Set clip or a rotate, within the visible region's 500 ms; an arrow-key
    nudge of it, command plus the next frame's box, within `0050`'s move budget for a group of
    that size (translation reuse, no kernel). All under 10 s, so in the normal run.

## Consequences

- Every group walk, copy and history path works unchanged; the new code is the register codec,
  two commands, the chain read, one kernel module, the stencil pass, the job's per-leaf clip and
  the SVG `clipPath` writer and reader.
- Storing an id costs a remap in every copy path; it reuses the clone id map, and a missed path
  degrades to a plain group (residue), never to a wrong clip.
- A text clip makes output depend on the faces present: a project opened where the face is
  missing cuts the fallback face's glyphs, as text content already does (`0074` criterion 29).
- Laser and cutter programs that ignore `clipPath` (LightBurn, Cricut and others) cut the whole
  picture of an exported SVG (Frage 525 B); vectors are written as geometry since Frage 527 A, so
  they are unaffected, as are Curvyo's own jobs. The file no longer holds the live clip of a vector;
  the project does.
- A vector in an entered clip group is still cut by the stencil (strokes included) while it is
  entered, a view state; it is drawn as geometry again when the group is left.
- Hit-testing and the box (§5) read the path, not the stroke: the half stroke width outside the
  clip is drawn but does not hit, and the box is the geometry's, as for every object.
- A clipped picture is dithered over its whole frame, so a small clip on a large picture costs the
  unclipped time; this is what keeps the dot grid identical.
- Output geometry becomes polylines at 0.01 mm, as Intersection results already are.
- The visible box costs one kernel run per clip group after an edit that is not a translation,
  paid when a box is first needed, and one `clip: &ClipMask` parameter on five box-reading
  functions of ui-core; a box consumer that forgets it shows the whole content's box, never cuts
  content.
- The machine families of ADR 0097 read the same clip area through their own job inputs when they
  take clips; nothing is built for them here.
