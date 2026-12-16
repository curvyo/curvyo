# ADRs for the Add page plus and the image drag on a laser page

Status: Proposed (architect, 2026-12-16). No new ADR: both items are feature-local notes under
existing ADRs. No `format_version` change and no new feature entry
([ADR dqvc](../../docs/adr/dqvc-project-file-features-instead-of-a-version-per-change.md)): the
plus and the picker store nothing (criterion 16), and the drag fix changes only what a frame
draws. No new crate, no new dependency. Decisions marked **(Proposal)** are the architect's and
vetoable at the demo.

- [ADR 0051](../../docs/adr/0051-page-auto-layout-and-ownership-by-centre.md) §7: the Add page
  rule; the plus reads the same function, so the plus and Add page cannot disagree.
- [ADR 0042](../../docs/adr/0042-page-kinds.md): the kinds the picker offers; the plus adds through
  the existing `add_page_of_kind`, no second creation path.
- [ADR 0024](../../docs/adr/0024-spatial-pages.md): page frames in screen space; the plus is page
  chrome in the `PageFrames` overlay, not wgpu drawing and not a document object.
- [ADR 0068](../../docs/adr/0068-raster-dot-values-and-dithering.md),
  [ADR 0069](../../docs/adr/0069-raster-rows-output-and-settings.md): the dot pictures of the
  Operations look; their dots sit on the page's raster rows, so they are remade after a move, not
  during it.
- [ADR 0073](../../docs/adr/0073-image-adjustment-pipeline-and-presets.md) §7 and
  [ADR 0074](../../docs/adr/0074-halftone-dots-and-line-screen-dither-modes.md) §2: the adjusted
  look is cached by content; the screen is anchored at the item but dot centres are in page µm, so
  the look is not guaranteed translation-invariant (hence decision 6).

## Feature-local decisions

### The plus (criteria 1 to 20)

1. 2026-12-16: **The slot is computed in document-core by the existing free function.**
   `add_page_origin(pages, size)` (`curvyo-document-core/src/pages.rs`) becomes `pub` and is
   re-exported from the crate root next to `Page`. Not a `Document::add_page_slot()` method: that
   would read the committed pages, while the frames are drawn from `document_preview()` or
   `shown_pages()` (history preview, page drag); the session passes the same list `pages_json`
   draws. New public API in a `*-core` crate: architect review at the PR.
2. 2026-12-16: **The size is the last page's in that list** (spec "Add page slot"). For a kind of
   another size the page lands at `add_page_origin` for its own size (criterion 11); nothing new.
3. 2026-12-16: **wasm API: one new getter `add_page_slot_json() -> String`** in
   `curvyo-editor-wasm/src/wasm_pages.rs`, thin over a session method in
   `session/pages_json.rs`. It returns
   `{"x","y","width","height","screenX","screenY","screenWidth","screenHeight"}` (mm and screen
   px, the same names and scale arithmetic as a `pages_json` row), or `null` when there is no page
   or the view is read-only (criterion 17). Not a field inside `pages_json`: that would turn its
   array into an object and break every `readPages` caller (App, Canvas, PenApp, perfProbe).
   `PageFrames` reads both in the same tick, so pan and zoom move them together.
4. 2026-12-16: **The pixel rules stay in the frontend**: `min(40 px, shorter side)` (48 coarse),
   hidden under 24 px, hidden outside the view and during a canvas drag (UX notes §1.1, §2), as the
   page label's 24 px rule lives there. The core returns geometry only.
5. 2026-12-16: **Criterion 20: the slot is memoised on the session by document version** (and the
   page-drag or history-preview state that changes the list); the per-frame cost is the
   mm-to-screen arithmetic.

### The image drag on a laser page (criteria 21 to 28)

Cause confirmed by reading (not by running): the Select drag's moved objects reach
`operation_looked_parts` through `DragSwap` (`session/drag_swap.rs`), but the dots come from
`preview_pictures` (`session/output/raster_view.rs`), built from the committed page input and
keyed on `document.version()`, which a drag does not change.

6. 2026-12-16: **The cached dot pictures are moved at draw time, not remade.** `PreviewKey` stays
   as it is. While a Select drag is in flight, `draw.rs` builds, right after `frame_swap`, a map
   node id to delta `moved placement ∘ committed placement⁻¹` for the moved images and picture
   clones (committed from `render`, moved from the swap) and passes it to
   `operation_looked_parts`; there each `RasterPicture.placement` of a mapped node is composed with
   its delta before `object()`. Per move: one affine compose per picture, no plan, no sweep, no
   texture (criteria 23, 28). The `#[cfg(test)]` caller `operation_looked_artwork` and every export
   path pass an empty map, so outputs stay byte-identical (criterion 15). A full affine, not a
   translation, so a resize or rotate drag through the same `LiveEdit` stretches or turns the
   cached dots for free (UX §1.4): **for the lead**, it then follows UX §6 without extra work.
7. 2026-12-16: **Ctrl copy drag: the originals' dots stay and translated duplicates are appended.**
   `DragSwap` copies keep the original's id, so in copy mode the map adds pictures instead of moving
   them (design-system row "Drag ghost": originals stay, copies at the pointer).
8. 2026-12-16: **The adjusted look keeps its pre-drag key during the drag.** `look_key`
   (`session/image_adjust/look.rs`) keys on the corners, and ADR 0074 puts dot centres in page µm,
   so a translation-free key would be wrong for a sub-interval move. While a Select drag is in
   flight, the key of a moved image is taken from its committed snapshot and the held texture is
   drawn at the moved corners (no new look queued per move, criterion 23). After the release the
   key is the new corners; the moved texture stays shown until the new look is ready, then swaps in
   one frame (criterion 22, UX §6). Escape restores the committed snapshot, whose key is still
   held: nothing is remade (criterion 27).
9. 2026-12-16: **For the implementer, check before the plan:** that `RasterPicture.node` equals the
   ids the swap carries for group members and picture clones (criterion 24; a clone's leaves share
   the clone's node), and that `frame_images` (`session/image_cache.rs`) picks the texture by asset
   so a moved snapshot finds it.
10. 2026-12-16: **For the PO and the tester (criterion 21):** a dot picture's placement is the
    extent of its raster rows, not the image frame, so "content corners equal frame corners" is
    tested as "content and frame moved by the same offset from their pre-drag places (0.01 mm)".
    Wording left to the PO; the test pins the offset form.
