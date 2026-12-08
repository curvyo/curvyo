# UX notes: CNC controllers (`t049`)

ux-engineer, 2026-12-08. All four slices ship in one PR, so the Output format pick grows from five rows to **twelve**. No new component, token, colour or glyph. No popup, hint label, tip or success notice. Every choice marked **(Proposal)** can be vetoed at the demo; decisions are CC1 to CC9 (section 7).

**Supersedes** the last bullet of `0161` UX 22.3 ("No text says a dialect is untested on hardware") and N40, because of criterion 30 (Frage fw2m A). **Amends** `0161` UX 22.1 (rows), 22.2 (fields per dialect) and 22.3 (export type line).

## 1. What is built (2026-12-08)

- `frontend/src/components/workbench/MachineBody.tsx` `ChoiceField` draws the pick of every machine family (CNC, embroidery, plotter) with `InlinePickList` (`frontend/src/components/InlinePickList.tsx`). The button is full width and 28 px, labelled "Output: GRBL". The `aria-label` "Output format" replaces the visible value, so a screen reader never hears the chosen controller.
- The list is inline (no popup), at most 216 px high, and then it scrolls. Rows are at least 36 px (44 px with a coarse pointer): the name on the left with an ellipsis, and the detail on the right in muted text. The detail span has no `shrink-0`. Lists with group captions force 28 px rows. The embroidery pick already has seven rows, so it already scrolls: that is the precedent for twelve.
- Keys: Enter or Space opens the list, Up, Down, Home and End move, a letter jumps to the next row that starts with it, Enter or Space chooses, Escape closes and returns focus to the button, Tab leaves the list. **Only Escape returns focus.** After a pick the focused option unmounts and focus falls to `body`. `ThreadPick.tsx` restores focus through the `name` prop (`data-pick-list`).
- The rows come from `curvyo-editor-wasm/src/session/machines/fields.rs` `cnc_output` (`PickRowView` id, name and detail). No row has `selected`, so the list always opens on the first row.
- The option's accessible name is its text content run together ("GRBL M3.nc").
- The save dialog's filter name is the dialect's `file_type` ("GRBL G-code"), set in `curvyo-app/src/job_export.rs` `pick_job_export_path`.

## 2. The pick with twelve rows (criteria 1, 10, 16, 26)

- The component and place stay the same: `InlinePickList` directly after the work-area fields, with one undo step "Edit machine".
- The rows come in the criterion order, **as one plain list without group captions** (CC1): GRBL, GRBL M3, grblHAL, GRBL-STM, Mach3, Mach4, LinuxCNC, UCCNC, Masso, Smoothie, Duet / RRF, Generic.
- The list keeps the 216 px cap and scrolls (CC2). About 5.8 rows show, and the cut row at the bottom shows that the list scrolls on. This matches the embroidery pick and the preset list.
- **The chosen row carries `selected`** (CC3). The list opens with focus on that row, which scrolls a chosen Smoothie or Duet / RRF into view, and the row has the selected look (`--value-fill` and the 3 px accent edge, as the QR Content type pick). Because `ChoiceField` serves every family, the embroidery and plotter Output picks gain this too. That is intended, and it is a small fix.
- Rejected:
  - Captions such as "Send and export" and "Export only": captions force 28 px rows, which cannot hold the status line. The groups would also move if Frage dgrk B lands. The missing Send to machine button already says the same thing.
  - Letting the list grow to all twelve rows (about 440 px): this pushes Change height and the rest of the body far down.
  - A new searchable list: not needed for twelve rows when the letter jump works.

## 3. Row layout and the status (criterion 30)

Each row has two lines:

```
GRBL M3                        .nc
Untested on hardware
```

- **Line 1:** the name (12 px ink, ellipsis) and the extension on the right (12 px `--panel-muted-fg`, tabular, now `shrink-0`, so it never truncates).
- **Line 2:** **"Untested on hardware"** (11 px `--panel-muted-fg`, under the name, ellipsis at the row width).
- The status is a word, not a colour. It has no glyph, no warn colour, no (i), no tooltip and no link. Each row's tooltip still names the row, as built.
- The row stays at least 36 px (44 px coarse). The two lines (16 + 14 px) fit inside it with 2 px vertical padding.
- **Data:** `PickRowView` and `PickRow` gain an optional `status` field. Wasm fills it with the one constant `UNTESTED_ON_HARDWARE = "Untested on hardware"` while the dialect's `hardware_tested` is false, and leaves it out when the flag is true. When it is absent, the row is the one-line row it is today, which also covers the embroidery and plotter rows. The frontend never decides the status itself.
- **Not added by default:**
  - No status line under the closed button.
  - None under the built-in machine's plain line "Output GRBL".

  Criterion 30 names the rows, the dialog and the golden header only (CC4).
