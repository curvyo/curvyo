# Machine heads and add-ons: a laser with exchangeable modules, one active, with its own limits

Status: Slice 1 Done (PR #666); slices 2 to 4 outlines (2026-12-09; Fragen 1d73 B, z75e A (customer 2026-12-10) and 908s (customer 2026-12-10, see Design) answered; architect notes `adrs.md` and UX notes `ux-notes.md` exist; every open Frage has a default; slices 2 and 3 are outlines and get criteria when they start; slice 4 gets none until ADR gy9m is accepted)
Priority: Should
Origin: Customer, 2026-12-09 (translated): "Machines can differ not only in work area (like the embroidery machine). I now have a beefier laser module for the Ortur LM3: LU3-40A. It does 40 W but can be switched to 20 W. Via the Raspberry Pi one could also set the air flow of the air pump / compressor (those are add-ons...). I could also refit the 10 W laser, which engraves a bit finer and is lighter. With the big head I would reduce the speed to e.g. 18,000. This must be representable." Everything marked **(Proposal)** is the product owner's and vetoable at the demo.

## User value

As a maker whose laser takes different modules I want to describe each head once, say which one is on the machine, and have speed limits, power and (later) line fineness follow it, so that a 40 W head is not run at the speed of the 10 W head and my numbers stay right when I swap.

**One-line meaning (Proposal, to confirm):** a *head* is one exchangeable laser module of a machine with its own optical power and limits (and an optional spot size). A power mode that is switched on the module (40 W / 20 W) is its own head entry. An *add-on* is equipment around the head (air pump, later camera, rotary, enclosure fan), not a head.

## What exists today (verified 2026-12-09)

- A laser machine profile (`curvyo-laser-core/src/machine_profile.rs`, `0026`) holds one set of values: `max_feed`, `max_power` (the controller's S range), `laser_mode`, `motorised_z`, `air_assist` (a plain bool; it writes `M8`/`M9` per block, ADR 0065, and the job gate reads it), `defaults`, `focus_pulse`, rapid and acceleration per axis, connection, work area, fixture sets. Optical watts and spot size exist nowhere.
- The profile's numbers can be read from the controller (`0174`: GRBL `$` settings fill laser mode, max power and work area; never written back).
- Embroidery profiles hold a list of work areas, the first is the default, the page picks one (`0160`); a page keeps a stored copy of its machine (`0171`).
- Materials and operations hold power in percent of the controller's S range and speed in mm/min (`0028`, `0150`: defaults from the material or from the profile). Nothing ties a number to the watts it was found with.
- Air assist is a bool; no connector output (relay, PWM) exists: `curvyo-connector-io` drives the controller over serial or TCP only.
- CNC profiles hold spindle range and tools (`0161`); no spindle swap concept.

## What other tools do

LightBurn: Device Settings holds one max speed and power; heads are separate device entries; Materials are not tied to watts. xTool Creative Space and Glowforge pick the module and then offer matching material settings. Our edge: heads inside the machine, limits that follow, nothing guessed.

## Design

- **Head (Proposal):** name (max 60 characters), optical power in W (optional, never guessed), max feed (optional). A field left empty means "the machine's value". Acceleration overrides and spot size (mm) come with the slice that reads them (spot size: slice 3, Frage 41dv; acceleration overrides: only if the customer asks, they have no criterion yet). Several heads per laser profile; the first is the default (as in embroidery work areas).
- **Active head:** chosen on the page's machine (the page's stored copy, like the embroidery work area), default is the profile's first head. A change of the active head is a change of the page's machine, undoable like any machine change (Frage 889b).
- **Modes:** a switchable power mode is its own entry, "LU3-40A 40 W" and "LU3-40A 20 W", so one concept suffices (Frage xrkb).
- **What the active head changes (Proposal):** (1) the maximum feed the job gate, the written feed clamp and the time estimate use; the effective limit is the lower of the head's feed and the machine's max feed, a head never makes the machine faster (Slice 1: the customer's 18,000 mm/min on the big head); (2) the optical watts shown in the operation's power line ("40 % of 40 W = 16 W", only when watts are known); (3) later: line interval and kerf defaults from the spot size, the test grid's default range (slice 3).
- **Materials (customer, Frage 1d73 B):** percentages stay as they are. A saved material setting remembers the watts it was set for; with another active head the job check shows a warn check (the design system has no amber) "<operation>: set for 10 W, head is 40 W." and **Scale power**, which converts the percentages (power x old W / new W, capped at 100 %); never blocks, never changes numbers silently. A setting without remembered watts, or a head without watts, shows no line. Slice 2.
- **Job prepared for another head (Frage n9jc):** the job summary names the head; a page whose active head changed after the numbers were set shows a warn check and offers to keep or scale; Send is never blocked (permit over refuse).
- **Add-ons (slice 4; Frage 908s, answered by the customer 2026-12-10: "A+B; it can also be a USB device. I would propose an installable hook for the connector."):** a list per machine; first kind **Air pump** with a settable flow (percent of its output), set per operation or per machine. An add-on is driven both ways: through the controller (`M8`/`M9` on/off, `M67`/`M68` analog flow where the firmware has an analog output) and directly from the connector's host (Linux PWM, or a USB device), by way of an **installable hook of the connector**. The hook mechanism is an extension interface and is decided in ADR gy9m (`docs/adr/gy9m-connector-hooks.md`, Proposed, `needs-customer`, `CLAUDE.md` §3); this spec does not design it. Slice 4 gets no acceptance criteria and is not built until that ADR is accepted. The existing `air_assist` bool, which already writes `M8`/`M9`, stays until then.
- **CNC and embroidery (later, not built here):** the same idea fits a spindle (name, rpm range, power) as a CNC head and nothing for embroidery (hoops were dropped, `0160`); no shared abstraction before the second family needs it (`CLAUDE.md` §6).
- **File format:** the profile record gains `heads` (empty by default) and the page's stored machine copy gains `heads` and `active_head`; the laser profile record moves to the next record format and the project gets one `format_version` bump at the final PR (architect: `adrs.md` H1, H2). Older readers do **not** ignore it: the record rejects unknown keys, so a device on an older build skips every laser record the new build writes, heads or not, until it is updated; the record is never overwritten. Existing files open unchanged: no heads means today's behaviour. Numbers are never invented: an empty field stays empty.

## Slices

- **Slice 1: heads with limits on a laser profile** (criteria 1 to 12): add, edit, delete heads; pick the active head on the page; max feed follows (acceleration overrides and spot size are not in this slice). Try: Ortur LM3 with "LU3-40A 40 W" (max feed 18,000), "LU3-40A 20 W" and "10 W" and watch the job time estimate and the speed check change.
- **Slice 2: head in the job:** watts shown, materials remember their watts, job summary names the head, warn-check mismatch with Scale power (Frage 1d73 B, n9jc); acceptance criteria are written when slice 2 starts.
- **Slice 3: spot size and test grid:** line interval and kerf defaults, test grid range (Frage 41dv).
- **Slice 4: add-ons, air pump flow** (driven through the controller and through an installable connector hook; ADR gy9m accepted 2026-12-11, Frage f7gq: A, executable hooks; an outline, criteria when it is next).

## Acceptance criteria (slice 1)

Prefix `MH`.

1. Given a laser machine in the Machines tab, then it has a **Heads** section with **Add head**; a new machine has no heads and behaves exactly as today.
2. Given Add head, then a row with name (focused), optical power in W (optional), max feed in mm/min (optional) is added; name 1 to 60 characters, power 0.1 to 1000 W, feed 1 to 24,000 mm/min (the feed type's range; the effective limit is capped at the machine's max feed, so a higher number is kept but has no effect); invalid fields are marked, no dialog.
3. Given the Ortur LM3 profile and three heads "LU3-40A 40 W" (feed 18000), "LU3-40A 20 W" (feed 18000), "Laser 10 W" (feed empty), then the first head is the default and every head shows on the page's Machine group as a pick.
4. Given a page with head "LU3-40A 40 W" active, then the job gate's feed limit is 18000 mm/min (or the machine's max feed if that is lower); given the active head "Laser 10 W" with empty feed, then it is the machine's max feed.
5. Given an operation at 24000 mm/min and the active head limit 18000, then the same speed check as today fires against 18000 (never blocking Send).
6. Given the active head changes, then the job time estimate recalculates from the new limit; the change is one undo step.
7. Given a head with empty optical power, then no watts are shown or computed anywhere; given a power it is stored as entered.
8. Given Delete on a head, then the inline delete confirm (trash, row turns soft red, press again) applies and the Machines tab offers Keep pages / Update pages; given Update pages, then a page whose active head was deleted takes the first remaining head, and a page whose machine lost its last head returns to today's behaviour; given Keep pages, then the page keeps its copy and shows "Differs from profile".
9. Given a page whose machine copy has an active head that no longer exists in the list, then the page keeps showing its stored copy by name ("Not in your machines" pattern of `0171`) and nothing is lost.
10. Given a project saved with heads and opened by the same build, then heads and the active head are intact; given a project from before this slice, then it opens unchanged with no heads.
11. Given the machine profile is synced through the library, then heads sync with it (no new sync rule); a device on an older build does not show the machine until it is updated and never overwrites the record.
12. Given the export of the job file, then it is byte-identical to today's for a machine with no heads; given a machine with an active head whose limit is lower, then feeds above the limit are written at the limit (as with the machine's max feed today, including the frame feed); in no case does the G-code carry a head name or watts (the `; Machine:` header stays the profile name).

