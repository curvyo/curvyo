# CNC materials: a material gives the mill its feed, spindle speed and depth per pass for the tool in use

Status: Draft
Priority: Should
Origin: Customer (2026-12-07, translated: "CNC machines also still need materials for feeds and speeds / depth of cut"). Everything marked **(Proposal)** is the product owner's and vetoable at the demo. Builds on `0161` slice 5 (criteria 61 to 70), `0028`, `0150`, ADR 0097.

## User value

As a maker who mills MDF on Monday and aluminium on Tuesday I want to pick a material once and have every operation take the right feed, spindle speed and depth per pass for its tool, so that I stop retyping numbers per tool, never run a 3 mm bit with the feed of a 12 mm bit, and am warned before a number goes beyond what my machine can do.

**What other tools do.** Fusion 360 keeps a tool library with feeds and speeds per tool and per material, and computes feed from chip load and spindle speed. VCarve and Carbide Create ship a material database (wood, plastics, aluminium) with feed, plunge, pass depth and stepover per tool class and pre-fill the toolpath from it. Estlcam keeps feeds per tool and per material the maker enters. All of them ship starting values with the warning to test on scrap. **We do better (Proposal):** the numbers are tied to the material and the tool kind and scale with the tool in hand, an operation always shows where each number comes from (as `0150`), a typed number stays an override, a material that is gone leaves the stored numbers running, and a number beyond the machine is flagged, never silently changed.

## What exists today (reading of the code and specs, 2026-12-07)