- Criterion 31: when a dialect's flag becomes true, its line 2 and its dialog suffix disappear. Nothing else changes.

## 4. Export job file: the save dialog's type line (criteria 8, 30)

- **One source:** the twelve `file_type` constants stay "<name> G-code". The suffix ", untested on hardware" is appended at one place from the flag, with the same constant in lower case after the comma (CC5).

| Output | Filter name in the save dialog | Extension |
|---|---|---|
| GRBL | GRBL G-code, untested on hardware | .nc |
| GRBL M3 | GRBL M3 G-code, untested on hardware | .nc |
| grblHAL | grblHAL G-code, untested on hardware | .nc |
| GRBL-STM | GRBL-STM G-code, untested on hardware | .nc |
| Mach3 | Mach3 G-code, untested on hardware | .tap |
| Mach4 | Mach4 G-code, untested on hardware | .tap |
| LinuxCNC | LinuxCNC G-code, untested on hardware | .ngc |
| UCCNC | UCCNC G-code, untested on hardware | .nc |
| Masso | Masso G-code, untested on hardware | .nc |
| Smoothie | Smoothie G-code, untested on hardware | .gcode |
| Duet / RRF | Duet / RRF G-code, untested on hardware | .g |
| Generic | Generic G-code, untested on hardware | .nc |

- The dialog title and the suggested file name stay unchanged. The built export notice stays as it is and gets no suffix.
- **Limits, not blockers:** the macOS save panel does not show filter names, and the browser build downloads without a dialog. On both, the status appears only in the pick and in the file header.
- **Golden header wording:** "Untested on hardware, verified by golden files only" (51 characters), written in the dialect's comment style: `( ... )`, or `; ...` for Duet / RRF if it has no `( )`. Who writes this line is for the PO and architect to decide (section 8, M3).

## 5. Fields and controls per controller (criteria 4, 11, 19, 23, 26)

**Absent** means not rendered. There is no disabled look, no placeholder, and no text like "not supported" or "not available". Absent fields keep their stored values (N39). The rule reads dialect facts (`manual_change`, `can_send`, a probe word), never dialect names (CC6).

| Output | Change height | Spin-up | Probe and its fields | Stick-out line | Connection group | Send to machine and controls footer |
|---|---|---|---|---|---|---|
| GRBL, GRBL M3, GRBL-STM | shown | shown | shown | shown (Probe off) | shown | shown (with a connector address) |
| grblHAL | absent | shown | absent | absent | shown | shown (with a connector address) |
| Mach3, Mach4, LinuxCNC, UCCNC, Masso | absent | shown | absent | absent | absent | absent |
| Smoothie, Duet / RRF | shown | shown | shown only if the dialect's probe word is `G38.2` (verified), else absent | see M4 | absent | absent |
| Generic | shown | shown | absent | see M4 | absent | absent |

- Spin-up is always in "s", including on Smoothie and Duet / RRF, which write milliseconds. The field's unit never follows the dialect; the writer converts (CC7).
- The Output group's machine line stays "<machine> · <output name>", for example "Shop router · Duet / RRF".
- **Focus after a pick (required):**
  - Picking a row returns focus to the Output pick button, found by its `name` "Output", as `ThreadPick` does (CC8).
  - This also applies when the pick removes the Connection group or the probe fields below it.
  - Nothing else moves focus, and no notice appears.

## 6. Keyboard, screen reader, narrow width

- **Keys:** as built (section 1).
  - The letter jump reads the name first. For example, "g" cycles GRBL, GRBL M3, grblHAL, GRBL-STM, Generic, and "m" cycles Mach3, Mach4, Masso.
  - Home and End reach GRBL and Generic.
  - The tab order of the body is unchanged.
