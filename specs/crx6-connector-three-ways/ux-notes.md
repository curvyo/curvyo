# UX notes: Connector in three ways (`crx6`)

> 2026-12-21, after these notes: the specification renumbered the slices in build order. The fixed machine is now
> slice 2 (criteria 11 to 17), the rest of way 1 is slice 3 (criteria 18 and 19). Where these notes say "slice 3"
> for the fixed machine or "slice 2" for the crash and the bundled binary, read the new numbers.
> Frage fy9f (APPLY-LOCAL) is open with default B: slice 1 keeps the local form as built and keeps the Copy form
> (the fallback of section 1) until the customer answers.
> 2026-12-22: Frage jf5e answered **A**; slice 4 (criteria 20 to 25, `adrs.md` C16 to C21) is section 13. Where
> sections 4, 8, 9 and 12 speak of Find connectors and a maintenance connector, section 13 is the rule.

ux-engineer, 2026-12-21. Covers slices 1, 3 and 2 of `specification.md` (draft of 2026-12-21) with the customer's answers of the same day: Frage b0ym **B** (a fixed machine freezes name, Laser or Mill, connection and baud; set and lifted only on the connector's computer; every other value stays editable), Frage rm5b **A** (packaging later), Frage cw3q **B** (after a crash: the reason and a Start button, no restart by itself). Where these notes and the spec disagree, section 9 lists it for the product owner and the architect. Everything marked **(Proposal)** is vetoable at the demo; section 10 lists them as X1 to X19 (X17 to X19 added 2026-12-22 for slice 4).

Checked against the built `frontend/src/components/workbench/MachineBody.tsx` (`ConnectionGroup`), `ConnectorProgram.tsx`, `ConnectorProgramRows.tsx` (`ProgramRows`), `ConnectorGroup.tsx` (link line, trust block, Pair row, Controller block), `ConnectorFind.tsx`, `hooks/useLocalConnector.ts` (the rows are a draft, the host writes `connector.toml` only at Start), `lib/connectorLaunch.ts` (`startButton`), `lib/connectorDiscover.ts`, `lib/connectorText.ts`, `components/machinePane/SettingsTab.tsx` and `SettingRows.tsx` (member line, lock line, lock glyph); `specs/0169-connector-launch/ux-notes.md`, `specs/0173-connector-network/ux-notes.md` section 5, `specs/0128-connector-api-and-ctl/ux-notes.md` section 8, `specs/3q0n-machine-setup-and-jog/ux-notes.md` section 3 (locks), `specs/cac8-machine-follows-the-controller/ux-notes.md` (kept place); `docs/design-system.md` rows "Connector group (`0064`)", "Connector program group (`0169`)", "Find connectors (`0173`)", "Machine block (profile picker)" ("Differs from profile" state row), "Document formats library" (primary and outline buttons), "Hidden, not disabled", conventions "No notice after a success", "Inline confirm", "Armed action".

