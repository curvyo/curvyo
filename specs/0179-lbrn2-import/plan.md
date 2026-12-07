# Plan: LightBurn import, slices 1 and 2 (criteria 1 to 16, 18, 19, 24 to 26)

Branch `story/lbrn2-import` (stacked). Fragen 560 default (no customer file: built against the
public structure, every reading below is a (Proposal) to check against his first file), 561 A,
562 A (criterion 17 is the B branch and is not built), 563 A. Slice 3 (bitmaps, 20 to 23) is not
in this plan: a `Bitmap` shape is skipped and counted.

## Affected crates and modules

- `curvyo-laser-core`: new `pub mod lbrn2` in flat files (the crate's convention, and the `0093`
  guard reads `src/` flat; `adrs.md` named a folder): `lbrn2.rs` API, errors and limits;
  `lbrn2_xml.rs` parse and faults; `lbrn2_shapes.rs` shapes and transforms; `lbrn2_paths.rs`
  `VertList`/`PrimList`; `lbrn2_layers.rs` cut settings and `layer_operation`;
  `lbrn2_palette.rs`; `lbrn2_report.rs` report lines. Dependency `roxmltree` (workspace,
  MIT OR Apache-2.0, feature `positions` for fault lines), added to the `0093` allowlist;
  fixtures `tests/fixtures/lbrn2/`, tests `tests/lbrn2_read.rs`.
- `curvyo-ui-core`: new `lbrn2_import.rs` (project to `DrawingNode`s, page size, leaf layers,
  report lines) and `lbrn2_text.rs` (texts through the SVG import's face matching);
  `history_names.rs`, `step_scope.rs` (`import_lbrn2`).
- `curvyo-editor-wasm`: new `session/lbrn2_import.rs` (plan and write: laser page, drawing,
  operations, one step); `session/image_import.rs` (`.lbrn2` routed before embroidery, outcome
  `error` and `report`); `session/manufacturing/commands.rs` (page writing shared); wasm outcome.
- `curvyo-app`: `project.rs` Open filter and `IMPORT_EXTENSIONS`.
- `frontend`: Open routes `.lbrn2` into the current session's import; refusal in `ErrorDialog`;
  the report in `CanvasNotice`'s persistent slot with OK.

## Tasks

1. [ ] Reader tests first, then `read_lbrn2` with limits and faults (criteria 1, 4, 5, 6, 10,
   12, 13, 24, 25).
2. [ ] `layer_colour`, `file_to_page`, `layer_operation` with clamps counted (criteria 9, 14 to
   16, 18).
3. [ ] Mapping tests first, then `lbrn2_import` with goldens: primitives versus paths, groups,
   mirror and skew, vertices within 0.01 mm, layer colours (criteria 2 to 6, 9, 11, 24, 26).
4. [ ] Texts: face found, backup outline, nearest face with notice (criteria 7, 8).
5. [ ] Session: one step "Import LightBurn file" with page, objects and operations in layer
   order, Output off, work-area notice, refusals change nothing (criteria 2, 13 to 16, 18, 19).
6. [ ] Host filters, frontend Open routing, dialog and persistent report (criteria 1, 8, 12, 13).
7. [ ] Full gate.

## Readings (Proposal, to verify against the customer's first file, Frage 560)

- R1 Root element `LightBurnProject`; plain UTF-8 XML, no compressed variant; units always mm.
- R2 A layer is `<CutSetting type="...">` (also `CutSetting_Img`) with child elements carrying
  `Value`: `index`, `name`, `maxPower`, `minPower`, `speed`, `numPasses`, `interval`, `angle`,
  `bidir`, `output`, `hide`. Mode from `type`: `Cut` Line, `Scan` Fill, `Offset Fill` (also
  `OffsetFill`), `Image`; any other is Line.
- R3 Power is percent (0 to 100), not a fraction; speed is mm/s.
- R4 `<XForm>` holds `a b c d e f` in SVG (Qt `QTransform`) order.
- R5 File y points up; `file_to_page` flips about the page height (work area height, else the
  shapes' top plus 10 mm), x unchanged; without a work area the page is the shapes' right and top
  edge plus 10 mm with the file origin at the page's bottom left.
- R6 Work area: `<WorkArea W="..." H="..."/>` under the root, optional.
- R7 `Rect` `W`, `H`, `Cr` and `Ellipse` `Rx`, `Ry` are centred on the shape's origin.
- R8 `VertList` is `V<x> <y>` per vertex with optional `c0x`, `c0y` (handle leaving the vertex)
  and `c1x`, `c1y` (handle entering it); `PrimList` is `L<i> <j>` (line) and `B<i> <j>` (cubic
  from `c0` of `i` to `c1` of `j`), or `LineClosed` (all vertices joined by lines, closed). A
  primitive that does not start where the last one ended starts a new contour; a contour whose
  end is its start is closed.
- R9 `Text`: `Font` is a Qt font string (family = first comma field, weight its fifth, italic its
  sixth); `Bold`/`Italic` attributes override; `H` is the cap height (= Curvyo's Size); `Str`
  with line breaks; `HAlign` 0 left, 1 centre, 2 right; the first baseline sits on the origin;
  `<BackupPath>` holds `VertList`/`PrimList` in the text's own millimetres.
- R10 Skipped and counted: `Bitmap` (image), `Barcode`, `VirtualArray` (array), a `<Tabs>` child
  (tab set, the shape still imports), any other `Shape` type or element inside `Children`
  (unknown element). Other top-level elements (`Thumbnail`, `UIPrefs`, `Notes`, `VariableText`)
  are ignored without a count.
- R11 Group nesting deeper than 31 levels (the document's 32 minus the import's layer) merges
  into its parent with the matrices composed; XML deeper than 256 elements (the SVG guard's
  limit) is damaged with "the file is nested too deep"; more than 50 MiB with "the file is too
  large"; non-UTF-8 is "the XML is not valid" at line 1.
- R12 Rect and Ellipse stay primitives where the SVG import keeps them (similarity or axis-aligned
  stretch, `svg_import_shapes::leaf_geometry`), else paths.
- R13 Open (ADR decision 6): `WasmSession.open_file` makes a new session, so the frontend's
  `openFile` routes `.lbrn2` to the current session's import (`import_begin`, `import_add`,
  `import_finish`) and returns `imported: true`; nothing in Rust's `open_file` changes.
- R14 Operation members are the imported leaves (paths, primitives, texts) of each layer, also
  inside groups.
- R16 The page's machine is the Add page rule's (the last pick on this computer, else Generic
  laser); its fixture sets are not added, so the page keeps the file's size; the laser page's
  work area is that size.
- R17 Clamps get their own report line "Speed or power limited to the machine on 2 layers."; a
  leaf whose coordinates leave the document's range counts as an unknown element; any undo or
  redo closes the report; the report sits above the History banner.
- R15 An Image layer: its shapes import, the layer makes no operation, counted in the skip line
  as "1 Image layer" (slice 3); a skipped `Bitmap` counts as "image".

## Validation

Golden fixtures hand-written in `curvyo-laser-core/tests/fixtures/lbrn2/` (criterion 24): reader
goldens (vertices 0.01 mm, matrices 1e-9), mapping goldens of the `DrawingNode`s
(`CURVYO_BLESS=1` rewrites), one end-to-end session test per slice (one step, page, operations,
undo). Hostile input: 10,000 nested groups, a huge vertex index and pass count.