- **Button name** (CC9): "Output format: GRBL M3". Keep "Output format" and append the visible value, so the chosen controller is heard and the visible words "Output" and "GRBL M3" are in the name.
  - This applies to every family ("Output format: DST").
  - No `aria-describedby` and no status on the button: the status is on the rows only (CC4).
  - The list's name is "Output format" (`listLabel`).
- **Option name:** `aria-label` "<name>, <extension>, <status>", for example "GRBL M3, .nc, Untested on hardware". Without a status it is "<name>, <extension>".
  - `aria-selected` is on the chosen row.
  - Assistive tech announces the position ("4 of 12") from the listbox.
  - Type-ahead still reads the text content, which starts with the name.
- **Narrow width and zoom:**
  - The pick is as wide as the body (228 px). The longest line, "Duet / RRF" plus ".gcode", fits; "Untested on hardware" at 11 px is about 110 px.
  - If it gets narrower (zoom, a long future name), the name truncates first. The extension never truncates. Line 2 truncates with an ellipsis, and the full text stays in the option's name.
  - At 200 % zoom the 216 px cap scales with the page and the list still scrolls inside the panel's own scroll.
  - Coarse pointer: rows are 44 px.

## 7. Decisions for veto (Proposal)

- **CC1** One plain list in the criterion order, with no group captions.
- **CC2** The list keeps the 216 px cap and scrolls, as the embroidery pick does.
- **CC3** The chosen row is `selected`: the list opens on it, and it has the selected look in every family's Output pick.
- **CC4** The status appears in the rows, the dialog type line and the file header only. It does not appear under the closed button or the built-in plain line.
- **CC5** One status constant and one flag feed the row line, the dialog suffix and the header. The `file_type` constants keep their text.
- **CC6** Which fields are shown follows the dialect facts (section 5), with absent fields keeping their values.
- **CC7** Spin-up stays in seconds on every controller.
- **CC8** A pick returns focus to the Output pick button.
- **CC9** The button name is "Output format: <value>", and each option has a separated name.

## 8. Mismatches for the product owner (specification.md not edited)

- **M1** Criterion 30 says "false for all eleven", and the UX stub says "five to eleven". The list has **twelve** entries (GRBL to Generic, with Mach3 and Mach4 as two). These notes use twelve.
- **M2** Criterion 4 says "untested on hardware, no text says so" for GRBL M3 and GRBL-STM. Criterion 30 overrides this; the status shows on those rows as on all others.
- **M3** If the writer adds the header line "Untested on hardware, verified by golden files only", every export changes, including GRBL, grblHAL, Mach and LinuxCNC. That conflicts with criterion 6 ("byte for byte as before"). Either the header line is a golden-file comment only, or criterion 6 allows this one line. The wording here stands either way.
- **M4** In criterion 19 the stick-out line goes with the probe fields ("only if the probe word is the same"). `0161` 21.2's condition is "manual change and Probe off": it warns exactly when tools are changed by hand without a probe.
  - **Recommendation:** the line follows "manual change without a probe run", so it shows on Generic and on Smoothie and Duet / RRF when they have no probe, or the probe is off.
  - **Default** (the criterion's text): it shows only where the probe fields are shown.

## 9. Texts

| Text | Where | Characters |
|---|---|---|
| "Untested on hardware" | line 2 of each pick row | 20 |
| "<name> G-code, untested on hardware" | save dialog filter name | 33 to 39 |
| "Untested on hardware, verified by golden files only" | file header comment | 51 |
| "Output format: <name>" | pick button's accessible name | up to 25 |
| "<name>, <extension>, Untested on hardware" | option's accessible name | up to 40 |

## 10. Implementer checklist

- `PickRowView`/`PickRow`: optional `status`, drawn as line 2. The detail is `shrink-0`. Options get an `aria-label` with separators.
- `cnc_output`: twelve rows in order with their extensions. `status` comes from `hardware_tested` and the one constant. `selected` is on the chosen row; the other families' Output picks also mark it.
- `ChoiceField`: the name is "Output format: <value>", `listLabel` is "Output format", and `name` is "Output". Focus returns to the button after a pick.
- Export: the filter name is `file_type` plus ", untested on hardware" while the flag is false.
- Field, Connection group, Send and footer visibility follow section 5 from the dialect facts. Nothing disabled, nothing saying "not supported".
- When the story is Done, `docs/design-system.md` row "Output format pick" needs the twelve CNC rows, the status line, `selected` and the focus return (the ux-engineer updates it).
