# LightBurn import: open `.lbrn2` project files as a laser page with its operations

Status: Slices 1 and 2 Done (PR #629), built against the public structure (Frage 560, sample files, still open); slice 3 (bitmaps) Draft
Priority: Should
Origin: Customer (2026-12-07, translated, after testing): import LightBurn `.lbrn2` project files.

## User value

As a maker who has years of jobs in LightBurn I want to open my `.lbrn2` files in Curvyo, so that I can move over without redrawing, with my shapes, text, layers and settings in place.

**What other tools do.** LightBurn opens its own `.lbrn2` and the older `.lbrn`, and imports SVG, DXF and AI. Inkscape and Illustrator do not read `.lbrn2`. Open-source readers exist (community scripts that turn the XML into SVG or G-code), which shows the format is plain XML and readable. We read the file and also keep what LightBurn keeps: layers with speed, power and passes become Curvyo operations.

## What the format is (research from public knowledge, 2026-12-07; not read from a customer file)

Everything below is **to verify against the customer's files** (Frage 560) unless it says otherwise.

- A `.lbrn2` file is UTF-8 XML, root `<LightBurnProject>` with attributes such as `AppVersion`, `FormatVersion`, `MaterialHeight`, `MirrorX`, `MirrorY`. Not certain: whether a compressed variant exists.
- `<CutSetting type="Cut">` blocks (older files: `<CutSetting>`) are the layers: an `index` (0 to 29, the layer colour is a LightBurn palette entry by index), a `name`, `maxPower` and `minPower`, `speed` (mm/s), `numPasses`, `type` or mode `Cut` (Line), `Scan` (Fill), `Offset Fill`, `Image` (spelling and the set of modes to verify), `interval` (line spacing), `angle`, `bidir`, plus many more (overscan, cross hatch, air assist, Z offset, kerf). Whether power is percent or a fraction is to verify.
- `<Shape Type="...">` elements carry a `CutIndex` (the layer) and a `<XForm>` with six numbers (a 2x3 affine matrix: `a b c d tx ty`, to verify the order and the y direction). Types: `Rect` (`W`, `H`, `Cr` corner radius), `Ellipse` (`Rx`, `Ry`), `Path` (a `<VertList>` of vertices with in and out control points and a `<PrimList>` saying line or bezier between them), `Polygon` (older), `Text` (`Font`, `H`, `Str`, `HAlign`, `VAlign`, bold, italic, `Backup` path of the glyphs), `Group` (`<Children>`), `Bitmap` (base64 image data, `W`, `H`, `Gamma`, `Contrast`, `Brightness`, `EnhanceAmount`, dither mode), `Barcode`. Which of the last ones occur in the customer's files is unknown.
- Units are millimetres, the origin and the y direction follow the machine's origin setting (to verify; the file also holds the device and its work-area size, `<DeviceName>`, `<WorkArea>` or similar, to verify).
- LightBurn files may carry things Curvyo has no equivalent for: tabs and bridges, variable text, array and "virtual array" copies, camera alignment, scripts. These are skipped with a count (criterion 12).

## Slices

| Slice | Delivers | Criteria |
|---|---|---|
| 1 | Geometry: shapes, paths, groups, transforms and text onto a new laser page | 1 to 13 |
| 2 | Layers become operations: Line to Cut or Score, Fill to Engrave, with speed, power and passes | 14 to 19 |
| 3 | Bitmaps become images (with Image operations for the layers of mode Image) | 20 to 23 |

Each slice is a story the customer can try: slice 1 opens a file and shows the drawing; slice 2 shows the Operations tab filled; slice 3 shows the pictures.

## Acceptance criteria

### Slice 1: Geometry

1. Given the File menu, then **Open** and drag-and-drop accept `.lbrn2` (by extension and by the root element `LightBurnProject`; a file with the extension but another root is "Not a LightBurn project"), as they accept `.svg` (`0024`); there is no new button.
2. Given a valid file, when it is opened (Frage 561 A), then a new laser page is added to the current document (or a new document when none holds content), sized to the file's work area when the file states it, else to the shapes' box plus 10 mm; the imported objects sit on that page in the file's coordinates; one history step "Import LightBurn file".
3. Given a `Rect`, then it becomes a rectangle primitive with its corner radius; given an `Ellipse`, an ellipse primitive; with the `XForm` applied, a rotated or mirrored shape keeps its kind where Curvyo's primitive can express it, else it becomes a path (the shape looks identical either way).
4. Given a `Path`, then it becomes one path object: line pieces as straight segments, bezier pieces as cubic segments with the file's control points, closed when the file says so; a path of several contours becomes one path with several subpaths. The imported outline of a path matches the file's within 0.01 mm at every vertex (the fixture lists the expected vertices).
5. Given a `Group`, then it becomes a group with the same children in the same order; nested groups keep their nesting; the transform of the group applies to the children (the child's final matrix is the product, tolerance 1e-9 on the matrix entries).
6. Given an `XForm` with mirror (negative determinant) or skew, then the result looks as in LightBurn (the golden compares the outline), never silently dropped.
7. Given a `Text` whose font is installed in Curvyo (`0074`, family and weight match), then it becomes a text object with that font, size from the file's height (the file's height is the line height or cap height: to verify, the test uses a fixture that settles it) and the same line breaks; the text stays editable.
8. Given a `Text` whose font is not available, then it becomes paths (the glyph outlines the file carries as its backup path, or, when the file has none, the nearest included font as text with the notice "Font <name> not found, used <font>").
9. Given the file's colour per layer, then each object gets the layer's colour as its stroke with no fill (the look of a LightBurn layer; the operations of slice 2 own the real settings); an object of a Fill layer gets that colour as its fill as well (Proposal, so the picture shows what burns).
10. Given the unit, then 1 file unit is 1 mm (to verify against a file that states inches or another unit; a file with another unit is converted and the test checks one such fixture if the customer's files contain one).
11. Given the imported shapes outside the work area, then they are imported as they are (no clipping, no moving) and the job-preview rules of `0029` apply as for any object.
12. Given elements Curvyo has no equivalent for (tabs, variable text, arrays, scripts, barcodes in slice 1), then each is skipped, and one notice after the import names the kinds and counts ("Skipped: 3 barcodes, 1 array"); the notice stays until dismissed, because it is a thing to act on, not a success message.
13. Given a damaged or truncated file (invalid XML, a shape with a missing required field, a matrix of NaN), then nothing is imported, the document is unchanged, and the notice names the first fault with its line number; given an unknown element inside a group, it is skipped and counted (criterion 12), never a failure.

### Slice 2: Layers become operations

14. Given the file's layers, then the imported laser page gets one operation per used layer (a layer with no object is not created), named after the layer ("C03", or the layer's name when it has one), in the layer index order, each holding the layer's objects as members (`0101`).
15. Given a layer of mode Line (`Cut`), then its operation is Cut, or Score when the layer's name says "Score" (Proposal; LightBurn has no separate Score mode, so only that name decides); given a layer of mode Fill (`Scan`), then Engrave with the layer's interval and angle; given `Offset Fill`, Engrave with the options Curvyo has and the notice "Offset Fill read as Fill" (Out of scope: offset fill itself); given mode Image, an Image operation (slice 3).
16. Given a layer's speed, power and passes (Frage 562 A, default), then the operation gets them: the layer's speed in mm/s converted to Curvyo's mm/min, the layer's max power as power percent, `numPasses` as Passes; a layer's min power is kept where the operation has a lowest power (Engrave Image) else dropped with a count. The operation is "own numbers", linked to no material (`0150`).
17. Given Frage 562 B (settings do not come along), then the operations are created with the machine profile's default numbers (`0150`) and the layer's mode alone decides the kind.
18. Given a layer whose output is switched off in LightBurn (`Output` false) or that is hidden, then its operation is created with Output off (`0101`).
19. Given the file's device and work area, then the imported page's machine is the document's selected laser machine when one exists; when it has a different work area the notice says so; no machine is created or changed by the import.

### Slice 3: Bitmaps

20. Given a `Bitmap` shape, then it becomes an image object at the shape's matrix with the decoded pixels (PNG or JPEG after base64 decoding, to verify what LightBurn stores), the file's crop and mirroring applied.
21. Given a bitmap on an Image layer, then its operation is an Image operation with the layer's dither mode where it maps to Curvyo's (`0123`) and a notice for the modes that do not; brightness, contrast and gamma become the Image settings where they exist (`0135`), else are dropped with a count.
22. Given a bitmap with a missing or undecodable pixel stream, then the object is skipped with a notice (criterion 12).
23. Given a file with 50 bitmaps of 4 MP, then the import finishes in at most 20 s of CPU time on the desktop build and the document stays editable (the test measures thread CPU time, CLAUDE.md section 5).

### Format and tests

24. Golden-file tests (`tests/fixtures/lbrn2/`, CLAUDE.md section 5), **only self-made fixtures** written by hand in the format's public structure; no file from LightBurn or from the customer is committed. Fixtures: one rect, one ellipse, one path with beziers, a group with nested transforms, a mirrored shape, a text in an available and in an unknown font, two layers (Line, Fill) with different speed, power and passes, one bitmap, one file of each damage in criterion 13, one with an unknown element. Each golden stores the expected document and, for geometry, the expected vertices within 0.01 mm.
25. Given the importer, then it lives in `curvyo-import-core` or the crate the SVG importer uses (`0024`; the architect decides, no new crate without an ADR) and is a pure function from bytes to a document fragment plus a list of notices (no filesystem, no clock; CLAUDE.md section 6).
26. Given the importer's output, then it writes only keys the current `format_version` already has (no format change is planned; if a slice needs one it is named in the PR).

## Out of scope

- Writing `.lbrn2` or `.lbrn` (export to LightBurn).
- The older `.lbrn` format in slice 1 to 3 (Frage 563, default later).
- Offset Fill as a fill style, tabs and bridges, variable text, array copies, scripts, camera alignment, G-code and device settings of LightBurn's own library (`.clb`, `.lbdev`).
- Shipping or committing any file of LightBurn or of the customer.
- Linking back to the file (a re-import on change).

## Open questions

**Frage 560 (LBRN2-SAMPLES): May the customer send two or three of his `.lbrn2` files?** A data request, no options. Needed: one with only vector shapes and two layers, one with text, one with a bitmap if he has one; plus which LightBurn version wrote them and whether they have the device's name. The files are read here to settle every "to verify" above and are **not** committed (criterion 24). Default if unanswered: slice 1 is written against the public structure above and the customer tries it; every divergence is a bug fixed after his first file.

**Frage 561 (LBRN2-LANDING): Where does the opened file land?**
- A: as a new laser page added to the current document (a new document when the current one is empty), shapes in the file's coordinates.
- B: always into a new document.
- C: the maker chooses in a dialog each time.
Recommendation: A (matches how a laser page is the machine's bed and keeps work already open; no dialog). Default if unanswered: A.

**Frage 562 (LBRN2-SETTINGS): Do the layers' cut settings come along as operations?**
- A: yes, speed, power and passes of every used layer become an operation of the matching kind (slice 2).
- B: no, only the geometry; operations are made by hand.
Recommendation: A (the settings are the work the maker put in). Default if unanswered: A.

**Frage 563 (LBRN-OLD): Also LightBurn's older `.lbrn`?**
- A: later, as an extension of the same importer once the customer has a file (the structure is close).
- B: now, in slice 1.
Recommendation: A (no file to test against). Default if unanswered: A.

## UX notes

None needed beyond the rules of the product: no panel, no hint labels, no success notice. The only new text are the failure and skip notices of criteria 8, 12, 13, 15 and 22. A `ux-engineer` check of the notices' wording happens before Ready.

## Links

Requirements: R-IO (import), R-MFG-002 (roles become operations)  PR: #629
Related: `0024` svg-import-export, `0074` text-objects, `0101` laser-operations, `0123` raster-engraving, `0150` operation-always-has-numbers
