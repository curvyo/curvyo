# 0169 Connector launch: UX notes

> **Amended by `specs/0177` (criteria 58 to 60):** criterion 7 holds for Listen port, Reachable and Announce only, every
> other row is applied at once while the connector runs; criterion 27's Copy form is the browser's only.

ux-engineer, 2026-12-01. Covers `specification.md` (criteria 1 to 25) with the customer's answers 486 A, 487 A, 488 B and the decision of 2026-12-01 that every setting lives in the connector's `connector.toml` (the app writes the file and starts the connector, which reads it). Checked against `specs/0064-machine-connector/ux-notes.md` (Connector group), `specs/0118-machine-control/ux-notes.md` (Machine controls footer, section 9), `docs/design-drafts/2026-11-machine-families/ux-unify.md` §4.1 to 4.5 (the Connection group now lives in the machine's body in the **Machines tab**, no longer in a page's Machine block), the built `frontend/src/components/workbench/MachineBody.tsx` (`ConnectionGroup`), `ConnectorGroup.tsx`, `MachinesTab.tsx`, `InlinePickList.tsx`, `ShareInviteJoin.tsx`, `curvyo-connector-core/src/config.rs`, `curvyo-connector-server/src/args.rs`, and `docs/design-system.md` (rows "Connector group (`0064`)", "Machine block (profile picker)", "Hidden, not disabled", "Properties panel: File tab" Inline check; conventions "No notice after a success", "Bar overflow", "Inline confirm", "Armed action"). Customer rules applied: no popups and no dialog of our own, labels name a control or a state only, no operating tips or hint labels (2026-10-16), no notice after a success (2026-10-31). Choices marked (Proposal) are vetoable at the demo; section 13 lists them as L1 to L16.

## 1. Where it lives

- **Machines tab, the unfolded body of a maker's laser machine, inside its "Connection" group.** The spec and the brief say "Machine tab" and "Machine block": since ux-unify §4.1 (2026-11-28) the Connection group is only in the Machines tab; the page's Machine group keeps the profile pick and the "…" button. Nothing changes in the Document tab, the Operations tab, the Machine controls footer, the strip, the rail or the status bar.
- **New sub-group "Connector program"** between the Connector address row and the existing "Connector" sub-group (Test connection, pairing, Controller block). Order follows the way in: where to reach it, start it, pair with it, see its controller.
- **Laser machines only (L1).** CNC bodies also have a Connection group, but `connector.toml` has no spindle key (the spindle flag is out of scope), so a CNC connector started from the file would expect laser mode. CNC keeps its Connection group as today until a spindle key exists (for the PO and the architect).
- **One connector per computer.** The group shows the one `connector.toml` of this computer's connector, the same in every laser machine's body; editing it in one body changes what the others show. The heading says "program", not the machine's name, for that reason.
- Content width 244px, controls 28px (36 coarse), 4px between controls, 8px between rows of different kinds, as the rest of the body.

## 2. One source of truth: the profile's Controller port and Baud rate fold in (L2)

The profile record's **Controller port** and **Baud rate** are stored and shown but read by nothing that reaches a connector (checked: only `machinesView.ts`, `useWorkbenches.ts` and the library and laser crates' storage). With the settings now in `connector.toml`, two port rows would be two answers to one question. So:

- The Connection group of a laser machine reads: heading "Connection", **Connector address**, then the Connector program group (whose Serial port and Baud rate rows stand where Controller port and Baud rate stood), then the Connector group. The two profile rows are no longer shown.
- On the first open with no `connector.toml`, the form starts from that machine's stored Controller port and Baud rate (when the port is detected) so nothing the maker typed earlier is lost.
- Whether the record keeps or drops the two fields is the architect's (`adrs.md`). This removes accepted rows, so the lead puts it to the customer (question U1 in the report); the default is the fold.

## 3. Which form the group takes

