# ADRs for CNC stock on the canvas

Architect, 2026-12-13, for slice 1 (criteria 1 to 11). Slice 2 (camera) waits for `0120` (Frage 21
default A) and gets its own note then. Everything here is a **(Proposal)** unless it quotes an ADR,
a criterion or a customer answer (Fragen 19 A and 20 A, defaults applied 2026-12-12).

## ADRs this feature depends on

- [ADR dqvc](../../docs/adr/dqvc-project-file-features-instead-of-a-version-per-change.md): the
  format stays at 110; the new content is a registry feature, not a bump (ST3, ST4).
- [ADR 0042](../../docs/adr/0042-page-kinds.md) §4 (b), ADR 0024 §1: an output page's own items
  are the drawing-tree objects inside its frame; the stock is one of them (ST1).
- [ADR 0046](../../docs/adr/0046-laser-operations-record.md) §2, §7: membership keys and the
  nearest rule decide what is cut; an item no key reaches is not cut (ST2).
- `specs/0161-cnc-output/adrs.md` CN44 (height map), CN48 (stock): CN48's register is replaced;
  its checks stay and read the outline (ST6).

No new ADR, crate or dependency.

## Decisions

**ST1. The stock is a page register that names an object.** One atomic process register on the CNC
page's manufacturing, `x.curvyo.cnc.stock_object` = `{ node, thickness_mm?, into_bed_mm? }`
(`node` in the `encode_node` text form; the two values written only when not their default, 10 and
0.3 mm, `docs/guides/format-features.md` rule 3). Opaque in document-core, read by
`curvyo-cnc-core/src/stock.rs`.
- **Why not a mark on the object's meta:** a meta mark travels with copy, paste, duplicate and
  cross-page moves, and two peers converting at once leave two marked objects; that needs a
  winner rule and a sweep. The register makes "one per page" (Frage 20 A) structural: one key,
  last writer wins, a copy is a plain object.
- **Why not in `Style`:** thickness is CNC data; document-core's style schema stays free of
  process fields, as every `x.curvyo.*` key is. The Style properties panel only *shows* the two
  fields for a selected stock (UX notes).
- **Reads as no stock** (no notice): the node is not live (deleted; undo restores it), or it is
  not an own item of this page (moved off the frame; moving it back makes it the stock again).
- **Damage** (warn check, nothing rewritten on read): a node no longer closed (an older build
  opened a subpath) reads as no stock with "The stock is not a closed shape."; a thickness outside 0.1 mm
  to the Z travel reads as 10 mm, Into the bed outside 0 to 2 mm as 0.3 mm, each with a notice.

**ST2. Convert and Release** (criteria 1 to 3, 8), document commands with session wrappers.
- **Offered** for exactly one own path or shape whose every subpath is closed (holes: later, compound paths are hidden for now (spec criterion 1); a
  frame board), on a CNC page. Not for clones, clone members, placed pages, text, images, groups.
- **Convert to stock**, one step: writes the register (a previous stock becomes a plain object
  where it is), removes the node's own membership keys, and moves the node to the **back of its
  layer, out of any group**, keeping its global place (the older-build guard of ST3: no group key
  reaches it). Whatever its tree place, the page draws the board **first** and hit-tests it
  **last**, so it lies under the items of every layer; a hidden or locked layer hides or locks it.
- **Release stock**, one step: removes the register; the object stays where it is, a plain item
  in no operation (undo of the Convert, not Release, restores its membership).
- **Guard:** the newer build never cuts the stock node, whatever membership a merge or an older
  build gave it; such keys are ignored on read and never written.

**ST3. Feature `cnc.stock_object`, v 1, level `optional`.** `used` (in document-core's `REGISTRY`,
which cannot read cnc-core): some manufacturing holds the key `x.curvyo.cnc.stock_object`. No
fingerprint (dqvc decision 10) is needed: the register depends on the object by intent (the object
*is* the stock), and the not-closed read of ST1 is the guard. An older build that does not know it sees a plain closed shape that no operation names,
so it cuts nothing different, and it shows the page as "Stock off", which never changes G-code
(criterion 129); editing the object there moves or reshapes the stock, which is what the object
means. So `optional` is true (dqvc decision 4, lowest true level). Golden
`curvyo-editor-wasm/tests/fixtures/cnc_stock_object_v1.curvyo` (a page with a converted rotated
rectangle, Thickness 18) and `cnc_stock_object_damaged_v1.curvyo` (Thickness 0, a dangling node);
the older-reading test removes the register and opens it with no stock and nothing cut.