## Tests

- Core: head record validation, default head, effective limit (head value else machine value), stored round-trip with the old fixture and a new one in `tests/fixtures/` (golden file for criterion 10).
- Job gate and estimate tests with the 18000 case and the empty-feed case (4 to 6); golden G-code equality (12).
- Frontend: Heads section rows, page pick, inline delete (1 to 3, 8); wasm session test for undo (6).

## Out of scope

- Add-ons, air flow and any connector output (slice 4); writing head values to the controller (never, `0174` Frage 546).
- Auto-detecting a head; manufacturer head catalogues; cost or lifetime of a head.
- A shared head concept for CNC spindles or embroidery before a second family needs it.
- Re-scaling existing materials in bulk (Scale power converts one setting or job at a time on the maker's press).

## What changes accepted behaviour

Nothing for machines without heads. For a machine with heads, the feed limit, the written feed clamp (so the G-code changes where a feed exceeds the head's limit) and the estimate follow the active head instead of the profile's single value; a device on an older build skips the laser records the new build writes until it is updated (never overwritten); `0026`'s profile gets the `heads` field; `0150` stays (numbers still always exist), slice 2 adds the watts reading only.

## Fragen

**Frage 889b (HEAD-WHERE): where do heads live?**
A: in the machine profile as a list, active head on the page's machine copy. B: one machine profile per head (copy the profile; works today, no new concept, limits not shared). C: a separate heads library. Recommendation: A. Default: A. (UX observation, see Frage z75e: with A a physical swap means changing the pick on every open page; the customer confirmed that on 2026-12-10.)

**Frage z75e (HEAD-MOUNTED): which head is mounted?** Answered by the customer 2026-12-10: A.
A: each page picks its head (as 889b A); one press per page. B: a "Mounted" choice per machine in the Machines tab that pages take on Update pages. Recommendation: A. Default: A (customer chose A; no "Mounted" choice per machine).

**Frage xrkb (HEAD-MODES): how is the 40 W / 20 W switch modelled?**
A: a head has power modes (nested list). B: every mode is its own head entry. C: a single "power limit" field on the head. Recommendation: B (one concept). Default: B.

**Frage 1d73 (HEAD-MATERIAL): material numbers and heads?** Answered by the customer 2026-12-09: B.
A: nothing changes, percentages stay. B: settings remember the watts; a mismatch shows a warn check with Scale power. C: material entries are tagged per head. Recommendation: B in slice 2. Default: A until slice 2 (customer chose B, built in slice 2).

**Frage n9jc (HEAD-JOB): a job prepared for another head?**
A: warn check, keep or Scale power, never blocks. B: silent. C: blocks until confirmed. Recommendation: A. Default: A.

**Frage 41dv (HEAD-SPOT): is the spot size used?**
A: not at all. B: optional field; when set it is the default line interval and kerf suggestion and the test grid range. C: B plus automatic line interval for every image. Recommendation: B in slice 3. Default: A until slice 3.

**Frage 908s (HEAD-ADDONS): how is an add-on such as the air pump driven (slice 4, own ADR, after the heads)?** Answered by the customer 2026-12-10: "A+B; it can also be a USB device. I would propose an installable hook for the connector." Meaning: both the controller route (B) and a connector-host route (A, widened to PWM or a USB device), the host route by an installable hook; mechanism in ADR gy9m, Proposed.
A: Linux PWM through sysfs, written by the connector on the Raspberry Pi (`[addons]` in `connector.toml`, flow in the job or a message; no new dependency, Linux only). B: through the controller only: `M8`/`M9` on/off as today, analog flow by `M67`/`M68` where the firmware has an analog output (grblHAL); no connector hardware. C: a separate network device (e.g. an ESP relay) with its own protocol and pairing. Recommendation: B for on/off (already built), then A for flow. Default: B (nothing new is built). Customer: A and B, host route by an installable hook (ADR gy9m).

## Links

Requirements: R-MFG-014 (new), R-MFG-001
Depends on: `0026`, `0171`, `0174` (reads controller settings), `0150`
UX notes: `ux-notes.md`; architect: `adrs.md`
Related: `0028` and `0112` (materials, test grid), `0160` (work areas as a list), `0161`, `0064`
PR: -