Rules applied: no dialog and no popup of our own; no toast, no notice after a success (the form showing the connector's answer is the feedback); no hint labels (a label names a control or a state; a failure names what went wrong); nothing moves under the pointer because of a press; no popping panel section (the form is a state of the Connection group, present while it applies); hidden, not disabled, except where a slot must keep its place (recorded below); Light theme tokens only. No new token, no new component kind.

## 1. One form, two carriers, the order of the way in

> **Amended by `specs/0177` (ux-notes 6, 15):** this computer's running connector has the Apply slot too (criterion 58),
> the desktop Copy form is gone (X2, criterion 60), the connector's Name row stands on this computer once the Machine
> pick shows (X3), and a fixed machine is also marked in its row of the Connectors section (X9).

The spec's "Setup group" **is the existing "Connector program" group** (`ConnectorProgram`), widened. One component, one heading ("Connector program"), one row set (`ProgramRows` plus the Machine kind row). What differs is the **carrier**, which decides where the group stands and how a change reaches the connector:

| Carrier | When | Where it stands in the Connection group | How a change gets to the connector |
|---|---|---|---|
| **This computer** | desktop app, Connector address empty or naming this computer | as built: between the Connector address row and the Connector group (it must be started before it can be paired) | as built: the rows are a draft; **Start** writes `connector.toml`; while running, "Applies at the next start" (but see Frage fy9f in section 9) |
| **Another computer** | desktop app, Connector address naming another computer, and the app is paired with it **or** it answered in maintenance mode | **inside the Connector group, after the trust block and before the Controller block** (it must be reached and paired first) | **Apply** sends `ApplyConfig`; the form then shows the connector's answer (`GetConfig` on show) |
| **Copy** | browser build | as built (Copy form) | nothing is sent; text to copy |

- **Why two places (Proposal X1).** The group stands where the next step of the way in is: a connector on this computer is started (Curvyo's own from then on, never paired by hand); a connector on another computer is reached, paired, then set up. Reading the Connection group top to bottom is then always the order of the steps, and what a press makes appear (the trust block after Pair or after the first setup, the form after pairing) appears at or below the pointer.
- **One pairing for this computer (fix, Proposal).** The connector Curvyo starts here is the app's, not one machine's: every row with an empty address or this computer's address and the connector's Listen port shows it as paired, with no **Forget pairing**. A row with an empty address gets `127.0.0.1:<port>` once Curvyo's connector is seen running, as at Start.
- **The desktop Copy form for another computer's address goes (Proposal X2).** It showed defaults, not that connector's setup, and is replaced by the live form. Before pairing (and outside maintenance) nothing stands in its place: the Connector group's link line and Pair row are the next step. This changes accepted `0169` L3: **the lead puts it to the customer with Frage fy9f or as its own question** (default: it goes). The browser keeps the Copy form unchanged. If it is vetoed, the desktop Copy form for another computer's address shows only while that connector is neither paired nor in maintenance, so two "Connector program" sections never stand in one Connection group.
- **Every body with a Connection group** shows the group, laser and CNC alike: `0169` L1 (laser only, waiting for a spindle key) is void now that the form writes `spindle`.
- Width 228 (the body column), controls 28px (36 coarse), 4px between rows, as built.

## 2. The rows (both carriers)

Top to bottom. Rows marked "new" are new; the rest are `ProgramRows` as built.

| # | Row | Control | Shown |
|---|---|---|---|
| 1 | **Name** (new, another computer only) | `EntryField` 228, prefix "Name", accessible name "Connector name", left-aligned, free text, 1 to 64 characters without control characters (the connector's check in `config.rs`; refusal text "1 to 64 characters", Proposal) | another computer; on this computer the name stays the machine's name as built (X3) |
| 2 | **Machine kind** (new) | `ToggleGroup` 228, two items **Laser** and **Mill** (112 each), group name "Machine kind", one Tab stop, Left and Right move and select | always |
| 3 | Listen port + Reachable + Announce | as built | this computer only (X4) |
| 4 | **Controller** pick + **Detect ports** | as built (196 + 28): label "Controller: <value>", rows = detected ports, "Other port…" (`0169` criterion 29), "Network machine", "Fake controller (no machine)" last; "No ports found"; an undetected chosen port stays first with "Not found" | always; on another computer the ports are the **connector's** (`ListPorts`), detected afresh at each opening and by Detect ports |
| 5 | Baud rate, or Host and Port | as built | per controller, as built |
| 6 | Require Home before a job | as built | always |
| 7 | Advanced (Homing timeout, Log level) | as built, folded by default, dot while folded with a changed row | always |
| 8 | **Key** (new, maintenance only) | the trust block's `KeyRow` look: label "Key", the presented fingerprint as two lines of four groups, 12px monospace, selectable | first setup only (section 4) |
| 9 | **Apply slot** (new, another computer only) | section 3 | another computer |

### 2.1 Machine kind (Laser or Mill)

- **Default (Proposal X5):** a fresh form (this computer before the first Start, a connector in maintenance) takes the body's family: a laser body **Laser**, a CNC body **Mill**. A configured connector shows what it reports (`spindle`), even when that is the other kind: the form shows the truth, nothing is refused and no warning is added here. The existing Start warnings ("Laser mode differs …", `0118` W9) speak at Start, as before.
- Laser writes no key, Mill writes `spindle = true` (criterion 4). Changing it is a row change like any other: draft on this computer, "Not applied" on another (section 3).
- **Controller kinds the form does not edit** (HPGL, GPGL, Smoothieware, Duet, LinuxCNC; criterion 7): rows 1 to 7 are replaced by plain text rows (the trust block's `dl`, 80px label column, 12px): "Name" <name>, "Controller" <kind name> (e.g. "HPGL plotter"), "Port" <path> or "Host" <host:port>. Under them one 12px `--panel-muted-fg` line: **"Set with curvyoctl on this connector"** (Proposal wording of the spec's "Set with curvyoctl"; it names where, like the lock line). No Apply slot, no Detect ports, no Machine kind: nothing greyed, nothing dead.

### 2.2 Rows on another computer that are not shown (Proposal X4)

Listen port, Reachable from other computers and Announce on the local network are **not in the form on another computer**: they are how this app reaches that connector, and changing them over the network can cut the link that sent the change; `ApplyConfig` also restarts the controller link only, not the process. The app sends them back unchanged in the whole setup (criterion 3). They stay settable on that computer (`curvyoctl`, the file). **For the architect:** confirm that `ApplyConfig` carries them through untouched; if the architect prefers to show them, they are text rows, never fields.

## 3. Apply slot (another computer)

A 28px row at the end of the form, **kept while the form is editable** (the `cac8` kept place): empty while the form equals the connector's setup, so neither a change nor Apply moves what follows (the Controller block) under the pointer.

```
Not applied                     [Cancel] [Apply]     28 px, kept place
⊗ Baud rate: not supported by /dev/ttyUSB0           failure line, only after a refused Apply
```

- **Left:** the state text, 12px `--panel-muted-fg`, `role="status"`: empty, **"Not applied"** while a committed row differs from the connector's setup, **"Not set up yet"** for a connector in maintenance (section 4).
- **Right:** **Cancel** (outline text button, the body's `TEXT_BUTTON`, 64px) and **Apply** (the Apply look of the formats form: `--toolbar-icon-active-bg` ground, `--toolbar-icon-active-fg` label, 64px), 4px apart. Both are in the tree only while the state is "Not applied" (Apply also with "Not set up yet"; Cancel never there). Their place is kept, so their coming and going moves nothing.
- **Cancel** puts every row back to the connector's setup and empties the slot. Not a History step, no notice. Focus goes to the first row of the form.
- **Apply** sends `ApplyConfig` with the whole setup (criterion 3). While waiting: Apply busy (`LoaderCircle` turning, `aria-busy`, keeps its label width), Cancel `aria-disabled`, the rows read-only in place (not greyed). The answer `ConfigApplied`: the rows show the connector's answer, the slot empties, focus goes to the first row of the form. **No notice** (the Controller block below shows the link coming back as built).
- **Apply greyed in place** (a recorded exception to "Hidden, not disabled", like Start/Stop: the slot must not empty under the pointer): `aria-disabled` at 40%, Tab stop and tooltip kept, cause in the tooltip's second line and `aria-description`:
  - **"A job is running"** while the followed status reports Running, Paused, Homing, Framing or a moving jog (criterion 8). Rows stay editable; the draft stays.
  - **"Not connected"** while the link is lost. The form stays with the draft; Detect ports greys with the same cause. On reconnect the app reads the setup again; rows not in the draft follow it.
  - an invalid row: the existing causes ("No controller", "No port", "No host", "Port is invalid", "Host is invalid", "Baud rate is invalid", "Homing timeout is invalid") plus **"Name is invalid"**.
- **Failure line** (only after a refused or unanswered Apply): under the slot, full width, 12px `--destructive` with the 12px `CircleAlert` before it, wraps to at most 3 lines, `role="status"` and the same words in a hidden `role="alert"` (it answers the maker's press; the `0064` link-line pattern). It appears below the pointer. The draft stays (criterion 8). It goes on the next row commit, on Cancel or on a successful Apply.
  - A refusal naming a field: **"<Field>: <connector's words>"**; the named row also takes the invalid look (`--field-invalid` border, `aria-invalid`, `aria-describedby` on the failure line).
  - A job started in between: the connector's reason, as sent.
  - **"No answer from the connector in 10 s"** (Proposal; the architect sets the time).
  - **"Only an owner changes the connector setup."** if the role changed under the form (`OwnerRequired`); the form then turns to the member view.
- **Enter** in a field commits that row only; there is no Apply shortcut (a link restart is not a typing accident). Escape in a field reverts the field, as every `EntryField`.

## 4. A connector that is not set up yet (maintenance mode, criterion 6)

1. **Find connectors** lists it with the detail **"<address> · not set up yet"** (lowercase after the middot, as "· newer version"). Settled for slice 4: the record carries `setup=open` and `Discovered` gains `setupOpen` (`adrs.md` C16 to C18); row text, precedence and lifetime in section 13.
2. **A pick** fills Connector address, runs Test and, when Test answers maintenance mode, moves the focus to the **Name field of the form** (section 13.2; a maintenance connector has no Pair row).
3. The Connector group's link line reads as built: "Connected, maintenance mode, protocol <n>, connector <version>". No Pair row (as built). The form stands right under the link line (there is no trust block yet).
4. **The form** (Proposal X6): Name preset to the machine's name, Machine kind from the body's family, "Controller: none", Baud 115,200, Require Home off, Advanced defaults. The ports are the connector's (`ListPorts` works in maintenance, ADR 0071). Row 8, **Key**, shows the fingerprint the connector presented, just above the slot, so it is read right before Apply. No sentence about comparing it with the console (no hint label; the fingerprint is the same text the console prints).
5. **The slot** reads "Not set up yet" with **Apply** only. Apply is greyed with its cause until the form is valid ("No controller" first).
6. **Apply** sends `ApplyConfig` as the first setup. On `ConfigApplied { token }` the app stores the token and is the owner: the trust block appears above the form (this is a pairing), the slot empties, and **focus goes to Test connection**, as after a pairing (`0064` W11). This is the one press after which the form moves down by the trust block's height, exactly as the Pair row is replaced after a pairing; recorded (X7).
7. **Failures** (failure line as in section 3):
   - **"Setup window closed: restart the connector to open it again"** (`MaintenanceClosed`, 30 minutes after its start).
   - **"<Field>: <reason>"** (`InvalidConfig`).
   - If the architect has the app check a typed fingerprint instead of showing the presented one: the Key row becomes a field "Key" (228, monospace) and a mismatch reads **"This connector's key is different"**; the showing variant is the default here (it matches `curvyoctl apply-config --insecure` without `--fingerprint`, which pins the first key seen).

## 5. Member, job, lost link (another computer)

| State | Rows | Slot | Lines |
|---|---|---|---|
| Owner, idle, nothing changed | fields | kept, empty | none |
| Owner, a row changed | fields | "Not applied", Cancel, Apply | none |
| Owner, applying | fields read-only in place | Apply busy, Cancel greyed | none |
| Owner, refused | fields, draft kept, named field invalid | "Not applied", Cancel, Apply | failure line |
| Owner, job running | fields (editable) | Apply greyed "A job is running" | none |
| Owner, link lost | fields with the draft | Apply greyed "Not connected"; Detect ports greyed the same | link line as built |
| **Member** | **plain text rows** (`dl`, 80px label column, 12px): Name, Machine kind, Controller, Baud rate or Host, Require Home ("On" or "Off"), Homing timeout, Log level | absent | under the heading: **"Only an owner changes the connector setup."** (12px `--panel-muted-fg`) |
| Not paired, not maintenance | group absent | | the Connector group's Pair row is the next step |
| Paired, setup not yet read | group absent until `GetConfig` answers (normally at once on the LAN) | | none |
| `GetConfig` refused or unanswered | heading only | absent | failure line **"Could not read the connector setup: <cause>"** |
| Controller kind not edited by the form | text rows (section 2.1) | absent | "Set with curvyoctl on this connector" |

- **Member wording (Proposal X8):** "Only an owner changes the connector setup." follows the Settings tab's accepted "Only an owner changes machine settings." The spec's "Setup needs an owner" (criterion 5) changes to it.
- A member sees no fields, no Detect ports and no Apply: no dead controls.

## 6. A fixed machine (slice 3, Frage b0ym B)

Frozen: **Name, Machine kind, Controller (with its port, or host and port), Baud rate.** Editable: everything else in the form (Require Home, Advanced) and every machine parameter elsewhere (the Settings tab, the Machines tab), so the 40 W head gets its travel and power without a walk to the machine.

- The frozen values are **plain text rows** at the top of the form, in their usual order (`dl`, 80px label column, 12px `--toolbar-icon`, selectable): "Name", "Machine kind", "Controller" (port path, "Network machine <host>:<port>" or the fake controller), "Baud rate" (absent for a network machine or the fake controller).
- Under them **one line**, the `3q0n` lock line's look exactly: `Lock` 12px, then 12px `--panel-muted-fg`, not live: **"Fixed to this machine at the connector <name> · curvyoctl fixed off"**. The command words follow the architect's ADR (they are drafted in parallel); the shape "<what> at the connector <name> · <command>" is fixed here.
- **No Controller pick, no Detect ports, no Machine kind toggle**: they are absent, not greyed (no dead buttons). Nothing in the app sets or lifts the mark; there is no control for it anywhere.
- Then the editable rows and the Apply slot as in section 3. An Apply refused with `FixedMachine` (the mark was set on the host while the form was open) reads **"<Field>: fixed to this machine at the connector"** in the failure line; the app reads the setup again, the frozen rows turn to text, and the draft of the other rows stays.
- **A member** of a fixed connector sees the member view (section 5) and only the member line, as `3q0n` 3.3 does for locks.
- **This computer's connector with the mark** (`fixed = true` in this computer's file, set by `curvyoctl` here): the Start form shows the same frozen text rows and the lock line; the rest as built. **Architect:** the app's writer must keep the frozen keys and the mark when Start writes the file (criterion 17).
- 2026-12-21 (slice 2 review): a fixed connector of a family the form does not edit keeps its text rows and "Set with curvyoctl on this connector", without the lock line. When the frozen rows replace the focused control (Machine kind, Controller, Detect ports, or an Apply that no longer has anything to apply), the focus goes to Test connection (this computer: Start/Stop).
- The mark changes nothing else: no glyph in the Machines tab row, the Settings tab or the strip (Proposal X9; the lock line is the one place it is said).

## 7. A crashed connector on this computer (slice 2, Frage cw3q B)

**Already built.** The status line reads "Stopped unexpectedly: <last output line>" (`--destructive`, `CircleAlert`, polite `role="status"`) and the slot offers **Start** (enabled; `startButton` falls through to Start for `stoppedUnexpectedly`). With cw3q B there is no restart by itself, so criterion 12 (3 tries in 60 s, "Restarted after a stop") falls away. The slice adds only:

- **No output line:** "Stopped unexpectedly" without the colon (Proposal X10).
- 2026-12-22 (slice 3, criterion 18): the exit status goes in brackets after the words, from the core in one place: "Stopped unexpectedly (exit code 101): <last line>", "Stopped unexpectedly (signal 9): <last line>", and without a line "Stopped unexpectedly (signal 9)". Without a known status the text is as above. Nothing else changes (no alert, focus unchanged, Start as usual) (Proposal X12).
- **No alert:** a crash answers no press, so it is never written to the hidden `role="alert"` and the focus does not move.
- **Start** after a crash is the normal Start (writes the file, "Starting", "Running on port <n>"). A job that was running is not resumed: at reconnect the Machine controls footer shows its existing words ("Lost the controller at line <n>") and the recovery of `0132`, as after any lost controller.
- **Only here (Proposal X11):** Start stays in the Connector program group. The Operations tab's footer gets no Start button; it shows the lost controller as built. If the customer wants a Start there, it is a follow-up.
- Criterion 14 (the binary ships) changes no UI: "Not started: connector program not found in <folder>" simply stops appearing on a standard install.

## 8. Keyboard, focus and accessibility

- **Tab order, another computer:** Connector address, Find connectors, (Connector group) Test connection, Forget pairing, **Name, Machine kind, Controller, Detect ports, Baud rate (or Host, Port), Require Home before a job, Advanced, (Homing timeout, Log level), Cancel, Apply**, then the add-ons as built. The Controller block and the text rows are no Tab stops. Greyed Apply and Detect ports keep their Tab stops.
- **Tab order, this computer:** as built, with Machine kind after Start/Stop and before Listen port.
- **Focus moves:** after a Find pick of a "not set up yet" row, to Test connection while Test runs, then to Name when Test answers maintenance mode with the window open (section 13.2); after Apply or Cancel, to the form's first row (Name on another computer, Machine kind on this one); after a first setup, to Test connection; when the form turns read-only under the focus (member, fixed mark read), to Test connection. Focus never drops to the body.
- **Names:** the group is the `section` "Connector program" as built; the Machine kind `ToggleGroup` is named "Machine kind"; the text rows are a `dl` read as "Name, workshop-pi"; the lock line and member line are plain text, described by nothing (not live); the slot's state text is `role="status"` (polite), the failure line as in section 3.
- **Contrast:** existing tokens only. Greyed controls at 40% keep their names. New glyph uses: none (`Lock`, `LoaderCircle`, `CircleAlert`, `RefreshCw` are in the app).

## 9. For the product owner and the architect

1. **b0ym B in the spec text.** Slice 3's "What changes in the demo", criterion 15 and criterion 16 still list baud as an editable parameter ("travel, power, rates, baud"; criterion 18's example changes baud). With B, baud is frozen; criterion 18's example needs another value (homing timeout, require home). The frozen set here is Name, Machine kind, Controller with port or host, Baud rate.
2. **cw3q B in the spec text.** Slice 2's restart part is built (section 7). Criterion 11 reduces to the built line plus Start; criterion 12 falls away; criterion 13 holds (nothing is resumed). The slice is then only criterion 14, which waits for the release workflow.
3. **Criterion 9, browser half.** The browser build cannot pair (`ConnectorGroup` shows "Needs the desktop app"), so it has no paired connector to set up. These notes keep the Copy form in the browser and design no browser Setup group. The criterion needs rewording, or a browser link (architect).
4. **Criterion 9, this computer.** The built form writes `connector.toml` only at Start (`useLocalConnector`, ADR 0107 decision 4); there is no Apply. "Apply writes the file" in criterion 9 does not match. See Frage fy9f.
5. **"Setup group" = "Connector program" group.** No new heading; the Machine pane's "Setup" tab (`3q0n`) keeps the word "Setup" to itself.
6. **Not set up yet (architect):** resolved 2026-12-22 by Frage jf5e A and `adrs.md` C16 to C18 (the record carries `setup=open`, `Discovered` carries `setupOpen`); the fingerprint is shown (4.4).
7. **Rows on another computer (architect):** `ApplyConfig` must carry Listen, Reachable and Announce through unchanged (X4); which keys take effect only after a process restart (Log level?). Such rows carry "Applies at the next start" under the slot after Apply, the built text (Proposal).
8. **Owner of this computer's connector (architect):** Frage fy9f's option A needs the app to be an owner of the connector it started.
9. **Member wording:** criterion 5's "Setup needs an owner" becomes "Only an owner changes the connector setup." (X8).
10. **Criterion 8 changes (PO, tester).** Apply is greyed beforehand with "A job is running" (section 3), so the connector's refusal is seen only in a race (a job started between the press and the answer). The criterion should read: Apply is greyed while a job runs; a refusal in a race shows the connector's reason; the draft stays.
11. **Criterion 6's string (PO).** Resolved 2026-12-22: criterion 23 adopts "<address> · not set up yet".
12. **Slice 3, this computer (architect, most important for the slice).** When Start writes this computer's `connector.toml`, the app's writer must keep `fixed = true` and the frozen keys as they are (criterion 17: the app may neither set nor lift the mark, and the same-computer app is no exception).
13. **Criterion 25's wording (PO).** Resolved 2026-12-22 (lead's decision, Proposal): "nothing is paired or stored before Test and Apply, and a pick sends only what Test connection sends". Section 13.2 and the design-system row use the same words.
14. **A marked entry on this computer (PO, architect).** Resolved 2026-12-22 (lead's decision, Proposal): an entry on this computer never carries the "not set up yet" mark (criterion 23, `adrs.md` C18); section 13.1.
15. **X17 and X19 in the criteria (PO).** Resolved 2026-12-22: criterion 23 says the version detail wins (X17); criterion 6 carries X19 as a dated line.

### Frage fy9f (APPLY-LOCAL), for the customer (the lead words it)

**Apply on this computer.** On this computer the form is a draft that Start writes; while the connector runs, a change waits with "Applies at the next start" (accepted `0169`).
- **A.** While the connector this app started runs, the form gets the same Apply slot as for another computer: Apply sends the change to it and it applies now (no Stop and Start); "Applies at the next start" goes. Stopped, the draft and Start stay as built.
- **B.** As built: draft, Start writes, "Applies at the next start". Only another computer has Apply.
- **C.** (the spec's criterion 9) An Apply button that writes the file now; the change still applies at the next start.
- Recommendation and default: **A**. One form behaves one way wherever the connector runs, and a Laser/Mill or port change does not need a restart. C adds a button that changes nothing until a restart, which Start already does. A changes accepted behaviour, hence the question. (X2, the desktop Copy form for another computer's address going, can ride on the same question.)

## 10. Decisions for veto (Proposal)

- **X1** The group stands before the Connector group on this computer and after the trust block on another computer.
- **X2** The desktop Copy form for another computer's address goes; the browser keeps it.
- **X3** No Name row on this computer; the name stays the machine's name.
- **X4** Listen port, Reachable and Announce are not in the form on another computer.
- **X5** Machine kind presets from the body's family; a configured connector shows what it reports, no warning.
- **X6** A first setup presets Name from the machine's name and shows the presented key above the slot.
- **X7** After the first setup the trust block appears above the form (as after a pairing) and focus goes to Test connection.
- **X8** Member line "Only an owner changes the connector setup."
- **X9** The fixed mark is said only in the lock line of the form.
- **X10** "Stopped unexpectedly" without a colon when the connector printed nothing.
- **X11** Start after a crash only in the Connector program group, not in the footer.
- **X12** The Apply slot is a kept 28px place; Cancel and Apply are in it only while something differs.
- **X13** Apply greyed in place with its cause ("A job is running", "Not connected", the invalid-row causes); a recorded exception to "Hidden, not disabled".
- **X14** No Apply shortcut; Enter commits a row only.
- **X15** "Set with curvyoctl on this connector" for controller kinds the form does not edit.
- **X16** New texts: "Not applied", "Not set up yet", "· not set up yet", "Name is invalid", "1 to 64 characters", "No answer from the connector in 10 s", "Could not read the connector setup: <cause>", "Setup window closed: restart the connector to open it again", "This connector's key is different", "<Field>: fixed to this machine at the connector", "Fixed to this machine at the connector <name> · curvyoctl fixed off", "Only an owner changes the connector setup.", "Set with curvyoctl on this connector".
- **X17** A row that is both "not set up yet" and of another protocol shows only the version detail (section 13.1).
- **X18** A pick of a "not set up yet" row runs Test; the focus waits on Test connection and goes to Name only on a maintenance answer with the window open, and only if it is still on Test connection (section 13.2).
- **X19** A maintenance answer with the window already closed shows the form read-only with the existing failure line "Setup window closed: restart the connector to open it again" and Apply greyed with it as the cause; the focus stays on Test connection (section 13.3).

## 11. Design-system rows (land with the build; not edited now, except the Find connectors row, applied 2026-12-22)

- **"Connector program group (`0169`)":** add "**Since `crx6`:** the Machine kind row (Laser, Mill; `ToggleGroup` 228) after the heading; on every body with a Connection group (L1 void); on another computer, paired or in maintenance, the same group stands in the Connector group after the trust block, with Name first, without Listen port, Reachable and Announce, with the connector's ports, and the Apply slot (kept 28px place: "Not applied" or "Not set up yet", Cancel outline 64px, Apply in the Apply look 64px, busy while waiting, greyed in place with its cause, failure line under it); a member sees text rows and "Only an owner changes the connector setup."; a controller kind the form does not edit shows text rows and "Set with curvyoctl on this connector"; a fixed connector shows its frozen rows as text and the lock line; the Copy form only in the browser."
- **"Connector group (`0064`)":** the order becomes link line, trust block, Pair row, Connector program (another computer), Controller block; after a first setup the focus goes to Test connection.
- **"Find connectors (`0173`)":** applied 2026-12-22 (section 13.4).
- **"Hidden, not disabled":** the exceptions gain "the Apply button of the Connector program group (`crx6`) and its Detect ports while the link is lost, greyed in place with the cause".
- **Locks (`3q0n` row or section "Machine pane: Settings tab"):** the fixed-machine line shares the lock line's look (`Lock` 12px, muted, "<what> at the connector <name> · <command>").
- No new token, no new component.

## 12. Implementer and tester checklist

- The form's state (editable, read-only member, frozen fixed, unsupported kind, which rows, what the slot shows, Apply's cause) is criterion 10's pure function in a `*-core` crate; the view hands TS rows and texts; TS only lays out.
- **Browser check** (desktop app, a second connector on another address or a second port, virtual GRBL; for checks 1 and 1b the fresh connector must run on another host, another computer, a VM or a network namespace with its own address, since an entry on this computer never carries the mark):
  1. A connector started without `connector.toml` appears in Find connectors as "<address> · not set up yet" under its host name; a pick closes the list, "Testing" shows with the focus on Test connection, then the form mounts and the focus is on Name; set Controller and Apply; the trust block appears, focus is on Test connection, `curvyoctl get-config` shows the setup; reopening Find connectors shows the connector under its configured name without "not set up yet".
  1b. Start a second fresh connector with a short window (`service.timing.maintenance_window`): with the list open its row leaves when the window closes; Test on its typed address shows the form read-only with "Setup window closed: restart the connector to open it again" and the focus stays on Test connection.
  1c. Start a fresh connector by hand on this computer (no `connector.toml`, a second port): Find connectors lists it as plain "127.0.0.1:<port>", without "not set up yet".
  2. Change Baud rate: the slot reads "Not applied"; Cancel restores it; change again and Apply: the slot empties, nothing else appears.
  3. Start a job on the virtual machine: Apply is greyed "A job is running"; the draft stays.
  4. Pair a second app as member: text rows and "Only an owner changes the connector setup."; no field, no Apply.
  5. `curvyoctl fixed on` on the host (per the ADR): Name, Machine kind, Controller and Baud rate turn to text with the lock line; Require Home still applies.
  6. Kill this computer's connector process: "Stopped unexpectedly: <last line>" and Start, no alert, focus unchanged.

## 13. Slice 4: a connector that is not set up announces itself (Frage jf5e A)

ux-engineer, 2026-12-22, for criteria 20 to 25 and `adrs.md` C16 to C21. Linux desktop app only (Find connectors exists nowhere else). No new token, no new component, no new string beyond X16's "· not set up yet"; no hint label, no notice after a success.

### 13.1 The row

- **Name column:** the announced name, which for a connector in maintenance mode is its host name (C16), e.g. "workshop-pi". End ellipsis and full name in the tooltip, as built.
- **Detail column (exact text):** **"<address> · not set up yet"**, e.g. "192.168.1.40:7447 · not set up yet". `<address>` is the built `ip:port`. Lowercase after the middot, one space either side, as "· newer version".
- **An entry on this computer (`127.0.0.1:<port>`) never carries the "not set up yet" mark:** a connector on this computer is set up by the app's own local form (`0169`), and the row would otherwise be a dead end (criterion 23, `adrs.md` C18; 2026-12-22). Such a row reads "<address>" and picks as an unmarked row (`0173` 5.4).
- **One detail, never two (Proposal X17).** `detailOf` decides in this order: protocol newer than the app, "<address> · newer version"; protocol older, "<address> · older version"; `setupOpen`, "<address> · not set up yet"; otherwise "<address>". A protocol the app does not speak is the real obstacle (Test reports it), and two suffixes would push the name into its ellipsis at 228px. Such a row picks as an unmarked row (`0173` 5.4): what a row says is what its pick does.
- **Order, look, arrival:** as built. Rows sort by name, then address; the mark changes neither the sort nor the look (no glyph, no colour); a row that arrives never takes the focus.

### 13.2 The pick (criterion 24; Proposal X18)

1. The pick commits the address into Connector address, as built, and closes the list (the search stops).
2. **The app runs Test itself**, the same call as a press of Test connection (criterion 25: a pick sends only what Test connection sends; nothing is paired or stored before Test and Apply): the link line reads "Testing", Test connection shows its busy look, a failure goes to the link line and to the hidden `role="alert"` (it answers the maker's pick). A marked row runs Test even when its address is already in the field (the 0173 rule "picking the same address changes nothing" stays for unmarked rows): the Test changes nothing at the connector and is how the form appears.
3. **Focus while Test runs: Test connection** (the busy control; it exists for every unpaired address). Focus never drops to the body.
4. **Focus on the answer**, moved only if the focus is still on Test connection (a maker who has tabbed or clicked elsewhere keeps their place):
   - maintenance mode with the window open: the form mounts under the link line and the focus goes to **Name** (section 4);
   - maintenance mode with the window closed: section 13.3, the focus stays on Test connection;
   - a connector that waits for a code (it was configured meanwhile, or the record was stale): the Pair row shows and the focus goes to **Code**, as `0173` 5.4;
   - paired, unreachable, refused, another protocol: the focus stays on **Test connection**, with the answer in the link line as built.
   - A marked row never names this computer (13.1), so the form that mounts is always the another-computer carrier with its Name row.
5. **For the implementer:** `focusPairing` gives up after 6 tries of 100 ms; a Test round trip can take longer (the connect timeout). The Name target is tied to Test's answer (the link store's result for that address), not to a retry count.

### 13.3 After setup completes, or when the window closes

- **The list closes on the pick**, so the maker who sets the connector up sees the change only on reopening Find connectors. Another app with its list open sees it live.
- **Setup completed (first Apply), `advertise` on (true or absent) in the applied config:** the "not set up yet" row leaves and the configured record is registered at once, not at the next start (criterion 22, `adrs.md` C19), so a row under the configured name arrives (a new row id, `address|name`), plain "<address>", at its sorted place; it never takes the focus. A focused leaving row hands the focus on as built (next row, else previous, else Find connectors).
- **Setup completed, `advertise = false` in the applied config:** the row leaves; nothing arrives.
- **No off switch in maintenance mode:** a fresh connector has no `connector.toml`, so `advertise = false` speaks of the applied config only. A connector whose host has no Avahi (or that listens on loopback only) never shows a row (`0173` criterion 16); it is reached by typed address plus Test, as on macOS and Windows.
- **Window closed without a setup:** the row leaves (C19); nothing arrives. The connector stays reachable by typed address.
- **Test against a connector whose window has closed** (typed address, or a pick in the moment before the row leaves; the connector still answers maintenance mode with 0 s left, ADR 0071): the form mounts as section 4 but **read-only in place** (not greyed), the slot reads "Not set up yet" with **Apply greyed in place**, cause "Setup window closed: restart the connector to open it again", and the failure line under the slot shows the same words at once (the existing `MaintenanceClosed` text of section 4.7; it is a state the maker must act on, not a hint). The focus stays on Test connection (Proposal X19; criterion 6 carries it as a dated line of 2026-12-22). A Test after the connector's restart reads the open window and the form turns editable.
- **A stale row** (a record whose withdrawal was missed): its pick runs Test as in 13.2, and the answer decides the focus. No extra text.

### 13.4 Design-system sentence

Added 2026-12-22 to the row "Find connectors (`0173`)" of `docs/design-system.md`, after the pick sentence, which now opens "A pick of an unmarked entry"; wording of 2026-12-22 after the critic's review: "Since `crx6` slice 4: an entry marked `setup=open` (a connector in maintenance mode, under its host name; an entry on this computer never carries the mark) reads "<address> · not set up yet", unless it speaks another protocol, when only the version detail shows; its pick fills the address, closes the list and runs Test with the focus on Test connection (a pick sends only what Test connection sends; nothing is paired or stored before Test and Apply), and moves the focus to the setup form's Name when Test answers maintenance mode with the window open (else as above); with the window already closed the form is read-only with "Setup window closed: restart the connector to open it again" and Apply greyed; the row leaves when the setup completes or the 30-minute window closes, and after the first Apply the configured connector arrives at once as a new row under its name, unless its applied config says `advertise = false`."

## Links

Spec: `specs/crx6-connector-three-ways/specification.md`. Built notes: `specs/0169-connector-launch/ux-notes.md`, `specs/0173-connector-network/ux-notes.md`, `specs/0128-connector-api-and-ctl/ux-notes.md`, `specs/3q0n-machine-setup-and-jog/ux-notes.md`, `specs/cac8-machine-follows-the-controller/ux-notes.md`. Code: `frontend/src/components/workbench/ConnectorProgram.tsx`, `ConnectorProgramRows.tsx`, `ConnectorGroup.tsx`, `ConnectorFind.tsx`, `MachineBody.tsx`, `frontend/src/hooks/useLocalConnector.ts`, `frontend/src/lib/connectorLaunch.ts`, `frontend/src/lib/connectorDiscover.ts`. ADRs: 0071, 0107, xw54.