**ST4. Migration of the old `x.curvyo.cnc.stock` register, no version bump** (criterion 10).
- **When:** at open, on a CNC page that holds the old register and **no** `stock_object`. With
  both (an older build switched Stock on again), the object wins and the old register is left
  alone.
- **What:** one commit with the reserved label `migrate_format`, outside the undo history (as
  `migrate_page_kinds`, ADR 0042): a rectangle shape at the old X, Y, Width, Length (work mm
  through the page's origin corner, as the board is placed today), at the back of the bottom
  layer; the register `stock_object` with its Thickness and Into the bed; the old key removed.
- **Where:** `curvyo-cnc-core/src/stock_legacy.rs` turns the old value into the rectangle and the
  values (it keeps today's `Stock::read`, damage rule included); `curvyo-editor-wasm` runs it after
  open, through a document-core method that writes a `migrate_format` commit.
- **Lifetime:** until the release cut (dqvc decision 8): no build writes the old key after this PR,
  so every file holding it is a preview file and the migration goes with `migrate_page_kinds`.
  The registry has no `retired` field, so nothing marks the old key; this note is the record.
- **Risk, accepted:** two synced devices that open one old file each add a rectangle; the register
  names one, the other stays a plain rectangle in no operation (shown, not cut; the maker deletes it).
- **Goldens:** `cnc_page_v100.curvyo` and its damaged variant stay, as the migration's input.

**ST5. Undo steps.** "Convert to stock" (`convert_to_stock`), "Release stock" (`release_stock`),
"Edit thickness" (`edit_stock_thickness`), "Edit into the bed" (`edit_stock_into_bed`), each one
step, in `curvyo-ui-core/src/history_names.rs` and `step_scope.rs`. Move, scale, rotate, node edit
and delete of the stock are the tools' own steps. The migration is no step. The old labels
`cnc_stock` and `edit_cnc_stock` keep their display names (stored histories carry them).

**ST6. The checks of `0161` against the outline** (criteria 125 to 131), in `curvyo-cnc-core`.
- **Outline:** the node's subpaths in work mm, flattened by geometry-core at 0.01 mm, with its fill
  rule; computed once per document version. Rotated, scaled and free outlines are the same case.
- **126 Depth limit:** Thickness plus Into the bed, unchanged.
- **127 Outside the stock:** a cutting move is outside when its tool disc, swept along the move,
  leaves the region: the move crosses the boundary or comes closer to it than the tool radius
  minus `EDGE_TOLERANCE_MM`, or its start lies outside. Outline edges sit in a uniform grid so a
  move tests only the edges near it.
- **128 Height map:** `Grid::with_stock` takes the region: a cell holds material when its centre is
  inside (a scanline over cell centres per row); the rest of CN44 is unchanged.
- **125 Board and label:** the board look of `0102` fills the outline under the items in place of
  the node's own style; the label sits at the **outline vertex nearest the outline's bounding-box
  front-left corner** (one rule in `stock.rs`, also used by `aavx`).
- **131 Budget:** confirmed: a Thickness edit or a stock move re-checks 1,000 Profile items within
  50 ms (thread CPU time).

**ST7. Delete in the same PR** (with the spec's Removed list): `StockBlock`, `editCncStock`,
`CncStock` and their view code in `MachinesTab.tsx` and `machinesView.ts`; the wasm bindings
`set_cnc_stock`, `edit_cnc_stock` and the Machine block's stock part (`session/machines/block.rs`);
`KeptStock`, `FIELDS` and the field editing in `session/cnc/stock.rs`; the stock snap points
(`session/fixtures/snap.rs`: the object's own nodes snap now); in `curvyo-cnc-core/src/stock.rs`
`default_for`, `edit`, `fits`, `write` and the rectangle `holds_disc`. Kept: `Stock::read` (moved
to `stock_legacy.rs`) and the two history names. Tests of the removed fields go; their acceptance
tests become tests of criteria 5 and 6.

## Findings for the PO

1. **Criterion 10:** "under a `format_version` bump, golden `cnc_page_v<N>`" contradicts the frozen
   format. Read: feature `cnc.stock_object` v 1 (ST3), goldens named by the feature,
   `cnc_page_v100.curvyo` kept as the migration input, plus the older-reading test. The sentence
   on the previous app version is moot (an older build opens the file with no stock).
2. **Criterion 2:** the object also moves to the back of its layer, out of any group (ST2).
3. **Criterion 5:** add "Edit into the bed" as its own step (ST5).
4. **Criterion 7:** "front-left corner" of a free outline is the vertex nearest its bounding box's
   front-left corner (ST6).
