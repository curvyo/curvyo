# CNC materials: a material holds a cutting-speed range and a feed-per-tooth range; the app calculates spindle speed and feed for the cutter in hand

Status: Done (PR #639). The model first built in PR #639 was rejected by the customer on 2026-12-08; this file is rewritten to his model and #639 was rebuilt to it. Slice 1 below replaces slices 1, 1b and 3 of #639; slice 2 is not built. Fragen qs7z, 3s83, mfg9 and 9cw9 are **superseded by the customer's model of 2026-12-08** (xrad stays answered A, see the end); new Fragen ak9h (constants of the diameter rule), 16j2 and 0twa are **answered A by the customer on 2026-12-08** (see the end).
Priority: Should
Origin: Customer (2026-12-07, translated: "CNC machines also still need materials for feeds and speeds / depth of cut"), model corrected 2026-12-08 (quoted under "Customer model"). Everything marked **(Proposal)** is the product owner's and vetoable at the demo. Builds on `0161` (cnc-output, slice 5 criteria 61 to 70, amended below), `0028`, `0150`, ADR 0097, `b2jm-cnc-operations`.

## User value

As a maker who mills MDF on Monday and acrylic on Tuesday, on whatever mill and with whatever cutter I have, I want to pick a material and a cutter and get the spindle speed and feed the app calculates for them, with one "safe range" slider that moves the pick between careful and bold, so that I do not look up tables or do the arithmetic, and see why a number is what it is when my spindle or my feed limit cannot do what the material wants.

**What other tools do.** Fusion 360 computes feed from chip load and spindle speed per tool and material; VCarve and Carbide Create ship a material table with fixed feed and pass depth per tool class; Estlcam keeps feeds the maker types. None of them shows a cutting-speed and chip-load range and lets the maker slide through it. **We do better (Proposal):** the material is machine- and cutter-independent data (a table book entry), the app does the arithmetic for the actual cutter and the actual spindle, every number shows its source and its reason, and a limit of the machine is explained, never applied silently.

## Customer model (2026-12-08, translated faithfully)

"No, that is not how I imagined it. The mill I have access to does 2,000 to 24,000 rpm. We do not bind ourselves in code to machines and cutters. We store cutting speed and feed per tooth. Both have ranges and we take a conservative setting. Cutters can have 1 to x teeth and we know the diameter. They can be spiral (upcut or downcut) or straight. There are also cutters without a centre cutting edge. I want us to calculate ourselves and propose the optimum, with a slider for the 'safe range'. If you go too slowly at too many rpm it starts to burn; if you go too fast at too few rpm a lot tears out. The depth of cut is then pragmatism. For V-carving we often simply have to cut at full depth because otherwise it looks bad." Followed by his table book (the nine rows of criterion 3) and: "Spindle speed n = v_c x 1000 / (pi x d); feed v_f = n x z x f_z." On stainless: "feed as constant as possible, cut, don't rub. But that really needs the user... we can make the value range comfortable to set and make a good help page."

## What exists today (reading of the code and specs, 2026-12-08)

- `0161` slice 5 (Done): a tool holds a Feeds table with a Default row and material rows typed by name; a page has one Material pick; typed feed and plunge on an operation are overrides. **Unchanged** (criterion 6 keeps its place in the order of sources).
- `curvyo-cnc-core/src/tools.rs`: `Tool` has `kind` (Flat, Ball, V-bit, Drill), `diameter`, `flutes` (`Flutes`, 1 to 8, but `ToolKind::has_flutes` is false for V-bit and Drill and the material code uses a fixed `V_BIT_FLUTES = 2`), feed, plunge, rpm, step-down. No flute form, no centre-cutting flag.
- `curvyo-cnc-core/src/profile.rs`: the profile has `spindle_max` (`$30`) only, no minimum; `max_rate` per axis is the feed limit.
- Built entries (`0161` criteria 36, 52, 138): Profile and Pocket (offset rings) enter by **straight plunge**; Pocket clearing Plunge and Drill plunge by definition; V-carve runs its V-bit down along the medial axis in passes of the tool's step-down (criterion 52), Max depth default 3 mm, capped by the bit's cutting length (slice 12, criteria 133 to 135). **There is no ramp or helical entry** (`0161` Out of scope, slices 3 and 4; `0161` criterion 143 says a flat mill that is not centre-cutting "is not known to the app" and makes no check). Ramp entry is a per-operation matter of `b2jm`.
- PR #639 (unmerged, built to the rejected model): `material.rs`, `material_feeds.rs`, `material_checks.rs`, `material_file.rs`, `material_starters.rs`, units `ChipLoad`, `CuttingSpeed`, `PlungePct`, `DepthPct`, a Materials group with per-kind rows, five estimate starters.

## Changes to what was built (PR #639) - the implementer deletes these in the same PR

The rebuild is made on top of #639 and removes, in the same commits (no dead code left, `CLAUDE.md` memory rule "clean dead code in the same PR"):
- **Per-tool-kind rows:** the four rows (Flat, Ball, V-bit, Drill) of a material, their per-kind derivation, the "has no Ball end mill row" and "row is incomplete" check lines, the empty-row deviation, and the row-add buttons in the Materials group. A material is one flat record.
- **Spindle-speed mode:** the material-side Spindle speed field, the Spindle/Cutting-speed two-way switch, and with them `ChipLoad`, `PlungePct`, `DepthPct` and the percent-of-diameter step-down and step-over fields. `CuttingSpeed` stays as a range unit; a feed-per-tooth newtype replaces `ChipLoad`.
- **Material step-over:** a Pocket's step-over is no longer read from a material (old criterion 17); it stays the typed option, default 40 %.
- **The five estimate starters** (MDF, Plywood, Softwood, Hardwood, Acrylic, the 12,000 rpm / 500 mm/min test, `cnc_starters.json`, the "Starting point: test on scrap" mark, the About intro sentence about estimates) and the technical-debt row that records them as unverified. They are replaced by the nine table-book materials of criterion 3; **their values are the customer's own and are no longer estimates**, so the words "estimate", "starting point" and "unverified" disappear from code, About page, docs and technical debt.
- **`V_BIT_FLUTES` and `has_flutes`:** gone; every cutting kind has a flute count (criterion 7).
- The record format of kind `cnc` (format 8, `material_file.rs`) and the project's `cnc_page_v106` material copy change shape: the architect decides whether #639's unmerged numbers are rewritten or reused (nothing of #639 is merged, so no migration is needed; the final `format_version` is assigned at the PR).
- What stays: the record kind `cnc` in `materials/` (Frage xrad A), the library group with add, Duplicate, rename, armed trash, the page's Material pick and its stored copy, the Source line, warn-never-clamp, the (i) buttons and the About page.

## Words (shown in the UI)

- **CNC material:** a named record: cutting-speed range, feed-per-tooth range, a free note. Not tied to a cutter kind or a machine.
- **Cutting speed (v_c, m/min):** how fast the cutting edge moves through the material. **Feed per tooth (f_z, mm):** how much material each tooth takes per turn (also called chip load).
- **Safe range:** the slider (criterion 12) that places the pick inside both ranges.
- **Source:** where an operation's number comes from, shown on its row: Typed, Tool (the tool's own material row), Material (calculated), Default.
- **Reason:** the one short line that says why a calculated number is not the plain pick (criteria 13 to 16).

## The material (Slice 1)

1. Given a CNC material, then it holds: a **name** (1 to 40 characters), **Cutting speed min and max** (m/min, 1 to 2,000, whole numbers, min at most max), **Feed per tooth min and max** (mm, 0.001 to 2, three decimals, min at most max) and a **Note** (free text, at most 200 characters, shown beside the ranges, no function). Nothing per cutter kind, nothing per machine. A value outside its range or a min above its max is refused with the range in the text; nothing is clamped silently (as `0161` criterion 4).
2. Given the library, then a CNC material is a record `materials/<uuid>.json` of kind `cnc` (ADR 0097 decision 4, Frage xrad A: separate from the laser's records, each page kind lists its own), synced as `0116`; a record of a newer format reads as "Newer version" and is left untouched.
3. Given the **starter materials**, then nine read-only materials are built in, with exactly these numbers (customer's table book, 2026-12-08; units m/min and mm per tooth), in this order:

   | Material | v_c min-max | f_z min-max | Note (the customer's words) |
   |---|---|---|---|
   | Softwood | 300-500 | 0.025-0.1 | |
   | Hardwood | 200-450 | 0.02-0.09 | |
   | MDF / HDF | 250-500 | 0.05-0.6 | |
   | Plywood / chipboard | 250-500 | 0.05-0.3 | |
   | Acrylic | 200-500 | 0.03-0.1 | best with a single-flute cutter and compressed air or minimum-quantity lubrication |
   | Brass | 120-250 | 0.02-0.06 | |
   | Copper | 80-180 | 0.015-0.04 | 1 or 2 flutes and minimum-quantity lubrication |
   | Steel (various) | 50-120 | 0.01-0.05 | rough values; fine tuning is the user's business |
   | Stainless steel | 40-80 | 0.01-0.03 | feed as constant as possible: cut, do not rub; needs the user's judgement |

   The source line shown on a starter and on the About page is **"customer's table book, 2026-12-08"**. They are listed first in the Materials group and in the page's Material pick, Duplicate makes an own editable copy (the starters themselves are never edited or written to the library), an own record of the same name beats a starter in the pick. Their values are plain data in `curvyo-cnc-core` pinned by a golden (`cnc_starters.json`), changed only in a release. They are the customer's values: no "estimate" or "test on scrap" mark, no technical-debt row. **(Proposal)** The Note is shown, never turned into a check; the About page repeats the per-material advice (criterion 21).
4. Given the Materials group, then it lists the starters and the own materials, with add (empty or Duplicate), rename in place, unfold to edit the six numbers and the Note with the tab's committed fields, armed trash (`0081`); a new empty material starts as a copy of a neutral wood row **(Proposal: Softwood's numbers)** so it is never half-empty. No hint line (the customer's rule: no hint labels by default).
5. Given a cutter, then the Tools tab's rows show the calculated numbers for it (criterion 11) wherever a tool of the page is shown, and a material's unfolded row shows, beside the ranges, the spindle speed and feed it gives for the first tool of the page at the slider's position ("= 24,000 rpm, 2,943 mm/min for Flat 3.175 mm") so the maker sees the result without a calculator.

## The cutter (amends `0161` criteria 4, 35, 48, Slice 1)

6. Given a tool of any kind, then it has **Flutes** 1 to 8 (V-bit and Drill included; default 2 on every existing tool, a stored tool without the key reads as it did). A drill's flutes only enter the feed calculation like any other cutter's.
7. Given a Flat, Ball or V-bit tool, then it has a **Flute form** (Straight, Spiral upcut, Spiral downcut; default Straight on every existing tool; a Drill has none) and **Centre cutting** (yes or no; default yes on every existing tool and always yes on a Drill; a Ball and a V-bit are centre-cutting by their shape, the switch is shown on a Flat end mill only **(Proposal)**). Stored on the tool record; a newer or missing key reads as the default.
8. Given **Centre cutting = no**, then a straight plunge cannot start the cut: given an operation that enters by straight plunge with such a tool (every built Profile, every Pocket ring, Pocket Plunge clearing, `0161` criteria 36, 138), then the output group shows the warn check "Flat 6 mm has no centre cut: pre-drill or start off the part." (61 characters, at most 70, one line per tool; Export is not blocked, as `0161` criterion 64; the job is written as it is; the first wording of this criterion was 73 characters, architect finding 1). A ramp or helical entry does not exist in the built operations (`0161` Out of scope); when `b2jm` builds a ramp entry, a tool without a centre cut uses it and the check does not fire for an operation with a ramp. A **Drill operation with a flat end mill** plunges straight and fires it (architect finding 11); a Drill tool, a Ball, a V-bit and a V-carve (the V tip starts at the surface) never fire it. Test: Flat 6 mm, Centre cutting off, one Profile: the line shows; the same tool with Centre cutting on: no line.
9. Given **Flute form**, then the tool row shows it and the About page explains it in plain words: a **spiral upcut** lifts chips out of the cut (clears deep slots, can lift the top face and tear out the top edge), a **spiral downcut** presses chips down (clean top edge, can pack chips in a deep slot and overheat the bit), a **straight** flute pushes neither way (a neutral choice, rougher finish). A warn check fires only where it matters, one line per tool, never blocking, at most 70 characters **(Proposal)**: a **Spiral downcut** tool on a Pocket or Profile deeper than 2 x its diameter ("Downcut 3 mm: chips pack at this depth.") and a **Spiral upcut** tool with a Profile or Pocket that cuts through a sheet ("Upcut 3 mm may lift the top face of a sheet." only when the item is cut through, depth at least the stock thickness if a stock exists (`0161` slice 11), otherwise not shown). No number (feed, spindle speed, depth) is derived from the flute form: no defensible rule is known, and the customer asked only for the form to be known.
10. Given the machine **profile**, then it has a **Spindle minimum** and a **Spindle maximum** (rpm, whole numbers: the minimum 0 to 100,000, the maximum 1 to 100,000, the minimum at most the maximum, equal is accepted; the first wording "1 to 100,000, minimum below maximum" contradicted the built-in router's minimum of 0 and the equal-limits edge test, architect finding 3), set by the user in the profile editor (GRBL `$31` and `$30` named in the label **(Proposal)**), and the feed limit as today (`max_rate`). **Nothing is hard-coded to a machine:** the built-in Generic GRBL router keeps its present maximum and gets a minimum of 0 rpm (never limits), so no existing job changes; the customer's mill is made by typing 2,000 and 24,000. A stored profile without a minimum reads as 0. The G-code writes the number as it is (GRBL clamps itself).

## The calculation (Slice 1)

Pure functions in `curvyo-cnc-core` (criterion 22), no document, no clock, no I/O.

11. Given a material, a tool of diameter d (mm, a V-bit's diameter at its top, `0161` criterion 48) and z flutes, a machine profile and the **safe-range position p** (0 to 100 %, criterion 12), then the numbers are, in this order, each rounded only where stated:
    1. The **f_z window of this cutter** (criterion 17): the material's range cut to a band proportional to d.
    2. **v_c** = v_c,min + p x (v_c,max - v_c,min); **f_z** = window low + p x (window high - window low). One p drives both.
    3. **n = v_c x 1000 / (pi x d)**, then **limited to the profile's spindle range** [min, max] and rounded to a whole rpm. The S word is that n.
    4. **v_f = n x z x f_z** with the limited n (so the chip per tooth stays what step 2 picked), rounded to a whole mm/min, then **limited to the profile's feed limit** (the lowest `max_rate` of the axes the move uses; as built).
    5. **Plunge** = 40 % of v_f, whole mm/min, a typed override on the operation as today **(Proposal: the old per-material plunge percent is gone; 40 % matches the built-in tool's 300/800)**.
    The operation also shows the **actual** cutting speed and feed per tooth that result from steps 3 and 4 (v_c' = n x pi x d / 1000, f_z' = v_f / (n x z)).
12. Given the **safe-range slider**, then it is one control with the position 0 % (most conservative: lowest cutting speed and lowest feed per tooth of the material) to 100 % (the top of both ranges), steps of 5 %, **default 25 % (Proposal, Frage 16j2)**: the very bottom of the feed range is where a tooth rubs instead of cutting and the edge burns (the customer's words), so the default stays conservative but clear of the floor. It lives **on the page next to the Material pick** (one position for the page) and an operation may override it with its own position (Reset returns to the page's; undo step "Safe range"). It is saved with the page and the operation, and shown as a percent with the two numbers it gives ("25 %: 313 m/min, 0.061 mm"; 312.5 shows as 313, half up, architect finding 6) and the **f_z window it used** ("window 0.050 to 0.095 mm for 3.175 mm") in the same row.
13. Given a calculated n below the spindle minimum or above the maximum, then n is set to that limit, v_f is calculated with it (criterion 11 step 4), and, when the cutting speed v_c' it really cuts at (whole m/min, half up) is **outside the material's range**, the operation row shows the **Reason** line, at most 70 characters: "Spindle-limited: cutting speed 239 m/min, below the material's range." (69 characters; "above" when the minimum raised it). When n is limited but v_c' stays inside the range (Acrylic 3.175 mm: 239 m/min inside 200 to 500) no line shows (architect finding 4; the first wording of the line was 72 characters, finding 1). Export is not blocked; the output group carries the same line **(as warn)**. Nothing else is changed to hide it: the burn-versus-tear-out explanation (too slow at too many rpm burns; too fast at too few rpm tears) is in the About page, not in a label.
14. Given a v_f above the feed limit, then v_f is the limit, f_z' = v_f / (n x z) falls, and the row shows "Feed-limited: machine allows 2,000 mm/min." A plunge above Z's maximum rate is limited to it and the row shows "Plunge-limited: Z allows 500 mm/min." (architect finding 9); a drill's plunge is its v_f = n x z x f_z (finding 8); v_f is at least 1 mm/min. When f_z' is below the cutter's f_z window low end, then the output group adds the warn "Feed per tooth 0.042 mm is under the window: rubbing and burning risk." (at most 70 characters, never blocking). Given a tool whose own typed feed or spindle speed is used (Source Tool or Typed), then no calculation and no Reason line apply (typed numbers are never second-guessed, only the machine-limit warns of `0161`/#639 stay).
15. Given the **worked examples** (the tests, a 2,000 to 24,000 rpm spindle, no feed limit unless stated, position 25 %, diameter rule of criterion 17 option A, 3 % of d), then:

    | Case | v_c | f_z window -> pick | n | v_f | Reason line |
    |---|---|---|---|---|---|
    | MDF, 3.175 mm, 2 flutes | 312.5 | 0.050-0.0953 -> 0.0613 | 31,330 -> **24,000** | **2,943** mm/min | Spindle-limited: cutting speed 239 m/min, below the material's range. |
    | MDF, 6 mm, 1 flute | 312.5 | 0.090-0.180 -> 0.1125 | **16,579** | **1,865** mm/min | none |
    | Acrylic, 3.175 mm, 2 flutes | 275 | 0.0476-0.0953 -> 0.0595 | 27,570 -> **24,000** | **2,858** mm/min | none (239 m/min is inside 200 to 500) |
    | Acrylic, 6 mm, 1 flute | 275 | 0.090-0.100 -> 0.0925 | **14,589** | **1,349** mm/min | none |
    | MDF, 3.175 mm, 2 flutes, feed limit 2,000 | as row 1 | as row 1, falls to 0.0417 | 24,000 | **2,000** | Spindle-limited, and Feed-limited; plus the rubbing warn (0.042 under the window's 0.050) |
    | Stainless, 25 mm, 2 flutes | 50 | 0.030-0.030 -> 0.030 | 637 -> **2,000** | **120** mm/min | Spindle-limited: cutting speed 157 m/min, above the material's range. |

    Edge tests: the tool's diameter is at most 25 mm (`ToolDiameter`), so the first wording's 50 mm cutter in stainless (n = 318 rpm, 314 m/min) is the 25 mm row above (architect finding 2); MDF 6 mm with one flute on a 0 to 100,000 rpm spindle gives n 13,263 and v_f 1,194 at 0 % and n 26,526 and v_f 4,775 at 100 %; a spindle minimum of 0 and a maximum equal to the minimum are accepted; a feed that rounds to 0 mm/min is 1 mm/min.
16. Given an operation of Source **Material**, then it shows spindle speed, feed and plunge as read-only numbers with the Source, the Reason line when one applies, and the typed override fields as today (Feed and Plunge editable with Reset; Spindle speed is shown, **(Proposal)** also overridable with a typed value now, since the spindle is no longer a material number the maker cannot reach otherwise); the order of sources is Typed, then the tool's own material row (`0161` criterion 63, unchanged), then Material (calculated), then the tool's Default row.
17. Given the **diameter rule (customer, 2026-12-08: "f_z must somehow be limited by the cutter diameter", and "at 0.05 the cutter might already be burning"; decided, the constants are Frage ak9h)**, then the feed per tooth depends on the cutter diameter in **both directions**: the material's f_z range is the span over all cutter sizes, a small cutter sits at its low end and a large one at its high end, because the high end breaks a small cutter and the low end rubs and burns on a large one. **(Proposal, vetoable)** One pure function `fz_window(material, d)` with two named constants, `FZ_BAND_LOW = 1.5 %` and `FZ_BAND_HIGH = 3 %` of the diameter (the band is proportional to d, so no separate reference diameter is needed; 3 % of d is the usual hard-wood and plastics upper figure, 1.5 % of d the lowest that still makes a chip):
    - high = min(material max, 3 % x d); low = max(material min, 1.5 % x d); if low > high then low = high (the window is one point: the cutter's band wins over a material range that does not reach it, and a large cutter in a material whose maximum is small sits at that maximum);
    - the slider (criterion 12) moves inside [low, high]; the row shows the window ("Window 0.050 to 0.095 mm for 3.175 mm") and **no Reason line**, because the window differs from the material's range on every row of criterion 15 (architect finding 5, UX M2);
    - the function, its two constants and a table of windows are on the About page.
    Worked windows at p = 25 % (f_z in mm; the tests):

    | d | MDF/HDF (0.05-0.6): window -> pick | Hardwood (0.02-0.09): window -> pick |
    |---|---|---|
    | 1 mm | 0.030-0.030 -> 0.0300 (material min 0.05 would be 5 % of d) | 0.020-0.030 -> 0.0225 |
    | 3.175 mm | 0.050-0.0953 -> 0.0613 | 0.0476-0.0900 -> 0.0582 |
    | 6 mm | 0.090-0.180 -> 0.1125 | 0.090-0.090 -> 0.0900 (band starts at the material max) |
    | 8 mm | 0.120-0.240 -> 0.1500 | 0.090-0.090 -> 0.0900 |
    | 12 mm | 0.180-0.360 -> 0.2250 | 0.090-0.090 -> 0.0900 |

    Edge tests: p = 0 % and 100 % give the window ends; the function never returns a window outside [1.5 % x d, 3 % x d] except the material's own maximum when the band lies above it, and never one above the material's maximum; both the material min above max and d outside the tool's range are refused earlier (criteria 1, `0161` criterion 4).
18. Given **depth per pass (Proposal, Frage 0twa, default A)**, then, **while the Source is Material** (otherwise every earlier job and golden would change, architect finding 7), the default step-down is **50 % of the cutter diameter** in whole micrometres, half up (3.175 mm: 1.588 mm, shown 1.59; 6 mm: 3 mm; at least 0.1 mm), a typed number on the operation or tool overrides it as today (`0161` criterion 8: equal steps, the last at exactly -d). It does not come from the material and not from the slider. The About page says metals need a smaller value and the maker types it.
19. Given a **V-carve** operation on a Source of Material, then its default step-down is its **Max depth** (full depth in one pass, default 3 mm, `0161` criterion 52 and 133), because "otherwise it looks bad" (customer); the maker may type a smaller step-down and gets passes of `0161` criterion 8; the V-bit's cutting length limit (`0161` criteria 133 to 135) is unchanged. V-carve roughing with a flat tool stays in `b2jm`.
20. Given a page, then it stores the Material pick and the slider positions, a copy of each used material (name, ranges, note) refreshed on every save while the library has it, shown as "Not in your library" with Save to library when missing, never converted on read (as `0150`, `0161` criterion 65); an old project opens with the same numbers, silently; the `format_version` is assigned at the final PR, with the golden `cnc_page_v<N>.curvyo` gaining a page on a material with an operation that has its own slider position and a tool with flute form and centre-cutting off, and a damaged variant (range min above max, unknown flute form, spindle minimum above maximum read as 0).

## About CNC materials and the (i) buttons (Slice 1)

21. Given the **(i)** button (Lucide `Info`, 28 px, kept from #639: accessible name "About cutting speed" / "About feed per tooth" / "About safe range"), then it sits beside the Cutting speed range, the Feed per tooth range, the Safe range slider and the Flute form field and opens the **About CNC materials** page at that entry (a tab of the Properties strip, in the tree only while a CNC page is active, never switching by itself; `docs/design-system.md` like the Trace info page). No other (i) and no tips (the customer's no-hint-label rule is lifted for these deliberate buttons only). The page is a definition list with entries for **Cutting speed**, **Feed per tooth**, **Spindle speed**, **Feed**, **Safe range**, **Flute form and teeth**, **Centre cutting**, **Depth per pass** and **Materials**; it contains:
    - the two formulas n = v_c x 1000 / (pi x d) and v_f = n x z x f_z with the worked numbers of criterion 15, and the diameter rule with its two constants and the window table of criterion 17;
    - what the slider does (one position in both ranges, 0 % careful, 100 % bold, the default 25 % and why);
    - **burning versus tear-out**, in the customer's words: too slow a feed at too many rpm and the tooth rubs instead of cutting, the edge heats and burns; too fast a feed at too few rpm and the tooth takes too big a bite and the surface tears out;
    - what a spindle limit and a feed limit do (criteria 13, 14) and that the app shows the actual cutting speed and chip load when they do;
    - one paragraph per starter material with its note: acrylic (single flute, compressed air or minimum-quantity lubrication), copper (1 or 2 flutes, minimum-quantity lubrication), stainless (constant feed, cut do not rub), steel (rough values, fine tuning is the user's business), brass; and that **metals need the user's judgement** (cooling, rigidity, small depth), the app proposes a comfortable range and does not decide;
    - flute form and centre cutting as criteria 8 and 9;
    - the source of the starters: "customer's table book, 2026-12-08".
    The strings live in one frontend text file and a test compares them with `docs/cnc-materials.md` (as `traceText.ts`).

## Tests and budgets (Slice 1)

22. Given `curvyo-cnc-core` as a `*-core` crate, then the calculation (criteria 11 to 17), the order of sources (16) and the checks (8, 9, 13, 14) are pure functions of the material, the tool, the profile and p, tested without a document, one test per row of criterion 15 and per edge named there.
23. Given thread CPU time (`CLAUDE.md` §5), switching the page's Material or moving the slider on a page with 1,000 Profile items rebuilds the job's numbers within 50 ms (`0161` criterion 70's budget); the Materials group with 200 materials opens within 50 ms.
24. Given the golden files, then `cnc_grbl_material_derived.nc` (a Profile on MDF with a tool without its own row: feed, spindle speed and pass depths calculated; and one on a spindle-limited tool) runs on the virtual GRBL to its end, passes the connector's line check, and every earlier golden is unchanged with no material picked.

## Slices (each ends in something the customer can try)

- **Slice 1, records, calculation, starters and About** (criteria 1 to 24): make or pick MDF, pick a cutter with flutes and flute form, set the machine's 2,000 to 24,000 rpm, move the safe-range slider and watch spindle speed and feed change with their reason, export and read `S` and `F` in the file, open the About page through the (i) buttons. Replaces #639's slices 1, 1b and 3; the rebuild deletes what the section "Changes to what was built" lists.
- **Slice 2, per-operation material (Proposal):** an operation may have its own material pick (default "Page's material", `0150` criterion 33's "Mixed" on the page pick) and its slider override is the one slice 1 already has. Needs slice 1.
- **Later:** a feed test (a row of slots at rising feed per tooth, the maker marks the one that worked); a ramp entry check tied to `b2jm`.

## Out of scope

- Per-machine or per-cutter-kind material records, cutter material scaling (HSS or carbide), tool wear, cutting force, power or rigidity calculation, coolant control (the Note is text only).
- Deriving anything from the flute form (criterion 9).
- Ramp or helical entry (`b2jm`; criterion 8 only warns).
- A material step-over (the Pocket's step-over stays typed, 40 % default) and a material plunge percent.
- Converting the tools' own material rows into materials, stock objects (`0161` slice 11), cutting data read back from a connector (`E12`).
- Metals beyond the table-book rows; the About page says they need the user.

## Questions for the customer

**Frage ak9h (CNC-FZ-KONSTANTEN) - answered A (customer, 2026-12-08): The feed per tooth of a cutter is the material's range cut to a band of 1.5 % to 3 % of its diameter (criterion 17, decided by you). Are these two numbers right?**
- A: 1.5 % and 3 % of the diameter (3.175 mm: 0.048 to 0.095 mm per tooth; 6 mm: 0.09 to 0.18; 12 mm: 0.18 to 0.36).
- B: 1 % and 2.5 % (more careful: 3.175 mm: 0.032 to 0.079; 6 mm: 0.06 to 0.15).
- C: you give two other numbers.
Recommendation: A (3 % of d keeps small cutters under their breaking point and 1.5 % stays above the rubbing floor; they are two named constants, so a change is one line and one test). Default if unanswered: A.

**Frage 16j2 (CNC-SLIDER-START) - answered A (customer, 2026-12-08): Where does the safe-range slider start, and where does it live?**
- A: default 25 % (careful but off the bottom of the ranges), one position on the page next to the Material pick, an operation may override it.
- B: default 0 % (the very lowest speed and feed of both ranges), otherwise as A.
- C: the slider on every operation only, no page position.
Recommendation: A (the bottom of the feed range is where cutters rub and burn). Default if unanswered: A.

**Frage 0twa (CNC-ZUSTELLUNG) - answered A (customer, 2026-12-08): How deep is one pass when you have not typed it?**
- A: 50 % of the cutter diameter for every material, typed value overrides; V-carve cuts at full Max depth in one pass (criteria 18, 19).
- B: as A, but a material may carry its own optional "depth per pass, % of diameter" (a seventh field), so brass, steel and stainless can ship with a smaller number (the starters would then need numbers you have not given us).
Recommendation: A (you said pragmatism; metals are for the maker's judgement, stated on the About page). Default if unanswered: A.

**Closed, superseded by the customer's model of 2026-12-08:** Frage qs7z (starters sized for a 12,000 rpm router: replaced by the nine table-book materials of criterion 3), Frage 3s83 (starters as marked estimates: the values are now the customer's, no estimate), Frage mfg9 (material keyed by tool kind: a material has no per-kind data), Frage 9cw9 (machine limits: the profile now has a spindle range; its answer A, warn and never clamp silently, is kept as criteria 13 and 14). Frage xrad (separate `cnc` records in `materials/`) stays **A** (customer-neutral default, nothing changes).

## UX notes

See [ux-notes.md](ux-notes.md) (rewritten 2026-12-08 for criteria 1 to 21).

## Links

Requirements: R-MFG-CNC-010 (new, to be reworded to the range model), R-MFG-CNC-009, R-MFG-CNC-001, R-MAT-001, R-MAT-005
Specs: `0161` cnc-output (slice 5, criteria 61 to 70; amended by the section "Amendment 2026-12-08 (hhhm)"), `b2jm-cnc-operations`, `0028` material test library, `0150` operation-always-has-numbers, `0026` machine profile, `0116` library sync
ADRs: 0054 (stored numbers), 0097 (decisions 2 to 5), 0055; `adrs.md` (MR1 to MR13)
PR: #639 (unmerged, rebuilt to this model)