| Case | Form |
|---|---|
| Desktop app, Connector address empty or naming this computer (`localhost`, `127.0.0.1`, `::1`, with or without a port) | **Start form** (sections 4 to 8): status, Start/Stop, the setting rows |
| Desktop app, Connector address naming another computer | **Copy form** (section 9): the setting rows, the `connector.toml` text and the start command to copy (L3: that computer's file can be prepared here as in the browser) |
| Browser build | **Copy form**, for every laser machine |
| Built-in machine | no group (built-ins have no Connection group in the Machines tab) |

The form changes when the Connector address is committed, never while it is typed.

## 4. Start form, top to bottom

1. **Heading row (28px).** "Connector program" (`h4`, 14px `--toolbar-icon`, as "Connector") at the left; at the right the **Start / Stop** button (section 5).
2. **Status line.** 12px, wraps, at most 3 lines, `overflow-wrap: anywhere`; the texts of section 6. Always present in the Start form (there is always a state).
3. **Pending line**, only while a shown value differs from what the running connector started with: "Applies at the next start" (12px `--panel-muted-fg`; criterion 7). Gone when not running or after the next start.
4. **Listen port** (`EntryField`, label "Listen port", 112 wide, right-aligned, `inputMode="numeric"`, range 1 to 65535, default 7447) and at its right **Reachable from other computers** (section 7).
5. **Serial port** pick (196) and **Detect ports** (28) (section 7).
6. **Baud rate** (`EntryField` 228, as the profile's row was: 1 to 4,000,000, default 115,200). Absent with the fake controller.
7. **Require Home before a job** (`ToggleButton`, panel look, `House` glyph, full width; on writes the key of criterion 19).
8. **Advanced** fold (section 8).

Every row stays editable in every state: a change while the connector runs is written and marked by the pending line, never applied to the running connector (criterion 7).

## 5. Start / Stop

One slot, one outline text button (the body's `TEXT_BUTTON`, 28px, 36 coarse), `Power` 14px glyph and a short label; the accessible name says the object. Start and Stop never apply at once (the `0064` Start/Resume slot precedent).

| State | Label | Accessible name and tooltip | Enabled |
|---|---|---|---|
| Not running, Not started, Stopped unexpectedly | "Start" | "Start connector program" | yes, unless a row is invalid or no serial port is chosen: then `aria-disabled` 40%, cause in the tooltip's second line and `aria-description` ("Listen port is invalid", "Baud rate is invalid", "Homing timeout is invalid", "No serial port") |
| Starting | "Start" | busy: `aria-busy`, `LoaderCircle` turning, `aria-disabled` | no (up to 10 s, criterion 1) |
| Running, started by this app (this session or an earlier one, criterion 2) | "Stop" | "Stop connector program" | yes |
| Running while a job runs (Running, Paused, Homing, Framing, a jog moving) | "Stop" | armed: "Stop connector program and the running job" | **Armed action**, `--destructive` (the job ends; L4) |
| Running, not started by this app | "Stop" | "Stop connector program", cause "Started outside Curvyo" | no, greyed in place |
| Stopping | "Stop" | busy as above | no |

- Greyed in place, not hidden (L5): the `0064`/`0118` exception to "Hidden, not disabled" for machine controls, so the slot never empties under the pointer.
- **Start** writes the file (criterion 6), starts the program, keeps the focus on the slot (it becomes Stop). A press within 400ms of the label change is ignored (the Armed action guard), so a double click cannot start and stop.
- With an empty Connector address, Start also writes `127.0.0.1:<listen port>` into it (library write, no History step), so the Connector group below can reach what was started (L6).
- After "Running on port <n>" the Connector group below reads `Status` once, as when it is shown (`0064` Q16). Pairing is unchanged: the Pair row as built (criterion 16; who owns a first connector is the architect's).
- **Stop** of an idle connector acts at once and never asks (nothing is lost). The safety Stop of a job stays the footer's `Square`, which never asks.
- No connector action is a History step; Ctrl+Z never touches the file or the program.

## 6. Status texts

Look: neutral `--toolbar-icon`, transient words `--panel-muted-fg`, failures `--destructive` with the 12px `CircleAlert` before them (shape, not colour alone). `role="status"` (polite); a failure that answers the maker's own press is also written to a hidden `role="alert"` (the `0064` link line).

| When | Text | Look |
|---|---|---|
| Nothing answers on the listen port and this app holds no process | "Not running" | neutral |
| After Start until the connector answers (criterion 1) | "Starting" | muted |
| Answering on the listen port | "Running on port <n>" | neutral |
| Start pressed while a connector already answers there (criterion 10) | "Already running on port <n>" | neutral; nothing started |
| After Stop until the process exits | "Stopping" (Proposal, new text) | muted |
| Port held by another program (criterion 9) | "Not started: port <n> is already in use" | failure |
| Binary missing (criterion 11) | "Not started: connector program not found in <folder>" | failure |
| Binary not executable (Proposal, new text) | "Not started: no permission to run <path>" | failure |
| No answer within 10 s | "Not started: no answer on port <n> in 10 s" (Proposal) | failure |
| `connector.toml` unreadable or refused by the check (criterion 13) | "Not started: <field>: <reason>" (the connector's words) | failure |
| The file cannot be written (Proposal, new text) | "Could not write connector.toml: <cause>" | failure, also on a row commit |
| Exit not seen within 10 s of Stop (Proposal) | "Did not stop in 10 s" | failure; Stop enabled again |
| The process ended by itself (criterion 20) | "Stopped unexpectedly: <last output line>" | failure; never restarted by the app |

- A serial port that does not open is **not** a start failure: the connector runs and the Controller block below shows its existing words ("No permission for <port>", "Port <port> not found", "Port <port> is in use", "Cannot open <port>", `0127`, `0118` W10). No guide hint is added (criterion 12's hint is an operating tip; L7).
- "Stopped unexpectedly" carries the last output line, which is the readable output of criterion 25; there is no log view (L8).
- The line keeps its text while the group is shown; it is not stored. Folding the body or leaving the tab ends the following, nothing else (section 11).

## 7. Setting rows

**Listen port and Reachable from other computers.**
- Listen port 112 x 28, then 4px, then the `ToggleButton` "Reachable from other computers" (icon look, `Network` glyph, 28 x 28, tooltip and name are the label; `aria-pressed`). Off writes `listen = "127.0.0.1:<port>"`, on `"0.0.0.0:<port>"` (the PO's Proposal of criterion 17; L9: a switch, not a checkbox, as every on/off of the body). The space between the two stays empty.
- **One port, two places (L6).** While the Connector address names this computer, committing a Listen port also rewrites the address's port, and committing a local address with a port also sets Listen port. The two never disagree, so the app never starts a connector it cannot reach.
- Out of range: refused in place with the `EntryField` message "1 to 65535", the old value stays, Start greys with "Listen port is invalid" until it is fixed (criterion 8).

**Serial port and Detect ports (desktop).**
- An `InlinePickList` button 196 x 28, label "Serial port: <value>" ("Serial port: none" before a choice), the path cut at the start with an ellipsis, the full path in its tooltip and name. 4px, then the symbol button **Detect ports** (`RefreshCw`, 28 x 28, name and tooltip "Detect ports").
- The list detects the ports afresh each time it opens; Detect ports detects again in place, open or closed (criterion 5's refresh). While detecting (normally under 100ms), Detect ports is busy.
- Rows: each detected port (name the path, detail the USB product text when the OS gives one), then **"Other port…"**, then "Network machine" (`0173`), then **"Fake controller (no machine)"**, always last. "Other port…" (criterion 29) shows a "Serial port" `EntryField` (228, free text) under the Controller button, focused; a commit or Escape hides it. No port: one muted, non-selectable line "No ports found" above the fake row.
- A chosen port that is not detected now (unplugged, or written by `curvyoctl`) stays chosen and stays the first row, detail "Not found"; nothing is replaced by itself.
- Picking the fake controller writes the fake controller kind; Baud rate and Homing timeout leave (they do not apply: hidden, not greyed); picking a port brings them back with their last values.

**Baud rate.** As the former profile row: `EntryField` 228, thousands comma, "1 to 4,000,000" on a refusal (criterion 8).

**Require Home before a job.** `ToggleButton` panel look, `House` glyph, label "Require Home before a job", `aria-pressed`. The refusal it causes, "Home the machine first" (criterion 19), shows where Start was pressed: the Machine controls footer's state line, failure look (`0118` section 5).

## 8. Advanced fold

- A 28px disclosure row: `ChevronRight` (folded) / `ChevronDown` 14px and "Advanced" in the 11px semibold `--panel-muted-fg` of the Machines tab's family headers; `aria-expanded`, `aria-controls`. **Folded by default**; open or folded is remembered for the app session (as the family sections), not stored, not a History step.
- Folded, its rows are not in the DOM or the Tab order. While folded and a row differs from its default, the "Bar overflow" marker: a 6px `--editor-accent` dot with a 1px `--panel-bg` ring right after the word, and the description "Changed: Homing timeout" / "Changed: Log level" / "Changed: Homing timeout, Log level" (L10).
- Rows, 4px apart:
  - **Homing timeout** (`EntryField` 228, label "Homing timeout", suffix "s", right-aligned, whole seconds 10 to 3600, default 120; refusal "10 to 3600 seconds", Start greys with "Homing timeout is invalid"; criterion 23). Absent with the fake controller.
  - **Log level** (`InlinePickList` 228, label "Log level: Info"; rows Error, Warn, Info, Debug; criterion 24).

## 9. Copy form (browser build; desktop with another computer's address)

Same heading "Connector program" with no button at its right, no status line, no pending line. Then:

1. The setting rows of section 7 and the Advanced fold, with one difference in the browser, which cannot list ports: the Serial port row is a **Controller** pick (228, rows "Serial port" and "Fake controller (no machine)"), and with "Serial port" an `EntryField` "Serial port" (228, free text, left-aligned, e.g. `/dev/ttyUSB0`) under it. No Detect ports. On the desktop with a remote address the row is the same free-text pair (that computer's ports cannot be detected from here).
2. **connector.toml block.** A 28px row: "connector.toml" (12px `--panel-muted-fg`) at the left, **Copy** at the right. Under it a read-only monospace 12px block (`--field-bg`, 1px `--field-border`, `rounded-md`, 8px padding, `select-text`, wraps with `overflow-wrap: anywhere`, no inner scroll: the file is about 10 lines). Its first line is a TOML comment with the file's place for the guessed system (`# ~/.local/share/curvyo-connector/connector.toml` on Linux, `# ~/Library/Application Support/curvyo-connector/connector.toml` on macOS, `# %APPDATA%\curvyo-connector\connector.toml` on Windows; L11), then exactly what Start would write for these rows (criterion 18). `name` is the architect's (criterion 16).
3. **Command block.** The same row with "Command" and **Copy**, then the block `curvyo-connector-server`.
- **Copy** (the Share invite's button): outline text button, 28px, fixed width for its longest label so nothing moves; "Copy", then "Copied" for 2s (`role="status"`, no other notice); when the clipboard refuses, "Select and copy" and the block's text is selected. Each block's Copy copies only its own block.
- Nothing here starts, checks, writes or sends anything. The Connector group below shows "Needs the desktop app" in the browser as built.
- No line "The desktop app can start this for you." (operating tip, L7).

## 10. Closing the app while a job runs (487 A)

- **Trigger:** the window close, Ctrl+Q / Cmd+Q or Alt+F4 while the app follows a connector on this computer that reports Running, Paused, Homing, Framing or a moving jog. Without a readable status there is no ask. The connector program keeps running in every answer (487 A).
- **Place:** the File tab's Inline check slot, as the unsaved-changes check raised by the window close (design-system "Properties panel: File tab", Inline check): it shows the panel body and the File tab, the sentence and three buttons, focus on Cancel. With unsaved changes too, the unsaved check comes first; this check follows only after Save or Discard (L12).
- **Sentence** (12px, at most 3 lines): "A job is running on the connector. Stop it before Curvyo closes?"
- **Buttons**, one row, 8px apart, 28px, 12px labels (L13: the 76px Inline check width does not fit three of these labels in 244px): **Cancel** (outline, focused, 64px), **Stop job** (`--destructive`, ignores presses for 400ms, 72px), **Keep running** (Apply look, 92px).
- Cancel or Escape: nothing happens, the app stays open, the previous tab returns. Keep running: the app closes, the job and the connector run on. Stop job: the app sends Stop, the button is busy until the connector reports the job stopped, then the app closes; with no confirmation in 5s the slot shows "Could not confirm the machine stopped" (existing words, `role="alert"`) and the app stays open.

## 11. Page switch, tab switch, empty states

- The Machines tab is not per page: a page switch changes nothing here. Leaving the tab, folding the body or another machine unfolding stops following the status; the program and the file are untouched. Showing the group again reads the state once (as `0064` Q16) and follows it while shown.
- First open with no file: the rows show the defaults (Listen port 7447, Reachable off, the stored port if detected else "Serial port: none", 115,200, Require Home off, Homing timeout 120, Log level Info) and "Not running". No placeholder text, no "not configured" line.
- A file written by `curvyoctl`: the rows show its values; keys the app does not own stay as they are (criterion 13). A file the app cannot read: the rows show the defaults and the status reads the "Not started: <field>: <reason>" text without a press, Start enabled (it fixes only the keys it owns).

## 12. Keyboard and accessibility

- **Tab order of the Connection group:** Connector address, Start/Stop, Listen port, Reachable from other computers, Serial port (or Controller and Serial port), Detect ports, Baud rate, Require Home before a job, Advanced, (Homing timeout, Log level), then the Copy buttons in the Copy form, then the Connector group as built. Greyed Start/Stop keeps its Tab stop and tooltip.
- Pick lists as built (Enter or Space opens with focus on the first row, arrows, Home, End, Escape returns focus to the button, Tab leaves). Escape in a field reverts it, as every `EntryField`.
- The group is a `section` named "Connector program"; the status line `role="status"`; the pending line inside the same live region's container so it is read once when it appears; the code blocks are `pre` elements named by their row ("connector.toml", "Command").
- Focus after Start or Stop stays on the slot; after Stop job in the close check, on the busy button. Focus never drops to the body.
- Contrast: existing tokens only, as `0064` §12; greyed controls at 40% carry their names. No new token, no new component, no emoji. New glyph uses: `Power`, `Network`, `RefreshCw` (already in the app), `House` (Home's glyph, here on a switch).

## 13. Decisions for veto (Proposal)

- **L1** Laser machines only; CNC waits for a spindle key in `connector.toml`.
- **L2** The profile's Controller port and Baud rate rows fold into the group's Serial port and Baud rate (customer question U1).
- **L3** Desktop with another computer's address shows the Copy form, so that computer's file can be prepared.
- **L4** Stop arms (destructive) only while a job runs; an idle Stop acts at once.
- **L5** Start/Stop is greyed in place with its cause, a recorded exception to "Hidden, not disabled".
- **L6** One port: Listen port and a local Connector address's port follow each other; Start fills an empty address with `127.0.0.1:<port>`.
- **L7** No operating tips: no "The desktop app can start this for you.", no guide hint on serial failures.
- **L8** No log view; the last output line in "Stopped unexpectedly" is the readable output.
- **L9** "Reachable from other computers" is a switch (`Network`), default off.
- **L10** Advanced folded by default, with the changed-value dot.
- **L11** The `connector.toml` text starts with a comment naming its place for the guessed system.
- **L12** On close, the unsaved check first, then the job check, in the same slot.
- **L13** Close check buttons Cancel, Stop job, Keep running at 64/72/92px with 12px labels.
- **L14** Detect ports beside the pick, and every opening of the list detects again.
- **L15** New texts: "Stopping", "Not started: no permission to run <path>", "Not started: no answer on port <n> in 10 s", "Could not write connector.toml: <cause>", "Did not stop in 10 s".
- **L16** The browser's Controller pick (Serial port / Fake controller) with a free-text Serial port.

## 14. For the product owner and the architect

- **PO:** "Machine tab" and "Connector block" read "Machines tab, Connection group" (ux-unify §4.1). Criterion 4's sentence "Leave the connector running or stop it?" becomes section 10's sentence and buttons (the connector runs on in every answer, 487 A). Criterion 5 "refresh button" is Detect ports (L14). Criterion 11 "names the folder searched" is the text "Not started: connector program not found in <folder>". Criterion 12's guide hint and the browser line "The desktop app can start this for you." are operating tips (L7). Add the L15 texts and "Applies at the next start" as fixed texts.
- **Architect:** when the file is written (each row commit or at Start; the UX only needs that the rows show what the next Start uses and that this survives closing the app); whether the profile record keeps `controller_port` and `baud_rate` (L2); how the app knows a running connector is its own after a restart (criterion 2; "Started outside Curvyo" otherwise); the job states that count as "running" for the close check and the armed Stop; the `name` key the app writes; the default state directory paths of L11 (`dirs::data_dir()` in `main.rs`).

## Design-system rows to add with the build

- New row **"Connector program group (`0169`)"** after "Connector group (`0064`)": sections 3 to 9 in one paragraph.
- "Hidden, not disabled": the `0064`/`0118` exception gains "the Start/Stop button of the Connector program group (`0169`)".
- "Machine block (profile picker)": the Connection group's Controller port and Baud rate rows are replaced by the Connector program group for laser machines (L2).
- "Properties panel: File tab", Inline check: the window close also raises the running-job check (section 10).
- No new token.

## Links

Spec: `specs/0169-connector-launch/specification.md`. Built notes: `specs/0064-machine-connector/ux-notes.md`, `specs/0118-machine-control/ux-notes.md`, `docs/design-drafts/2026-11-machine-families/ux-unify.md`. Code: `frontend/src/components/workbench/MachineBody.tsx`, `frontend/src/components/workbench/ConnectorGroup.tsx`, `frontend/src/components/workbench/MachinesTab.tsx`, `frontend/src/components/InlinePickList.tsx`, `frontend/src/components/panel/ShareInviteJoin.tsx`, `curvyo-connector-core/src/config.rs`, `curvyo-connector-server/src/args.rs`.
