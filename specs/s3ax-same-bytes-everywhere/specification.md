# Same bytes on Windows, Linux, macOS and in the browser

Status: Done (PR #813) (seven steps of ADR `vtqk`; the pixel criteria 17 to 20 follow Frage ckrz's answer A and Frage 54ng's answer B; customer answers of 2026-12-30 are in "Answered")
Priority: Must
Origin: Customer decision of 2026-12-30 (Frage jaa6, WIN-BYTES, answered A): "files have to be byte-identical on Windows, Linux and macOS; all geometry that is stored or exported computes with the `libm` crate, not the platform's maths". Customer answers of 2026-12-30 to Fragen 7ngj, 01zw, a8yv, 4m46, b4qe and c7dp are in "Answered"; slicing and the wording of the criteria are **(Proposal)** and vetoable at the demo.

## User value

As a maker who works on more than one computer (or shares files with a workshop partner on another system) I want the same drawing to produce the same bytes everywhere, so that a project file, an SVG, a G-code, a stitch file or a catalogue entry made on Windows is identical to the one made on Linux or macOS (for a project file: when it is the same history, see criterion 8), files compare cleanly (diff, hash, sync, backup), and I never wonder whether a machine file differs because of the computer it was made on.

## Background (facts verified by the lead, 2026-12-29 and 2026-12-30)

- The Windows leg of the nightly showed two differences: `curvyo-editor-wasm/tests/svg_export_golden.rs` (fixture `struct-use-03-t`: a frame centre prints `31.750000000000007` for `31.75` after `rotate(45 ...)`) and `curvyo-stitchfonts-ctl/tests/catalogue_e15.rs` (one `stitch_sha256`). Both are `#[cfg_attr(windows, ignore)]` since PR #787; `docs/technical-debt.md`, section "Nightly: tests skipped on macOS...", describes it.
- `f64::sin`, `cos`, `powf` and their kin call the platform's maths library. Linux and macOS agreed on these two fixtures, Windows did not; wasm uses a third implementation. The same section also lists three goldens skipped on macOS (`sketch_fixtures`, the 20-gon of `curvyo-generators-core`) for the same reason.
- `libm` is already a workspace dependency (comment "Bit-identical sin, cos and pow on every platform and in wasm"; ADR 0029 section 5, 0068 section 4, 0073, 0080, 0110) but only some modules use it. The architect's measurement of 2026-12-30 (ADR `vtqk`, regex, approximate) found about 1,300 production call sites of unspecified float functions in 18 crates and about 2,800 more in tests (1,239 of them in `curvyo-editor-wasm`); the rough 600 of 2026-12-29 was too low. **Not verified by the product owner**: the numbers.
- `format_version` is frozen (ADR dqvc). This spec adds no content to the file, so it needs no feature level.

## Words

- **Stored or exported value**: a number that ends up in bytes that leave the running program: the project file, sync operations, exports and machine output, the generated catalogue (full list in "Scope").
- **Platform maths**: the `std` float functions that call the system's maths library and may differ in the last digit between systems: `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sinh` and kin, `exp`, `ln`, `log*`, `powf`, `powi`, `cbrt`, `hypot`. Basic IEEE operations (`+ - * /`, `sqrt`, `abs`, `floor`, `ceil`, `round`, `min`, `max`) give the same result on every system and are not meant here **(Proposal)**; `mul_add` is exact too (the Rust docs guarantee the rounded infinite-precision result) and stays allowed; `min`, `max` and `clamp` are allowed, and writers print `-0` as `0`. Forbidden are the functions the Rust docs call unspecified, including `powi`, `hypot`, `to_degrees` and `to_radians`, and the kurbo and `svgtypes` entry points that reach them. ADR `vtqk` decides the exact list, the replacements and the guard (clippy `disallowed-methods`).

## Scope

Two different things, kept apart:

- **Where the rule applies (ADR `vtqk`):** the whole workspace, every crate and every target, tests included, because no tool can tell a stored value from a screen-only one (a drag becomes stored when it commits). The customer sees none of this directly.
- **What is promised byte-identical (user-visible scope):** the outputs below.

Promised byte-identical (every value computed for these):

- the project file (`.curvyo`) and the operations the sync server relays;
- pixels and colours (Frage b4qe C, answered 2026-12-30): decoded images (JPEG, PNG, WebP), image adjustments, images stored in the project, derived PNGs, raster job output; CMYK conversion, AI results and OCR from the wasm build only (Frage ckrz, default A); the thumbnail and page-picture members of a container are left out (Frage 54ng, default B);
- SVG export and every other export (DXF, PDF if present, image export that embeds geometry);
- machine output: laser G-code, plotter, CNC and embroidery files, and the job preview that is hashed or compared;
- stitch files and the generated stitch-font catalogue (`stitch_sha256`);
- values a tool derives from the pointer and then stores (a rotated frame, a snapped node): the stored result counts, the intermediate does not.

Not promised: the on-screen drawing that is never stored (it runs on `libm` too where the rule applies, but nobody checks its bytes); the browser's own `Math.*` in the TypeScript frontend (Frage 4m46); crates outside the repo (`vectrace`, `machine-formats-core`) except by a tag bump (Frage a8yv).

## Acceptance criteria

1. Given the nightly on Windows, when `curvyo-editor-wasm/tests/svg_export_golden.rs` runs, then it runs (no `ignore` on Windows) and passes: `struct-use-03-t` writes the same bytes on Windows, Linux and macOS, equal to the committed golden. Which value the frame centre has (`31.75` or its neighbour) is whatever `libm` gives; step 2 shows it and the golden follows Frage 7ngj.
2. Given the nightly on Windows, when `curvyo-stitchfonts-ctl/tests/catalogue_e15.rs` runs, then it runs and every `stitch_sha256` equals the committed golden, on all three systems.
3. Given the three goldens skipped on macOS today (`sketch_fixtures`: `sketch_current_format_goldens`, `slot_and_converted_goldens`; the 20-gon in `curvyo-generators-core`), when the nightly runs on macOS, then they run and pass, and the skip is gone from the code and from `docs/technical-debt.md`.
4. Given the golden tests of the exporters and importers (`tests/fixtures/`), when they run on Linux, macOS and Windows, then each system compares against the same committed bytes, with no per-system golden and no tolerance in the comparison of a stored or exported value.
5. Given any workspace crate, when a call of a forbidden float function (including the kurbo and `svgtypes` entry points of ADR `vtqk`) is added to its sources, then the gate (clippy) fails with a message that names the call and the `libm` replacement.
6. Given the same check, when the call is in test code, then it fails the same way: a test builds its expected values from literals or `libm`, never from platform maths (the cause of the macOS skips).
7. Given the guard of 5, when all steps are done, then no allow remains; while a step is open, each crate not yet clean carries one `allow` line with the reason "s3ax step n" in its crate roots, and `specs/s3ax-same-bytes-everywhere/adrs.md` lists one row per crate with its step.
8. Given the same project, the same input and the same version, when the maker saves, exports or generates on Windows, Linux and macOS, then the outputs of 4 (a project file, an SVG, a G-code, a stitch file) are byte-identical. The proof is one byte golden per kind of output (the project file members and `document.loro`, the SVG export, the G-code, the stitch file, the trace, pixels, the kurbo bits), each committed once and run natively on Windows, Linux and macOS in the nightly; a difference fails the test of the output that differs. For the project file, "the same" means the same history: the same operations with the same peer ids (the test fixes the peer id), or the same file opened and saved again. Two independent sessions that draw the same picture get different peer ids and therefore different `document.loro` bytes; that is not promised. A file whose `document.loro` was written entirely by the new version is identical everywhere; a file written by an older version keeps its old bytes on open and save (criteria 10 and 11) until its content is rewritten. A build with the Loro patch and one without read each other's files and merge to the same document.
9. Given the wasm build (browser), when it computes a stored or exported value of 8, then the bytes equal those of the native build (for the project file under the same meaning of "the same" as in 8, including the browser and the desktop app); the same per-output goldens run in the wasm test runner on Windows, Linux and macOS for every output the wasm build writes, and compare to the same committed bytes as the native run.
10. Given a project file saved by an older version, when the new version opens it, then it opens without a message and without recomputing any stored number: values are not recomputed on open, only values computed from now on use `libm` (Frage 01zw A). Which members are kept as they are is criterion 11.
11. Given a file opened and saved unchanged by the new version (test: `curvyo-document-core/tests/old_file_whole.rs` over every committed fixture, 175 today), when the saved container is compared with the original member by member, then:
    - (a) `document.loro` is byte-identical, which carries every geometric value, with one exception: a file below `format_version` 37 gets the page-kinds migration of ADR 0042 section 9 on open (a structural migration that predates this story; ten fixtures today) and its `document.loro` is then the migrated document, not the old bytes. Nothing else rewrites `document.loro`;
    - (b) unknown manifest fields, unknown feature entries and unknown members come back byte for byte (ADR dqvc decision 9), and the bytes of every asset member are identical (see the member table below for names);
    - (c) the members in the table below may differ, and only in the way the table says. This is the complete list; any other difference in any member fails the test.

    | Member | May differ because | Class |
    |---|---|---|
    | `manifest.json` | `format_version`, `app_version` and `written_by` carry the saving build (`container.rs`, ADR dqvc); `features` is written from the content by the registry (ADR dqvc), `loro_snapshot_version` is a constant | (a) stamp |
    | `document.json` | a plain, non-authoritative export of `document.loro`, rebuilt on every save by the current build (ADR 0004 section 9; `OWN_MEMBERS` in `container_passthrough.rs`). It is not compared with the old member: that one is a stale export in the fixtures the generator damaged after writing it and comes from older exporters in others (other keys such as `style.fill.kind` or `corner_radius`, number text such as `47.0` against `47`). The stored numbers are in `document.loro` (11 a) | (a) derived export, own test below |
    | `library.json` | the page list of ADR 0084 section 1, written by every save; an old file has none or an older one. Its `width_mm` and `height_mm` are the stored page size printed as it is | (b) ADR 0084 |
    | `share.json` v1, `keyring.log`, `share.ended.json` | a file shared on its own opens as a local document and a save writes neither member (ADR 0044 section on legacy files, `container_share.rs`) | (b) ADR 0044 |
    | `assets/<hash>.<ext>` | the extension follows the first bytes of the content (`asset_extension` in `assets.rs`); today two hand-made fixtures carry bytes that do not match their name (`.png` holding GIF or empty bytes) and are written as `.bin`. The bytes of the member are identical | (a) name only |
    | `assets/derived/<hash>.png` | a derived member whose bytes do not hash to its name is a missing result and is not written back (ADR 0077 section 1; one damaged fixture today, `image_adjust_ai_damaged_v53`, where the tree does refer to it). Nothing is regenerated | (b) ADR 0077 |

    Test for `document.json` (replaces the comparison with the old member): the saved `document.json` equals a fresh export of the opened document, and a second open and save of the result gives identical bytes in every member. Proven for `library.json` (c2: it differs only by the pages added or removed) and `manifest.json` `features` (c3: only entries the registry adds for content the file already had) by `old_file_whole.rs`.

    Open point (c1), to be closed by the implementer: the differences of the 23 fixtures with a differing `document.json` are all explained as stale or older-exporter JSON (measured: `c1-all-diffs.txt`, no difference traces to `libm`). One value needs a look: `fixture_sets_damaged_v47` fixture 6 `matrix` reads `1.0, 0.0, 0.0, 1.0` in the old JSON and `0.8775825618903728, 0.479425538604203, ...` (cos and sin of 0.5) now. It is read to be a stored matrix of `document.loro`; the implementer confirms that `export_json` derives no number through a float function. If it does, `document.json` is a stored value of step 4 or 7 and its digits may change with `libm`, and this criterion says so.

12. Given an object that is changed (moved, rotated, regenerated) after the update, when it is saved, then its new numbers come from `libm` and may differ in the last digit from what the previous version would have written; a document with no such operation shows no difference. This is expected and is not a bug.
13. Given a committed golden whose bytes change in the last digit only because platform maths became `libm`, when the golden is regenerated, then it is regenerated once, in the same commit as the code change, and the PR description lists each changed golden with the reason; no other byte of it differs (Frage 7ngj, default A: the reviewer checks this with a diff; a golden that changes by more than the last digit is a bug to explain, not to bless).
14. Given a conversion whose last digit changes, when the file is saved, then no stored size, count or topology changes with it; exact positions at quarter turns are not required (neither the old code nor `libm` gives them, and a snap would be new behaviour, Frage c7dp, default no).
15. Given the cost of `libm`, when `ac71_twenty_thousand_paths_export_in_a_second_and_a_half` (`svg_export_budget.rs`) and `budget_10000_objects` (`acceptance_0019_budgets_tester.rs`, its Rotate gesture) run in `curvyo-editor-wasm`, then both still pass with the budgets they have today; a budget that fails in a step is reported in the PR, never loosened in silence.
16. Given the docs, when the story is done, then `docs/technical-debt.md` no longer lists the Windows `ignore`s or the macOS skips of this cause, `docs/guides/test-suite.md` names the rule ("no platform maths in stored or exported values"), and `CLAUDE.md` section 5 points to ADR `vtqk` in the existing Units/tolerance rule or a new one-line rule (the lead decides the wording).
17. Given the fixtures of `curvyo-image-core/tests/pixel_hashes.rs` (JPEG baseline, progressive, 4:2:0, 4:4:4, EXIF-turned; PNG 8- and 16-bit, palette, interlaced, alpha; WebP lossy, lossless, alpha), when it runs natively on the nightly's three legs and in wasm, then the hashes of the decoded pixels, of the adjustment chain's output and of the re-encoded PNG are the same everywhere and equal to the committed list (ADR `vtqk` decisions 10 and 12).
18. Given a CMYK JPEG with an embedded profile, when it is converted, then the converted pixel bytes are the same on Windows, Linux and macOS when computed in the wasm build, which is where the result is stored (Frage ckrz, default A); a native build of this step is outside the promise.
19. Given a project with an image and a derived PNG, when it is saved, then every container member except `thumbnail.png` and `pages/<id>.png` is byte-identical on the three systems and in wasm, compared member by member (Frage 54ng, answered B); a stored thumbnail or derived asset is never regenerated on open (Frage 01zw); a damaged derived member (bytes that do not hash to the name) is not written back, as before (criterion 11, ADR 0077 section 1).
20. Given a raster operation (engraving with dithering, halftone or line screen, image adjustments) on the same project, when the job is made, then the bitmap and the G-code are byte-identical on the three systems and in wasm; an AI-derived input counts when it comes from the wasm build (Frage ckrz, default A).
21. Given a change of `image`, `moxcms` or `rten`, or a new crate on the pixel path, when it is made, then `pixel_hashes.rs` runs again, and `cargo deny` refuses `moxcms` and `rten` outside the crates ADR `vtqk` names (decision 13).


## Slicing (Proposal, the seven steps of ADR `vtqk` decision 9)

Every step is commits on `story/same-bytes-everywhere` with the gate green. Only some steps are something the customer can try; invisible work is commits (CLAUDE.md section 4).

| Step | What | Criteria | Customer sees |
|---|---|---|---|
| 1 Guard | Root `clippy.toml` with the full list, the per-crate allows, the kurbo pin, the inventory, the list of TypeScript `Math.*` places (Frage 4m46) | 5, 6 (list), 7 (allows) | Commits only |
| 2 SVG and frames | svg-core transforms, document-core `Affine` and units, editor-wasm frame and export path; `svg_export_golden` runs on Windows | 1, 4 (SVG), 10 to 13 | The nightly on Windows runs `svg_export_golden` |
| 3 Stitches and text | text-core, embroidery-core, inkstitch-core, stitchfonts-ctl and `kurbo::flatten`; `catalogue_e15` runs on Windows | 2, 4 (stitch) | The nightly on Windows runs `catalogue_e15`; same stitch hashes everywhere |
| 4 Geometry and the rest of the cores | geometry-core, rest of document-core, generators-, sketch-, ui-, cnc-, laser-, cutter-core, rest of svg-core; the macOS skips go | 3, 4 (rest), 8, 9 | The nightly on macOS runs the three formerly skipped goldens |
| 5 External crates | `vectrace` and `machine-formats-core`: audit, fixes in their repos, tags, bumps here (Frage a8yv A) | 4 (their exports) | Commits only |
| 6 Pixels and colours | The pixel path of ADR `vtqk` decisions 10 to 13: hash golden over decoders, adjustments and PNG, moxcms without run-time SIMD, wasm-only steps, member-by-member container comparison | 17 to 21, 8 and 9 (picture, adjustment, raster burn) | The nightly compares one list of pixel hashes on three systems and in wasm; the customer imports a picture and a CMYK JPEG |
| 7 Close | render-core, connector-core and -io, app, rest of editor-wasm, all tests; the last allow goes; budgets; docs | 6, 7 (none left), 15, 16 | Nothing changes in the demo |

PRs (customer, 2026-12-30): one PR for the whole story after step 7; steps 1 to 6 are commits on the branch. Goldens may move in more than one step, because a crate converted later feeds an earlier one's output (ADR `vtqk`, Consequences).

## Open questions

Frage ckrz (NATIVE-SIMD), defined with its options in `adrs.md`, was answered A on 2026-12-30 (see "Answered"); no question is open.

- ckrz, CMYK, AI and OCR in the native build: A the wasm result is the reference and these steps store results only from wasm; B own forks of moxcms and rten; C own ICC code plus B. Recommendation A. Default A. (This replaces the product owner's draft question on unequal decoders.)

## Answered (customer, 2026-12-30)

| Frage | Answer | Effect |
|---|---|---|
| 7ngj ROUND-ONCE | A | Goldens that move in the last digit are regenerated once, in the commit whose code moves them, and the PR lists each (criterion 13). |
| 01zw OLD-FILES-AS-THEY-ARE | A | An old file opens unchanged and nothing is recomputed on open (criteria 10, 11, 19). |
| a8yv EXTERNAL-CRATES | A | `vectrace` and `machine-formats-core` are audited in this story: fixes in their repos, then tag, then a bump here (step 5). |
| 4m46 FRONTEND-MATH | A | Step 1 lists every place where TypeScript `Math.*` feeds a stored value; those values move into Rust; the guard is oxlint `no-restricted-properties` (ADR `vtqk`, Proposal). Zero entries is a valid result. |
| b4qe PIXEL-BYTES | C (differs from the proposed default A) | Pixels and colours are in this story: scope, criteria 17 to 21, step 6, built as ADR `vtqk` decisions 10 to 13 say; both follow-up questions, ckrz and 54ng, are answered. |
| c7dp QUARTER-TURNS | A | No exact quarter turns; the value is whatever `libm` gives (criterion 14). |
| 54ng THUMBNAILS | B | The promise leaves out `thumbnail.png` and `pages/<id>.png`; every other container member is byte-identical, compared member by member (criterion 19). |
| ckrz NATIVE-SIMD | A | The wasm result is the reference: CMYK conversion, AI results and OCR are stored only from the wasm build, and their goldens run in wasm on all three systems (criteria 18, 20; ADR `vtqk` decision 13). |
| jd7y KURBO-FORK | A (2026-12-31) | kurbo's remaining computations become system-independent through our own public fork `curvyo/kurbo` of 0.13.1 on `libm`, wired by `[patch.crates-io]`; the step 3 and 4 ports go back to kurbo calls (ADR `vtqk` amendment 3). |
| 3mp4 LORO-BYTES | A (2026-12-31) | `document.loro` is byte-identical in the browser and the desktop app for the same history (same operations, same peer ids; two independent sessions get different random peer ids and differ, and a file written by an older version keeps its old order until it is rewritten; patched and unpatched builds read each other's files and merge to the same document): Loro is patched to write maps in key order, offered upstream, with our own pinned copy until Loro releases it (ADR `vtqk` decision 16, tasks 6.7a and 6.7b). |

## Out of scope

- On-screen drawing and anything that is not stored or exported.
- Changing the file format or its version (`format_version` stays frozen, ADR dqvc).
- Making results identical to what the old platform maths gave (the old numbers were already system-dependent).
- On-screen pixels that nobody stores, and thumbnails and page pictures drawn by the graphics card (Frage 54ng).
- Replacing the basic IEEE operations or `sqrt` (identical everywhere) and any speed work beyond criterion 15.
- Architecture: the guard's mechanism, the crate list and the exact function list are ADR `vtqk`, not this spec.

## UX notes

Not needed: no UI change. (Nothing changes in the demo for step 7; the PR's demo is the nightly and the two goldens.)

## Links

Requirements: R-SYS-002 (files stay ordinary files), `docs/requirements.md`.
ADR: `docs/adr/vtqk-libm-for-every-float-function.md` and `specs/s3ax-same-bytes-everywhere/adrs.md` (architect). ADRs 0029 section 5, 0068 section 4, 0073, 0080, 0110 and dqvc. `docs/technical-debt.md` section "Nightly: tests skipped on macOS...". PR: not yet.
