# Safety notices: a short checklist in the side panel before a machine starts, confirmed once, hidden when the maker says so

Status: Slice 1 Done (PR #666); slices 2 to 4 Ready (2026-12-09; Fragen hrfc B, 0mzd A and zbq9 B answered, zbq9 by the customer 2026-12-10; architect notes `adrs.md` and UX notes `ux-notes.md` exist; every open Frage has a default)
Priority: Should
Origin: Customer, 2026-12-09 (translated): "Safety notices: shown smartly before starting, concisely, in the side panel; one must confirm them there, until one ticks that one does not want to see the warning any more." He supplied two German example texts (laser, CNC milling) and wrote: "The texts are only examples; they should be so clear that one can read them as a checklist and get the most important points at a glance. They must be in English as long as we have no i18n." Everything marked **(Proposal)** is the product owner's and vetoable at the demo.

## User value

As a maker I want the important safety points shown briefly and clearly right before the machine starts, and to be able to say "I know this" once, so that the warning is read when it matters and does not become noise.

**One-line meaning (Proposal):** a *safety notice* is a short checklist for one machine family, shown inline in the side panel before the machine does something dangerous (job start, laser-on frame); confirming it is part of the start press; a tick hides it on this device until the text changes or the maker turns the notices back on with a switch.

For a maker's laser the notice appears in the app whose press is the last before the machine moves. The condensed texts of this file replace the customer's examples; the customer accepted them with one added laser line (Frage zbq9 B, 2026-12-10).

## What exists today (verified 2026-12-09)

- Start paths: the Output group's **Send to machine** with its armed press, first press arms, second sends and starts (`0134`, `frontend/src/components/panel/SendToMachine.tsx`, `OutputGroup.tsx`); Start, Frame, Home, jog and the focus pulse in Machine controls (`0118`; Frame moves with the laser off, `0118` criterion 9; a laser-on Frame comes with frame power in `0140`, Draft); Export of a job file (`0029`). None shows a safety text.
- Job checks exist (`0029`, `0174`: gate rows) but they are about the job, not about safety.
- No About or Help panel with static texts exists in `frontend/src/components` (checked 2026-12-09); the Machines tab is where machine-related device settings live.
- App-install settings kept on the device, outside the project file, exist as local settings (for example `machinesTabMemory.ts`); the library can sync (`0134` library sync, ADR 0101), which is data leaving the machine and therefore a customer decision.
- Only laser and CNC are described by the customer; plotter and embroidery have none.

## Design

- **Where (Proposal, Frage hrfc):** inline in the Output group of the side panel. The press of Send to machine that today would arm (the next press sends and starts) opens the checklist in place of the Export and Send row; there is no armed Send in between. Its confirm button is "Confirm and start" and sends and starts in one action. No dialog, no toast, no tooltip. Export of a job file shows nothing (nothing moves). Slice 2 adds the Start in the Machine controls (the block grows upward above the toolbar so Stop stays visible).
- **No timeout (UX SU5):** the 4 s arming time of `0134` does not run while the checklist shows; it closes on Cancel, Escape, a pointer press outside, focus leaving, the job changing or Send no longer being possible, and then sends nothing.
- **Frame and the focus pulse:** today no Frame has the laser on, so a Frame shows no notice (a CNC Frame never does). **Frame covers the Start (customer, Frage hrfc B)** waits for `0140` (frame power); the rule then is: a confirmation at a laser-on Frame also counts for the Start that follows on the same machine in the same app session, until that machine's job ends or its connection changes (reconnect, other machine, app closed). The **focus pulse** (`0118` criterion 35, when the profile's pulse is on) is the one laser-on action outside a job today; **(Proposal)** it shows the same notice once per Focus point mode: one confirmation covers every pulse until the maker leaves the mode (slice 2).
- **Switch (customer, required, slice 1):** a **Safety notices** row at the end of the Machines tab lists the families with a "Show before starting" switch (turning it on removes the tick; turning it off stores the tick like the block's own tick) and an expandable read-only view of the text; place per Frage cqw4 default A. A tick must never ship without a way back, so the switch is part of slice 1.
- **Confirm (Proposal):** one button for the whole checklist (no per-item ticks: the list is for reading at a glance); beside it a tick "Don't show this again", unchecked on every open and stored only on Confirm. Confirming without the tick means the notice returns next time; with the tick it does not appear again for this family on this device.
- **Scope of the tick (Frage 6aa3):** per machine family (laser, CNC), per device, stored in the webview's local storage (`localStorage`), never in the project file, never in the library and never synced (Proposal). In the browser build local storage belongs to the origin, so the tick holds per browser and connector address, and a private window shows the notice every time; storage that cannot be read means the notice is shown.
- **New version of a text:** each text has a version; a tick is stored with the version it was given for, so a changed text shows once more (Frage gnxz).
- **Never a gate on files:** the notice is about the physical start. It does not change the job, the gate, the G-code or what is sent. Starting from the machine's own panel, `curvyoctl confirm-start` or Enter at the host under `--require-local-start` bypass it and are out of scope.
- **Style:** one line per hazard: a bold hazard word with its period, then one or two short imperatives; no consequence lines, no icons beyond one warning glyph in the heading, no tooltips. At most 8 hazard lines per family and 70 characters per line; the two fixed lines below them are exempt.

## Texts (English; condensed from the customer's examples, product owner and UX; Frage zbq9 B, answered 2026-12-10)

### Laser: heading "Laser safety"

1. **Beam.** Never look into the beam or its reflections.
2. **Glasses.** Wear glasses rated for your laser, also when framing.
3. **Lid.** Keep covers and the lid closed while it runs.
4. **Fire.** Never leave it running. Stop at the first flame.
5. **Extinguisher.** Keep an extinguisher or fire blanket within reach.
6. **Fumes.** Run extraction for the whole job. Do not breathe the fumes.
7. **Materials.** Never cut PVC, vinyl or PTFE. If unsure, do not cut.
8. **Plastics.** ABS, PC, foam, CFRP only if approved for your machine.

### CNC milling: heading "CNC safety" (slice 3)

1. **Spindle.** Never reach in while it turns.
2. **Tools.** Change tools only at standstill, with the drive secured.
3. **Clothing.** No gloves, loose sleeves or jewellery. Tie back long hair.
4. **Clamping.** Clamp work and tool firmly. Check zero, travel and feeds.
5. **Protection.** Safety glasses, hearing protection, cover closed.
6. **Dust.** Run extraction. Do not breathe the dust.
7. **Fire.** Never leave it running. Keep dust cleaned away.
8. **Materials.** Mill only what machine and tool are approved for.

### Fixed lines, both lists, below a divider (verbatim; Frage 0mzd A, answered by the customer)

- "The Stop in the app does not replace the emergency stop on the machine." (the customer's own sentence, 2026-12-09, confirmed)
- "You operate the machine at your own responsibility. These notices are a reminder, not a complete safety instruction; follow the manufacturer's manual and the rules that apply to you."

No legal advice is claimed; the final liability wording is the customer's decision and legal responsibility.

What the condensation still leaves out of the customer's examples (consequence lines, unknown or explosive materials, for CNC noise as its own hazard and "keep an emergency stop within reach") is listed in `ux-notes.md` 6.4; the customer accepted that on 2026-12-10 (Frage zbq9 B). The laser list now has its 8 hazard lines, so a further line needs another one dropped (criterion 9).

### Later slice: plotter and embroidery

Only proposed as a later slice: plotter (blade injury, pinch points of the moving carriage, material fixed) and embroidery (needle and moving hoop, keep hands and hair away, thread breaks and bird nests, never leave running). Not drafted.

## Slices

- **Slice 1: laser notice at the Send press, with confirm, tick, storage and the switch** (criteria 1 to 15). Try: pair the fake connector, press Send to machine, confirm with and without the tick, turn the notice back on in the Machines tab.
- **Slice 2: the other starts:** Machine controls Start (also the Start that follows a held send) and the focus pulse (criteria 16 to 20). The laser-on Frame and "Frame covers the Start" wait for `0140`.
- **Slice 3: CNC notice** (data only, with both fixed lines; may join slice 1 if the customer wants, since GRBL-family CNC Send exists).
- **Slice 4 (later): plotter and embroidery notices.**

## Acceptance criteria

Prefix `SN`.

### Slice 1

1. Given a laser page with a paired connector and no stored tick, when the maker presses Send to machine and the press would start the job, then the Output group shows the Laser checklist (the texts above, 8 hazard lines) with its two fixed lines in place of the Export and Send row; no dialog opens and nothing is armed in between.
2. Given the checklist is shown, then the button reads "Confirm and start"; pressing it sends and starts the job in one action as `0134` does and the checklist closes; a press within 400 ms of opening is ignored.
3. Given the checklist is shown, when Cancel or Escape is pressed, a pointer press lands outside it, focus leaves it, the job changes or Send is no longer possible, then it closes and nothing is sent; no timeout closes it.
4. Given a press that only sends (a job is held, nothing starts), then no checklist is shown.
5. Given the tick "Don't show this again" set and Confirm pressed, then the next arming press does not show the checklist and starts as `0134`; given Cancel with the tick set, then nothing is stored.
6. Given Confirm pressed without the tick, then the next press shows the checklist again.
7. Given the tick was stored for the laser family, then it applies to every laser machine on this device and does not affect the CNC family.
8. Given a saved or exported project and a synced library, then no safety state is in the `.curvyo` file or the library (checked by reading both).
9. Given the laser list, then it has exactly the 8 hazard lines above (at most 8 allowed), each starts with a bold hazard word and has at most 70 characters, and the two fixed lines follow below; the checklist fits the side panel without scrolling at the default panel width at 1080 px screen height.
10. Given a keyboard user, then the checklist is announced as a group with its heading, the tick, Cancel and Confirm are reachable by Tab, and the list reads in order as plain text.
11. Given a text version change in a later build, then a stored tick for the older version does not hide the new text (Frage gnxz), and changing the words without raising the version fails a test.
12. Given the notice is shown, then confirming or ticking produces no tooltip, success notice or toast.
13. Given the Machines tab, then its Safety notices row lists the Laser family with a "Show before starting" switch (on while the notice shows) and an expandable read-only view of the checklist; no machine and no connector are needed.
14. Given the family ticked away, when the maker turns on "Show before starting", then the next start shows the checklist again; given the switch turned off, then the notice is hidden for the current text version; neither shows a toast.
15. Given local storage that cannot be read or holds a damaged value, then the checklist is shown.

### Slice 2

16. Given a laser page with no tick, when the maker presses Start in the Machine controls, then the checklist opens above the toolbar with "Confirm and start" and Stop stays visible; given a Start that follows a held send, the same.
17. Given a Resume after a Pause, then no checklist is shown.
18. Given a Frame (laser off) or a CNC Frame, then no checklist is shown.
19. Given a member's request and an owner's "Confirm start", then the checklist shows in the owner's app at the owner's press and not at the member's request.
20. Given the focus pulse with the profile's pulse on and no tick **(Proposal)**, then the same checklist is shown before the first pulse of a Focus point mode, confirming runs it, and later pulses in the same mode run without the checklist.

## Tests

- Pure function in `curvyo-library-core` (architect: `adrs.md` S1): given (family, stored tick with version) returns show or hide; unit tests for criteria 5, 6, 7, 11, 15; a hash test that fails when the words change without a version bump.
- The texts as data with a test for the shape of criterion 9 (hazard word, at most 70 characters, at most 8 lines, English only); the fit at 1080 px is a UX review measurement.
- Frontend tests for the inline checklist, confirm sending (mock connector), Escape, focus loss and outside press, accessible structure, the Machines tab switch (1 to 3, 10 to 14); a test that nothing is written to the project file or library (8).

## Out of scope

- Language versions (no i18n yet); plotter and embroidery texts (slice 4).
- Legal text and liability claims beyond the neutral responsibility line.
- Blocking an unconfirmed start by the connector or on the machine; starting from outside the app (`curvyoctl confirm-start`, Enter at the host, the machine's own panel); teaching or video material.
- Syncing the tick between devices (data leaving the machine is the customer's call).
- A per-job risk assessment (materials, power) that changes the checklist.
- A laser-on Frame and "Frame covers the Start" until `0140` provides frame power.

## What changes accepted behaviour

The press of `0134` that would arm gains the checklist in place of the Export and Send row until it is ticked away, with no 4 s timeout while it shows; otherwise unchanged. Slice 2 adds it to the Machine controls Start and the focus pulse. Nothing is sent differently.

## Fragen

**Frage hrfc (SAFE-WHEN): which actions show the notice?** Answered by the customer 2026-12-09: B (plus: a Frame confirmation covers the Start that follows).
A: only the start of a job. B: job start and frame with the laser on. C: B plus Export of a job file. Recommendation: B (slice 1: job start from the Send press, slice 2: the Start and the focus pulse; the laser-on Frame waits for `0140`). Default: B.

**Frage 6aa3 (SAFE-SCOPE): what does the tick cover?**
A: per family and app install, on this device only. B: per machine. C: per user, synced through the library (data leaves the machine). Recommendation: A. Default: A.

**Frage gnxz (SAFE-VERSION): does a changed text show again?**
A: yes, a tick is valid for the text version it was given for. B: no, once ticked it stays hidden for good. Recommendation: A. Default: A.

**Frage 0mzd (SAFE-LIABILITY): the responsibility wording?** Answered by the customer 2026-12-09: A, plus the emergency-stop line.
A: the neutral one-line responsibility reminder above. B: the customer writes the final text, A until then. C: no responsibility line at all. Recommendation: B (liability wording is the customer's legal call; no legal advice here). Default: A, marked as a draft in the spec. The emergency-stop sentence is his own wording and stays verbatim.

**Frage cqw4 (SAFE-BACK): how does the maker bring a hidden notice back?**
A: a Safety notices row in the Machines tab (switch per family, read-only text). B: an About or Help panel (none exists). C: both. Recommendation: A. Default: A.

**Frage zbq9 (SAFE-WORDING): the condensed checklist texts?** Answered by the customer 2026-12-10: B.
A: accept the condensed texts above. B: as A, plus the free 8th laser line "**Plastics.** ABS, PC, foam, CFRP only if approved for your machine." C: the customer rewrites them. Recommendation: B. Default: A (customer chose B).

## Links

Requirements: R-MFG-015 (new), R-MFG-LASER-003
UX notes: `ux-notes.md`; architect: `adrs.md`
Depends on: `0134`, `0125`, `0118`; `0140` (laser-on Frame, Draft)
Related: `0161` (CNC), `0159`, `0160`, `0029`
PR: -