- `0161` slice 5 (Done, PR #563): a CNC tool in the library `tools/` holds a **Feeds** table, a Default row (the tool's own feed, plunge, spindle speed, step-down) and any number of **material rows** typed by name per tool (`curvyo-cnc-core/src/tool_feeds.rs`, `FeedRow`). A page has one **Material** pick (criterion 64) listing the material names found in the tools' tables; each operation takes its tool's row of that name, else Default, with the warn check "has no feeds for MDF; Default is used." Typed feed and plunge on an operation are overrides (criterion 66).
- So a material is only a name that exists inside each tool; the maker retypes "MDF" and its numbers for every tool; there is no stepover in a row (Pocket's step-over is a typed option, default 40 %), no record of its own, no per-operation pick, no limits check beyond a spindle speed over the machine's maximum (criterion 61), no starting values.
- Laser: a material is a record in `materials/` with a set per operation kind (`0028`, `0112`, `0146`), an operation picks it and keeps stored numbers when it is gone (`0150`, ADR 0054), and a page-level "Material for all operations" exists (`0150` criteria 30 to 34).

## Words (shown in the UI)

- **CNC material:** a named record (1 to 40 characters) holding one **row per tool kind**: Flat end mill, Ball end mill, V-bit, Drill.
- **Row:** the numbers for one tool kind in that material (criterion 2).
- **Source:** where an operation's number comes from, shown on its row: Typed, Tool (the tool's own material row, `0161` criterion 63), Material, Default (the tool's Default row).

## What a CNC material holds (Proposal, Frage mfg9)

1. Given a CNC material, then per tool kind it has a row of: **Spindle speed** (rpm, 1 to 100,000, as `0161` criterion 61), **Chip load** (mm per tooth per turn, 0.001 to 1, three decimals), **Plunge** (percent of the feed, 5 to 100), **Depth per pass** (percent of the tool's diameter, 1 to 200) and **Step-over** (percent of the tool's diameter, 1 to 90; not for a Drill). A Drill row has Spindle speed and a Chip load (the plunge feed per turn) only; a V-bit takes its diameter at the top (`0161` criterion 48).
2. Given a tool of that kind and a material row, then the numbers the operation uses are **derived and shown as numbers**: Feed = chip load x flutes x spindle speed (whole mm/min), Plunge = Plunge % x Feed (whole mm/min), Step-down = Depth per pass % x diameter (0.01 mm), Step-over as the percentage. Test: Flat 3.175 mm, 2 flutes, MDF row 12,000 rpm, chip load 0.03 mm, plunge 40 %, depth per pass 50 %: Feed 720, Plunge 288, Step-down 1.59 mm (1.5875 rounded), spindle `S12000`; a Flat 6 mm tool with the same row: Step-down 3 mm, Feed 720 (same flutes).
3. Given a derived number outside the tool's own range (`0161` criteria 4, 35, 48), then that row is not used for that tool, the operation uses the tool's Default row and the output group warns "MDF row is out of range for Flat 3 mm; Default is used." (at most 70 characters, Export is not blocked, as `0161` criterion 64).

## Where the numbers come from

4. Given a CNC page with its **Material** pick (`0161` criterion 64), then the pick lists "Default", the CNC materials of the library and the names of the tools' own material rows, sorted case-insensitively with duplicates merged; one undo step "Use material" (as built).
5. Given an operation, when its number is needed, then the order is: typed on the operation (Source **Typed**), else the tool's own row for the page's material (**Tool**, accepted behaviour of `0161` criterion 63, unchanged), else the CNC material's row for the tool's kind (**Material**), else the tool's Default row (**Default**). Test: Flat tool with its own MDF row (1,200 mm/min) and a CNC material "MDF": the page on MDF writes `F1200`; deleting the tool's row writes the material's derived feed. Given a typed Feed of 900, then it stays 900 when the page switches material, and Reset to tool clears it (`0161` criterion 66).
6. Given an operation row, then it shows its feed, spindle speed and step-down with the Source of each (a small text, no colour only) and, for a Pocket, its step-over; a number from Material or Tool is not an editable field until the maker types over it (which makes it Typed).
7. Given a page on a material that has no row for an operation's tool kind, then that operation uses the next source of criterion 5 and the output group warns "MDF has no Ball end mill row; Default is used." (one line per kind, at most 70 characters).
8. Given a CNC material and the library, then editing the material changes every operation that follows it in the same frame (live, as `0161` criterion 65 for tools) and one undo step "Edit material" while the session that made it lasts (as `0028` criterion 32).

## The page, the project and stored numbers (as `0150`, `0161` criterion 65)

9. Given a project, then the page stores a copy of each CNC material its operations use (name and rows), refreshed on every save while the library has it; given a material that is missing from the library (deleted, other computer), then the operations keep running with the stored copy, the pick shows it as "Not in your library" with a **Save to library** button, and nothing is converted or written on read.
10. Given an old project (slice 5 or earlier), then it opens with the same numbers as today, silently, and its first save adds nothing for pages that use no CNC material; no existing tool row is converted into a material (Proposal: the two stay side by side).
11. Given a CNC material, then it is a record in the library like any other (`materials/<uuid>.json`, kind `cnc`, the envelope of ADR 0097 decision 4; whether it shares the list with laser materials is Frage xrad), synced as `0116`; a record of a newer format reads as "Newer version" and is left untouched.

## The Materials list (Slice 1)

12. Given a CNC page, then the Machines tab (or the Tools tab, UX notes decide) has a **Materials** group listing the CNC materials, one row each, with the same controls as tools: add (empty, or Duplicate), rename in place (F2 or double-click), unfold to edit the rows of the four kinds with the panel's Value field, armed trash (`0081`). A material with no row for any kind is allowed and shown as empty.
13. Given a row being edited, then each field shows the number derived for the **page's current tool of that kind** beside it (for example "= 720 mm/min for Flat 3.175 mm"), so the maker sees the result of a chip load without a calculator; with no tool of that kind in the library it shows nothing.
14. Given an unknown row field, a number outside its range or a name outside 1 to 40 characters, then the value is refused with the range in the text (nothing silently clamped; one rule as `0161` criteria 4 and 63).

## Machine limits (Frage 9cw9)

15. Given the output group, then each of the following is a warn check, never a block (default A of Frage 9cw9): a **spindle speed above the profile's maximum** ("Spindle 18,000 rpm is over the machine's 12,000."), a **feed or plunge above the profile's lowest maximum feed of the axes it moves** ("Feed 6,000 is over the machine's 3,000."), a **spindle speed below the profile's minimum** when the profile has one; the G-code writes the number as it is (GRBL clamps S and F itself to `$30` and `$110` to `$112`). One line per tool and cause, at most 70 characters. Test: a material row of 18,000 rpm on the built-in Generic GRBL router (spindle 12,000) exports and warns; the virtual GRBL (`0161` criterion 14) runs the file to its end.
16. Given the Material pick, then it never changes the machine profile's limits and never hides a warning.

## Operations (Slice 2)

17. Given a Pocket operation, then its **Step-over** is a number with Source: Typed (as built, default 40 %), else the page material's row for the tool kind, else 40 %; the typed value stays an override with a Reset (as criterion 5). Test: MDF row step-over 55 %, a Pocket without a typed value cuts rings 55 % of the tool diameter apart; typed 30 % stays 30 % when the material changes.
18. Given a Profile, Pocket or V-carve operation with Depth d and the step-down of criterion 2, then the passes follow `0161` criterion 8 unchanged (equal steps, the last at exactly -d); the material changes only the step-down it feeds in.
19. Given an operation, then it may have its **own material** (a pick on its row: "Page's material" as the default, a CNC material, or "Tool's numbers" for the tool's Default row), one undo step "Use material"; the page's pick is then the material of every operation that follows the page ("Material for all operations" of `0150` is this pick, already live and not a copy); an operation with its own pick is shown with the name and the page pick shows "Mixed" when operations differ (as `0150` criterion 33).
20. Given an operation with its own pick, then a typed number on it stays an override (criterion 5), and a material that is gone leaves the stored numbers running with the reason, as criterion 9.
21. Given Export job file, then golden files `cnc_grbl_material_derived.nc` (Profile on MDF, a tool without its own row: feed, spindle speed and pass depths from the material) and `cnc_grbl_material_precedence.nc` (tool row, typed override, material row, Default in one job) run on the virtual GRBL to their end without an error, pass the connector's line check, and every earlier golden is unchanged with no material picked.

## Starter materials (Slice 3, Frage qs7z)

22. Given Frage qs7z A (default), then no material is shipped and the Materials group starts empty with one line saying how to add one; given B, a small read-only set of **starter materials** is built in (listed by name in the spec when the customer answers; Duplicate makes an own copy), each marked "Starting point: test on scrap" in its row and in the pick, conservative for the built-in Generic GRBL router class (a 3018-type spindle, 2 flutes), and none for metals.
23. Given a starter material, then its values are plain data in `curvyo-cnc-core` with the source named in a comment, a golden test pins them, and they can be changed only in a release (never silently by the sync); a made-up value without a source is not allowed.

## Format and tests

24. Given the material record, the page's stored copies and the operation's own pick, then the project file and the library list follow the rules of ADR 0097 and `0161` criteria 67 and 69: a `format_version` bump assigned at the final PR (never a number guessed in the spec), the golden `cnc_page_v<N>.curvyo` gains a page on a CNC material with an operation that has its own pick, the record format of `materials/` kind `cnc` starts at its own first number, and old files open as criterion 10 says.
25. Given thread CPU time (`CLAUDE.md` §5): switching the page's Material on a page with 1,000 Profile items rebuilds the job's numbers within 50 ms (`0161` criterion 70's budget); the Materials group with 200 materials opens within 50 ms.
26. Given `curvyo-cnc-core` as a `*-core` crate, then the derivation (criterion 2), the order (criterion 5) and the checks (3, 7, 15) are pure functions of the record, the tool and the profile, tested without a document.

## Slices (each ends in something the customer can try)

- **Slice 1, the material and its numbers** (criteria 1 to 16, 24 to 26 for what it builds): make a "MDF" material with a Flat row, pick it on the page, see feed, spindle speed and step-down on a Profile row with their Source, export, read `F` and `S` in the file, and see the warning when the row is over the machine.
- **Slice 2, step-over and the operation's own pick** (criteria 17 to 21): a Pocket takes its step-over from the material, one operation runs on another material than the page.
- **Slice 3, starter materials** (criteria 22, 23): depends on Frage qs7z; with the default A it has nothing to build.
- **Later:** a feed test (a row of slots at rising chip load, the maker marks the one that worked, saved into the material; the laser's test grid of `0028` and R-MFG-CUT-009 for the cutter are the pattern).

## Out of scope

- Computing feeds from cutting force, power or machine rigidity (CAM calculators); the material holds the maker's numbers or the starting numbers only.
- A test cut that records the winning cell (Later, above).
- Converting the tools' own material rows into materials, or removing them.
- Stock objects and their thickness (`0161` slice 11 keeps its own material name from the page's pick).
- Materials for other families (the cutter's `R-MFG-CUT-009`, the fabric's `R-MFG-EMB-011`), per-machine material records (a CNC material is not tied to a machine; the limits check is the link), coolant, tool wear, adaptive clearing.
- Cutting data on a connector or a G-code file read back (`E12`).

## Questions for the customer

**Frage mfg9 (CNC-MAT-KEY): What is a CNC material's number set keyed by?**
- A: material x tool **kind**, stored as chip load, spindle speed and percentages of the tool diameter, so every tool of that kind gets its own derived feed and depth per pass (criteria 1, 2); a 3 mm and a 12 mm bit work at once.
- B: material x each **library tool** (literal mm/min and mm), as today's tool rows but in the material's record; exact, but every new tool starts empty and a material needs a row per tool.
- C: material x tool kind with **literal numbers** and no scaling; simplest, but the same feed for a 3 mm and a 12 mm bit.
Recommendation: A. Default if unanswered: A (the derived numbers are always shown and can be typed over, so a wrong guess costs a retype, not a cutter).

**Frage xrad (CNC-MAT-LIBRARY): One shared material library with the laser, or a separate CNC one?**
- A: separate records of kind `cnc` in the same `materials/` directory as the cutter and fabric records (ADR 0097 decision 2); each page kind lists only its own kind; a maker's "3 mm plywood" exists once per family and nothing links them.
- B: one material record per name that holds a laser set and a CNC set (and later cutter and fabric), one place to keep "Plywood 3 mm"; merging and the laser's per-machine sets make the record large and the sync rules harder.
- C: a separate directory `cnc-materials/`; same as A without sharing the list code.
Recommendation: A. Default if unanswered: A.

**Frage qs7z (CNC-MAT-STARTER): Ship starter values, given that a wrong feed can break a cutter?**
- A: none; the maker enters their own, the Materials group says how.
- B: a small read-only set (MDF, plywood, softwood, hardwood, acrylic) for small router-class machines, conservative, each marked "Starting point: test on scrap", no metals; sourced from published manufacturer or tool-maker tables and named in the code.
- C: B plus aluminium and brass.
Recommendation: B. Default if unanswered: A (nothing shipped; slice 3 then builds nothing and slices 1 and 2 are not blocked).

**Frage 9cw9 (CNC-MAT-LIMITS): A material number beyond the machine profile's limits (spindle speed, feed): what happens?**
- A: warn in the output group, write the number as it is; Export is not blocked (as `0161` criterion 64; GRBL clamps itself).
- B: clamp to the profile's limit and say so in the output group (the number that runs differs from the material's).
- C: refuse: the operation does not export until the number is fixed.
Recommendation: A (permit over refuse; the maker sees the cause and keeps the proven number). Default if unanswered: A.

## UX notes

(filled in by ux-engineer before Ready)

## Links

Requirements: R-MFG-CNC-010 (new), R-MFG-CNC-009 (tool library with feeds per material), R-MFG-CNC-001, R-MAT-001, R-MAT-005
Specs: `0161` cnc-output (slice 5, criteria 61 to 70), `0028` material test library, `0112`, `0146`, `0150` operation-always-has-numbers (criteria 30 to 34), `0026` machine profile, `0116` library sync
ADRs: 0054 (stored numbers), 0097 (decisions 2 to 5), 0055 (material records); an ADR for the record kind and format is for the architect
PR: none yet
