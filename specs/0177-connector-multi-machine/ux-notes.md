# UX notes: Connector with several machines (`0177`)

ux-engineer, 2026-12-30, revised 2026-12-31 after the customer's answers (section 13). For `specification.md` of 2026-12-31 (criteria 1 to 62). Section 14 lists what is open with the product owner and the architect. **(Proposal)** marks a choice of these notes, vetoable at the demo; section 12 numbers them M1 to M25.

Read for these notes: `frontend/src/components/workbench/` (`MachineBody.tsx`, `ConnectorProgram.tsx`, `ConnectorProgramRows.tsx`, `ControllerPick.tsx`, `ConnectorGroup.tsx`, `ConnectorSetup.tsx`, `ConnectorPick.tsx`, `ConnectorsSection.tsx`, `MachinesTab.tsx`), `components/panel/MachineControls.tsx`, `components/machinePane/MachinePane.tsx`, `components/InlinePickList.tsx`; the UX notes of `crx6`, `0169`, `0173`, and `yccg` section 22; `docs/design-system.md` rows "Connector group", "Connector program group", "Machine controls", "Machines tab", "Hidden, not disabled", conventions "Inline delete confirm", "Armed action", "No notice after a success", "List row"; `docs/ui-elements.md` sections 11, 17, 18. Nothing here was tried in a running app.

Words: a **machine profile** is Curvyo's machine (a row of the Machines tab). A **machine** is an entry of the connector.

## 1. The three places

| Question | Place | Section |
|---|---|---|
| What machines does this connector have? Add, rename, remove, **Add to my machines** | Machines tab, **Connectors** section (built by `yccg` d), once per connector | 2, 3, 4 |
| Which of them does this profile drive? | the profile's Connection group, the **Machine pick**, only when there is something to choose | 5 |
| How is this machine set up? | the profile's **Connector program** form | 6 |

- **The list is not repeated in each profile's body (M1).** Criterion 19 asks for each connector once, and `yccg` 22.4 (D3) keeps this place for `0177`. Three profiles on one connector would otherwise show the same list three times.
- **One machine looks as today.** The Connection group of a profile on a one-machine connector has the same rows in the same order as now: no Machine pick, no new Name row, no caption. New are only the folded connector row in the Connectors section and, on this computer while the connector runs, the Apply slot (6.2).

## 2. The Connectors section

### 2.1 Which connectors it lists

- Every connector this app knows, one row each: this computer's (once its `connector.toml` exists, running or not), those paired by address, and the device group's enrolled ones as built. A connector that is both paired by address and enrolled is one row (the key match of `yccg` 22.5).
- With no connector known and no device group on a cloud, the section is absent. Without a device group there is no **Enrol** button and no cloud word (`yccg` criterion 90 stays true).
- Order: this computer first, then by name.

### 2.2 The connector row

As built (40px, 44 coarse: chevron, `Server`, name 14px, line 2 12px). Line 2, the first that holds; the enrolled rows keep their built table:

| Line 2 | When | Look |
|---|---|---|
| "This connector's key changed" | the pinned key does not match | `--destructive`, `CircleAlert` 12px |
| "This computer · Not running" | this computer's connector is stopped | muted |
| "Connection lost" / "Offline" / "Connecting..." | as built; this computer's connector runs and the page has no connection yet: "Connecting..." with the machines of its file | muted |
| "<where> · No machines" | reachable, empty list | `--toolbar-icon` |
| "<where> · <state>" | reachable, one machine | `--toolbar-icon` |
| "<where> · Router: Alarm" | reachable, several, and a machine's pill has the failure look (the first in the list; the full state is in its row) | `--destructive`, `CircleAlert` 12px |
| "<where> · 3 machines" | reachable, several | `--toolbar-icon` |

`<where>` is "This computer", the address ("192.168.1.40:7447"), or for an enrolled connector the built path word.

**Open or closed.** Remembered as built (`curvyo.connector-rows-open`), closed by default. A connector that is listed for the first time with several machines or none starts open, and a row opens when a second machine is added to it **(M2)**.

### 2.3 The open body

```
v [Server] Workshop PC                                 40
           This computer · 3 machines
   Ortur LM3                              [trash]      40   indent 16, width 228
   Laser  (Running 42 %)
   Router                        [bookmark][trash]     40   Router has no machine in Curvyo
   Mill  (Idle)
   Cutter                                 [Lock ]      40
   Plotter · fixed  (Alarm)
   [+ Machine]                                         28
   Belongs to   Marc's workshop                             the built rows
   This app     Owner
   Key          ab12 cd34 ...
   [Forget pairing]                                    28   paired by address only
```

- The body's rows share one indent of 16px, so they are 228 wide, the width of the profile body's controls and of the add form.
- Order: machine list, **Machine** button (or the member line), then the built rows, Forget pairing (section 9), Rotate credentials last.

### 2.4 The machine row

40px (44 coarse), two lines, 4px between rows, List row look:

- **Line 1:** the name, 14px, end ellipsis, full name as tooltip. Width 196 (228 less the 28px slot and 4px), 164 beside the button of 2.6.
- **Line 2:** the kind word 12px `--panel-muted-fg`, 6px, the **state pill**. The kind stands first because its width never changes. Kinds: **Laser**, **Mill**, **Plotter**. The port is not here; it is in the form.
- **Right slot, 28 x 28 (36 coarse):** the trash (owner), `Lock` (fixed machine), or empty (member). Left of it, only for a machine without a machine in Curvyo, the button of 2.6.
- The row opens nothing. Setup is edited in the form of a profile that uses the machine (section 6).

**State pill** (`StatePill`, the geometry of the built `DuePill`: 16px high, round ends, 6px side padding, 11px semibold). Two looks: neutral (1px `--toolbar-icon` at 25 %, ink `--toolbar-icon`) and failure (`--destructive` ground, white ink). The word carries the state, never colour alone.

| Pill | State | Look |
|---|---|---|
| Idle, Sending, Ready, Paused | as `machine_state_text` | neutral |
| Running 42 % | Running | neutral |
| Waiting | "Waiting for the start at the machine" (full text in tooltip and accessible name) | neutral |
| Homing, Framing, Jogging, Focusing, Pulsing | the same states | neutral |
| No controller | nothing connected, no cause known | neutral |
| No controller | with a cause, e.g. "Port /dev/ttyUSB0 not found" (in tooltip and accessible name) | failure |
| Lost the controller | link lost (criterion 10) | failure |
| Alarm | alarm (its text in tooltip and accessible name) | failure |
| Controller failed | criterion 11 | failure |

No pill while the state is unknown (connector stopped or out of reach): never a guess. Pills change in place and are not live; the footer of the open page announces.

### 2.5 States of the list

| State | Rows | Right slot | Under the list |
|---|---|---|---|
| Owner, reachable | names, kinds, pills | trash | **Machine** |
| Owner, a job on A | as above | A's trash greyed (3.3), the others active | **Machine** active |
| This computer, connector stopped | names and kinds from the file, no pills | trash | **Machine**; all three acts edit `connector.toml` (criterion 53) |
| This computer, running, "Started outside Curvyo" | as this app's role: an owner or member pairing as above; without a pairing names and kinds from the file, no pills | trash only for an owner | **Machine** only for an owner; without a pairing nothing |
| Out of reach | the last list read in this session, no pills | trash greyed "Not connected" | **Machine** greyed "Not connected" |
| Empty | none; line 2 says "No machines" | - | **Machine** |
| Member | names, kinds, pills | empty | "Only an owner changes the connector setup." (12px muted) |
| Owner, desktop, path is the cloud | as owner | greyed "Use the local network for this" | **Machine** greyed, same cause |
| Browser | names, kinds, pills | empty | nothing |

- **Add to my machines** (2.6) does not depend on this table: it changes this app only, so a member, the browser and the cloud path get it too, and it is never greyed.
- **Member: absent, not greyed.** Rights are drawn, not greyed (house rule), and criterion 52 offers a member none of the three. Greying is only for a state that passes: a job, a lost link, the path.
- **Cloud:** the connector refuses setup over the cloud channel (`yccg` `adrs.md` d.2.4, d.2.12), so the list is there to see. In the browser the path never changes, so the controls are absent instead of permanently grey.

### 2.6 Add to my machines (Frage x3wg C, criteria 61, 62)

A machine of the connector that has no machine in Curvyo gets a button at its row. One press makes the Curvyo machine, bound to this connector and machine id.

- **Look (M21):** symbol button `BookmarkPlus`, 28 x 28 (36 coarse), 4px left of the right slot, so the trash never moves. Where the row has no right slot (member, browser) it stands in its place. A label does not fit: "Add to my machines" would leave about 60px for the name. The glyph is the one of "Save as machine" and "Save to library" in this tab; `Plus` stands for **Machine** right below the list.
- **Words:** tooltip "Add to my machines", accessible name "Add Router to my machines".
- **Absent**
  - when a Curvyo machine of this app is bound to this connector and id, by address or through the cloud;
  - on a one-machine connector while a Curvyo machine without an id is set to it (that one takes the machine, 5.1);
  - while the machine has no id yet (this computer's file of an older format before its first start or edit);
  - when its family is switched off in this Curvyo: the new machine would not be in the list;
  - while the name is being edited (the field needs the width).
- It comes back when the last Curvyo machine bound to it is deleted or bound elsewhere.
- **Never greyed.** It sends nothing to the connector, so a job, a lost link, a stopped connector or the cloud path do not matter.
- **What it makes:** a machine of the family (Laser: laser, Mill: CNC, Plotter: plotter) with the family's Blank machine values, named after the connector's machine (a taken name is numbered). The connection is the way this app reaches the connector: its address, `127.0.0.1:<port>` on this computer, or the enrolled connector. No pairing code. It is the built step "Add machine"; no page changes. Travel and power that the controller reports arrive through the built "Differs from machine" block.
- **Afterwards (M22):** the new machine stands in the Machines list at its sorted place, open, scrolled into view, with the **focus on its name**. No Name field opens, because the name is given (`F2` changes it). The button is gone from the row. No notice.
- **Not saved:** the tab's built alert "Could not save the machine. Nothing was changed."; the button is back and has the focus.

## 3. Rename and remove

### 3.1 Rename

- `F2` or a double-click on the name, as every row of the Machines tab. A 24px `RenameField`, 196 wide, text selected. Enter writes, Escape cancels, blur commits a valid name.
- It takes effect at once (criterion 53). While the answer is out the row shows the new name with `aria-busy`. No notice.
- Refused in the field, which stays open: "1 to 64 characters", or "Another machine has this name" (criterion 3).
- Unanswered or refused by the connector: the old name returns and the failure line (3.4) says why.

### 3.2 Remove

The Inline delete confirm, unchanged: trash, the row turns `--destructive-soft`, the trash fills `--destructive`, a press within 400 ms is ignored, the second press removes; it disarms after 4 s, on Escape and on a press elsewhere. It uses the tab's one `useDeleteArm`, so one trash is armed in the whole tab.

- Tooltips "Remove" and "Press again to remove". Names "Remove Router" and "Press again to remove Router. Its job list and job log go too."
- The row leaves when the connector confirms (busy `LoaderCircle` in the slot until then). No notice.

### 3.3 When it cannot be removed

The trash is greyed in place (40 %, `aria-disabled`, cause as the tooltip's second line and `aria-description`), as `crx6` does with Apply, so nobody arms a press that will be refused **(M3)**:

| Cause | When |
|---|---|
| "A job is running on this machine" | a job is received, ready, running, paused or waiting for its start |
| "Jobs are waiting on this machine" | only its job list holds jobs |
| "The machine is moving" | homing, jogging, framing, focusing, pulsing (the built text) |

- A state change that brings one of these causes disarms an armed row.
- **Keyboard:** the trash is not a Tab stop, so the focused row carries the cause in its `aria-description`. `Delete` on such a row arms nothing and says the cause once in the polite status region.
- "Not connected" and "Use the local network for this" (2.5) work the same way.

### 3.4 Failure line

Directly under the row it belongs to: 12px `--destructive` with `CircleAlert`, at most 3 lines, also said once in a hidden `role="alert"`. It shows the refusal of a race (a job started between the two presses: "A job is running on this machine"), "No answer from the connector in 10 s", or the connector's own reason. It goes with the next press in the list.

### 3.5 A fixed machine

No rename, no trash. The slot holds `Lock` 16px (not a button) with the tooltip "Fixed to this machine at the connector". Line 2 reads "Laser · fixed" and the pill, so the word is there without a tooltip. `F2` and `Delete` do nothing. This amends `crx6` X9 (the mark was said in the form only), because criterion 54 asks for the reason in the row.

## 4. Add machine

### 4.1 The button

Bar button `Plus` with the label **Machine**, the form of the built "Task" and "Add-on" buttons. Accessible name and tooltip: "Add machine to Workshop PC" **(M4)**. The tab's top button is already labelled "Add machine" and adds a profile, so two equal labels would stand in one tab.

### 4.2 The form (`MachineAddForm`)

It replaces the button in place. The new row then appears where the form was.

```
+-------------------------------------------+
| Name  Machine 2                           |  228
| [   Laser    ][    Mill    ]              |  228
| Controller: none                 v  [ R ] |  196 + 4 + 28
| Baud rate                         115,200 |  228 (or Host 228, Port 112)
| [X Cancel     ]        [      Add       ] |  110 + 8 + 110
| ! failure line                            |
+-------------------------------------------+
```

- **Surface:** in the Connectors section the form box ground (`--toolbar-bg`, 8px radius, 8px padding, no border), 244 wide without the body's indent, so 228 inside. In the Connection group (section 5) the same rows without a box, because the column itself is 228. One component.
- **Name:** `EntryField` 228, prefix "Name", accessible name "Machine name". Preset "Machine <n>", the lowest free number; from a profile's pick the profile's name, with " 2" and so on when taken. Focused on open, text selected.
- **Machine kind:** the built `MachineKindRow`. Preset Laser; from a profile the profile's family.
- **Controller, Detect ports, Baud rate, Host, Port:** the built `ControllerPick` and rows, with "Other port…", "Network machine" and "Fake controller (no machine)", and the ports of the connector's computer.
- **Not in the form (M5):** Require Home, Homing timeout and Log level. A new machine takes the defaults; they are changed in the profile's form.
- **Add** (primary) is greyed in place with the built causes: "No controller", "No port", "No host", "Name is invalid" and so on; a device another machine drives reads "Used by another machine". The form says a refused value in its flow, under the field, because its buttons stand right below. Waiting: busy, rows inert.
- **Enter** in a field commits that field; it does not press Add (as `crx6` X14). **Escape** in an edited field reverts it, anywhere else it is Cancel.
- **Done:** the form closes, the row is in the list and has the focus. No notice. **Cancel:** the focus returns to the button.

### 4.3 A device another machine uses (criteria 15, 48)

Everywhere `ControllerPick` stands:

- A detected port of another machine stays in the list, `aria-disabled`, second line **"Used by Router"** (`InlinePickList` has `disabled` and `status`). The arrows reach it.
- The same port under "Other port…", or the same host and port, is refused in its field: "Used by Router".
- The fake controller is never taken.

## 5. The Machine pick of a profile

### 5.1 When it shows

A machine made with "Add to my machines" is bound from the start and follows the rows "bound".

| Connector has | This profile | Pick |
|---|---|---|
| one machine | bound to it | **absent** |
| one machine, and no profile of this app holds a machine id for this connector | no machine id | **absent**; it takes the machine and stores the id, and so does every other profile already on this connector (criterion 41) |
| one machine that another profile already holds by id | no machine id, set to this connector later | "Machine: none" (criterion 49) |
| several | bound | "Machine: Router" |
| several | no machine id | "Machine: none" |
| none | any | "Machine: none" |
| any number | bound to a removed machine | "Machine: none" and the removed line (5.4) |

- It never picks by itself in the last five rows, even when one machine is left.
- Two existing profiles on a one-machine connector therefore both go on working, whichever connects first.
- Duplicating a profile copies its machine id with its address, so two profiles for one machine (two heads, for instance) still work.
- Fresh computer, no `connector.toml` yet: no pick. The Start form is as today, and Start makes the connector with one machine and binds this profile (criterion 31).

### 5.2 Look and rows

`InlinePickList`, 228 x 28 (36 coarse), the `TEXT_BUTTON` look of the Controller pick. Label "Machine: Router", accessible name "Machine of Ortur LM3 on Workshop PC: Router". A long label is cut with an ellipsis on its one line; the tooltip has the whole one (the Controller pick too, there with the whole port).

- **Rows:** the connector's machines in its own order. Name, detail the kind word, and as second line "Used by Ortur LM3" when another profile of this app uses it. That machine can still be picked. The bound one is `selected`.
- **Every kind is listed**, a plotter on a laser profile too: the operator knows the machine.
- **Last row "Add machine…"** (`Plus`), for an owner who can change the setup (2.5). It opens the form of 4.2 under the pick, and the new machine is bound to this profile. It stays beside "Add to my machines", because that button always makes a second, blank Curvyo machine: a machine that already exists in Curvyo, made from the machine database for instance, gets its controller here. A member sees only machines; with none, the muted line "No machines".
- A pick is a plain write of the profile, no History step. The rows below show the picked machine at once and the focus stays on the pick.
- **Greyed "A job is running"** while the machine this profile drives holds a job or is moving: the footer would lose that job's Stop (`yccg` S5, as the Connector pick). The button keeps its Tab stop; a press opens nothing, the cause is its tooltip's second line and its description.

### 5.3 Where it stands

One rule: **after everything that belongs to the connector, before everything that belongs to the machine.**

| Profile's connector | Order in the Connection group |
|---|---|
| This computer | Connector address; Connector program: Start/Stop, status, connector rows, **Machine pick**, machine rows, Apply slot (6.2); Connector group: link line, trust block, Controller block |
| Another computer, owner | Connector address; Connector group: link line, trust block, Connector program: connector rows, **Machine pick**, machine rows, Apply slot; Controller block |
| Another computer, member or setup not readable | as above, with text rows in place of fields; the pick works for a member (it changes his own profile only) |
| Enrolled, picked in the Connector pick | the built **Connector pick** carries the machine, as `yccg` 22.5 planned: one row per machine, "Laser PC · Router"; a one-machine connector stays "Laser PC". No second pick. Unbound or removed: "Connector: Laser PC" and the line of 5.4 under it |

The pick appears once the list has been read. While the link is lost it keeps the last list of this session.

### 5.4 "No machine picked" and "Machine removed"

Two states, each with one text everywhere. The profile, its fields and its pages are untouched in both. "Connection lost" and "Not reachable" keep their own words: removed is shown only when the connector answered with a list that lacks the id.

| Surface | No machine picked | Machine removed |
|---|---|---|
| Connection group | "Machine: none" | "Machine: none"; under it 12px `--destructive`, `CircleAlert`, `role="status"`: **"Machine removed"** |
| Machine rows of the form, Controller block, Setup row, add-ons of the connector | absent | absent |
| Machine controls footer | heading and one muted line "No machine picked", no toolbar (as "Not paired") | heading, the line "Machine removed" in the failure look, the toolbar in place with **every button greyed**, cause "Machine removed"; no Frame row, no Job list (criterion 21) |
| Send to machine | greyed, cause "No machine picked" | greyed, cause "Machine removed" |
| Machine pane, Maintenance | the text in the place of their "not connected" line | the same |

Export job file always works.

**Rebind:** open the pick and choose a machine, or Add machine…. The line leaves and the footer comes back. A machine added again under the old name is a new machine (new id), so it is not taken by itself.

**Focus:** when a pick is due after pairing, after a Find connectors pick or after an address was typed, the focus goes to the Machine pick instead of Test connection, and only if it is still on Test connection (the rule of `crx6` 13.2).

## 6. The Connector program form

One heading ("Connector program"), one component as today. The **connector part** is the same in every profile on that connector; the **machine part** shows the machine bound to this profile.

### 6.1 Rows

| # | Row | One machine, no pick | Pick shown |
|---|---|---|---|
| 1 | Heading with Start / Stop, status | this computer, as built | as built |
| 2 | **Name** (accessible name "Connector name") | another computer only, as built (`crx6` X3) | on this computer too **(M6)** |
| 3 | Listen port, Reachable, Announce; under them "Applies at the next start" when it holds (6.3) | this computer | the same |
| 4 | **Log level** | in Advanced, as built | here, 228, in the connector part **(M7)** |
| 5 | **Machine pick** | absent | section 5 |
| 6 | Machine kind | as built: directly under the heading or Name | here |
| 7 | Controller, Detect ports, then Baud rate or Host and Port | as built | here |
| 8 | Require Home before a job | as built | here |
| 9 | Advanced: Homing timeout | with Log level, as built | Homing timeout only |
| 10 | Apply slot, failure line | another computer, as built; this computer while its connector runs (6.2) | the same |

- 8px above the Machine pick, 4px between the other rows. The pick is the caption of the machine part, so there is no second heading.
- **The machine's name is not a row of the form (M8).** The pick shows it and the list renames it. Rename works at once (criterion 53), a row of the form would wait for Apply; one name must not have two timings. The add form is the only other place that asks for it.
- **No machine bound:** rows 1 to 5 and 10.
- When the form changes shape under the focus (a second machine was added elsewhere), the focus goes to Start/Stop on this computer and to Test connection on another.

### 6.2 Apply, on this computer and on another (Frage fy9f A, criteria 50, 58)

The form behaves the same wherever the connector runs: a changed row is "Not applied" until **Apply**, and Apply works at once. The slot is the built one of `crx6` section 3 (28px kept place, "Not applied", Cancel, Apply, failure line under it).

| Connector | Rows | How a change gets there |
|---|---|---|
| Another computer, owner | fields | Apply slot, as built |
| This computer, running, this app is an owner | fields | **Apply slot (M23)**; the heading keeps Stop |
| This computer, stopped or not set up yet | fields | a draft; **Start** writes it (6.3). No slot |
| This computer, running, this app is not an owner ("Started outside Curvyo") | text rows, "Only an owner changes the connector setup." | not from here. The fields come back when it is stopped |

- **Apply sends** the connector part and the machine shown, nothing of any other machine or profile (criterion 50). Machine kind, Controller, Baud rate, Host, Port and Homing timeout reconnect this machine; Require Home and the connector's rows reconnect nothing. The other machines keep their link and their job.
- **While it works:** Apply busy, Cancel greyed, rows inert, as built. This machine's pill and Controller block may read "No controller" (neutral) until the link is back. **Done:** the slot is empty, the focus is on the form's first row. No notice.
- **Refused or unanswered:** the failure line under the slot, the rows stay, the row is named as built. For a port taken meanwhile: "Controller: used by Router".
- **Changed by someone else** since the form was read (criterion 50): nothing is written, the form reads again, touched rows stay "Not applied". Failure line: "The setup was changed meanwhile".

**A job on the machine being changed (M24).** Apply is greyed in place, Tab stop and tooltip kept. The rows stay editable, "Not applied" and Cancel stay. When the job ends, Apply is active again by itself.

| State of the machine shown | Cause on Apply |
|---|---|
| a job is received, ready, running, paused or waiting for its start | "A job is running on this machine"; on a one-machine connector "A job is running", as built |
| homing, jogging, framing, focusing, pulsing | "The machine is moving" |
| jobs only wait in its list, or a job runs on **another** machine | not greyed |
| only rows of the connector part differ | not greyed, whatever runs (criterion 42) |

- If a machine row and a connector row both differ, the machine's cause holds for the whole Apply. Require Home counts as a machine row.
- "Not connected" and the invalid-row causes stay as built and come in the built order.
- **Changing the pick with "Not applied" rows** drops the machine's unapplied rows, as Cancel does; unapplied connector rows stay **(M10)**. While this computer's connector is stopped they stay as that machine's draft.
- If the bound machine is removed while the form is open: the machine rows leave, 5.4 shows, the focus goes to the Machine pick.
- When the slot leaves under the focus (Stop), the focus goes to Start/Stop.

### 6.3 This computer: Start, Stop, and what waits for the next start

- **Start and Stop act on the connector.** A profile without a machine does not grey Start. An invalid row greys it only for the machine shown; while the connector runs it greys Apply, never Stop.
- **Drafts (M9).** While the connector is stopped, the connector part has one draft and each machine its own, by id. Start writes the connector part and **every complete draft made in this app**; all other machines stay byte-identical (criterion 49). So after Start every form shows what runs. Rows still "Not applied" at a Stop become the draft. An incomplete draft (a network machine without a host) stays a draft and does not block another profile's Start. Removing a machine drops its draft.
- **"Applies at the next start" (M25)** remains for **Listen port, Reachable and Announce** only (criterion 59). Apply writes them to the file and empties the slot. The line then stands directly under their row, 12px muted, `role="status"`, as long as the file differs from what the connector runs with. It no longer stands under the status, and no other row brings it.
- **A changed Listen port does not move the link.** The Connector address of every profile on this connector keeps the port in use, so the footer and its Stop go on working, and takes the new one at the next start. While the connector is stopped, address and Listen port follow each other as built.
- **Stop while jobs run** (criterion 43) is armed as built and names the machines: "Press again to stop connector program and the job on Router"; two: "... and the jobs on Ortur LM3 and Router"; more: "... and 3 running jobs". On a one-machine connector the text is as built.

### 6.4 First setup, fixed machine, other controller kinds

- **First setup (maintenance mode):** as `crx6` section 4. Name is the connector's. The machine takes this profile's name, and the profile is bound to it (criterion 51).
- **Fixed machine:** the frozen text rows stand in the machine part. The lock line needs the machine once there are several: "Fixed to this machine at the connector Workshop PC · curvyoctl fixed off --machine Router" (quotes around a name with a space). The same holds for the value locks' line "... · curvyoctl settings unlock" in the Machine pane.
- **Member, or a controller kind the form does not edit:** the built text rows and lines, connector part first, then the pick, then the machine's rows.

## 7. Machine controls with two jobs at once

The footer belongs to the page's profile, so a page switch changes which machine Stop acts on. With several machines on the connector the footer says which one it is; with one machine nothing changes.

- **Machine line (M11):** directly under the heading "Machine controls", 12px `--toolbar-icon`, end ellipsis: "Router", or for an enrolled connector "Router · Through the cloud" (the path word then moves here from the heading's right). The footer grows upward, so the toolbar does not move.
- It is the connector's name of the machine, the same as in the list, the pick and `curvyoctl`.
- **Names:** the toolbar is "Machine Router"; Stop is "Stop Router". The visible glyph and the tooltip "Stop" stay. Stop is never armed and never asks.
- **Send to machine (M12):** name and tooltip "Send to Router", "Send to Router and start", armed "Press again to send to Router and start". This is the press where the wrong machine costs material.
- **The Machine pane** already names the profile in its header; its header text becomes "Ortur LM3 · Router · Grbl 1.1h" only when the two names differ.
- State line, Job list, Frame row, Unlock and the tool change guide are per machine and keep their texts.
- An alarm on a machine whose page is not open shows in the Connectors section (its pill; the connector's line 2 when closed) and nowhere else: Frage 61rc A.

**Closing the app** (`0169` section 10), with several machines:

| Running | Sentence | Buttons |
|---|---|---|
| one | "A job is running on Router. Stop it before Curvyo closes?" | Cancel, Stop job, Keep running |
| two | "Jobs are running on Ortur LM3 and Router. Stop them before Curvyo closes?" | Cancel, **Stop all** (72px, the built width), Keep running |
| more | "3 jobs are running. Stop them before Curvyo closes?" | the same |

A Stop that was not confirmed names the machine: "Could not confirm Router stopped". With one machine the built texts stay.

## 8. Browser, and another computer before pairing

- **Copy form:** in the browser only, unchanged. On the desktop it is gone (criterion 60): for another computer's connector that is neither paired nor in maintenance there is no "Connector program" group, and the Connector group with its Pair row is the next step. The Copy form prepares a file for **one** machine, in format 12 without an id (`adrs.md` MM2), which the connector takes as one machine. Further machines are added in the desktop app or with `curvyoctl` **(M13)**.
- **Browser without a cloud:** no Connectors section, no Machine pick; the Connector group reads "Needs the desktop app" as built.
- **Browser with a cloud:** the Connectors section with the machine rows of 2.4 to see, and the Connector pick with one row per machine to bind. Footer as section 7. No Add, Rename or Remove; "Add to my machines" makes the first machine of an empty list.
- **Another computer, already paired through another profile** (criterion 40): the typed address, or the pick in Find connectors, connects at once. There is no Pair row and no code; the Machine pick is the next step.

## 9. Forget pairing (criterion 40)

One pairing now serves several profiles, so "Forget pairing" in one of them would show it paired again at once.

- **In a profile's trust block** the button is there only while this is the only profile on that connector, as built. A profile leaves a shared connector by changing its Connector address, by another pick, or by being deleted.
- **In the connector's row** (2.3) **Forget pairing** (`Unlink`, 228, armed, destructive) forgets it for all **(M14)**. Armed name: "Press again to forget the pairing with Workshop PC. 2 machines need a new code; a running job goes on." Absent for this computer's connector and for one that is only enrolled.
- Afterwards those profiles keep address and machine id and show "Not paired" with the Pair row. Pairing again brings each back to its machine.

## 10. Keyboard and accessibility

- **Connectors section, Tab order:** connector row, machine list (one stop), "Add to my machines" of the current row, Machine button (or the form's fields, Cancel, Add), Forget pairing, Rotate credentials, next connector.
- **Machine list:** `role="list"` named "Machines of Workshop PC", one Tab stop, roving. Up, Down, Home, End move; `F2` renames; `Delete` arms and removes. The trash is not a Tab stop (house rule). "Add to my machines" has no key of its own, so it is one, only in the current row: Tab from the row reaches it, Enter or Space presses it. Row name: "Router, Mill, running 42 percent", plus "fixed at the connector".
- **Focus after:** add, the new row (from a pick, the pick); Add to my machines, the new machine's name in the Machines list; if the button leaves while it has the focus, its row; rename, the name; remove, the next row, else the previous, else the Machine button; a refusal, stays. A focused row that someone else removes hands the focus on the same way. Focus never drops to the body.
- **Connection group, this computer:** Connector address, Find connectors, Start/Stop, Name, Listen port, Reachable, Announce, Log level, **Machine pick**, (the add form), Machine kind, Controller, Detect ports, Baud rate or Host and Port, Require Home, Advanced, Homing timeout, Cancel, Apply, Test connection.
- **Another computer:** Connector address, Find connectors, Test connection, Forget pairing, Name, Log level, **Machine pick**, Machine kind and the rest, Cancel, Apply.
- Text on the failure pill is white on `--destructive`, as the Due pill. No new token. New glyphs: none (`Plus`, `BookmarkPlus`, `Trash2`, `Lock`, `Unlink`, `Server` are in the app).

## 11. Components

| Component | Change |
|---|---|
| `ConnectorsSection.tsx` | lists connectors paired by address and this computer's; machine list, Machine button, Forget pairing |
| new `ConnectorMachineList.tsx` | the machine rows: rename, remove, Add to my machines, failure line |
| `MachinesTab.tsx` | opens and focuses the machine that "Add to my machines" made |
| new `MachineAddForm.tsx` | the add form, used by the list and the pick |
| new `ConnectorMachinePick.tsx` | the Machine pick and the "Machine removed" line |
| new `StatePill.tsx` | state pill; `DuePill` uses it |
| `ConnectorProgram.tsx`, `ConnectorSetup.tsx`, `ConnectorProgramRows.tsx` | connector part and machine part, a slot for the pick between them, Log level moved when the pick shows; one Apply slot for both computers; "Applies at the next start" under the Listen port row; the desktop Copy form goes |
| `ControllerPick.tsx` | taken ports ("Used by ...") |
| `ConnectorPick.tsx` | one row per machine |
| `ConnectorGroup.tsx` | the pick when no form shows, Forget only for the sole profile, focus to the pick |
| `MachineControls.tsx`, `MachineToolbar.tsx`, Send button, `MachinePane.tsx`, `MaintenanceGroup.tsx`, close check | machine name; the two states of 5.4 |
| `useLocalConnector.ts`, `useConnectorSetup.ts` | Apply to this computer's running connector; drafts per machine id while it is stopped |
| `connectorSetup.ts` (`applyCause`), `connectorLaunch.ts` (`appliesAtNextStart`, address and Listen port) | the rules of 6.2 and 6.3 |

Which rows, texts and causes show (the tables of 2.2, 2.4, 2.5, 3.3, 5.1, 5.4 and 6.2, and the list of 2.6) is decided in a `*-core` crate and handed over as rows, as `crx6` criterion 10. TypeScript lays out.

## 12. Decisions for veto (Proposal)

- **M1** One list per connector in the Connectors section, not in the profile's body.
- **M2** A connector row starts closed, except with several machines or none (UX review 2026-12-31: a machine counts as "not in my machines" for a moment at the first start, so that rule opened the only row).
- **M3** The trash is greyed with its cause; the refusal line only in a race.
- **M4** The button is labelled "Machine", named "Add machine to <connector>".
- **M5** The add form has name, kind and connection only.
- **M6** The connector's Name row appears on this computer once the pick shows.
- **M7** Log level moves from Advanced to the connector part once the pick shows.
- **M8** The machine's name is changed in the list only.
- **M9** Start writes every complete draft of this app; drafts exist only while the connector is stopped.
- **M10** Changing the pick drops the machine's unapplied rows.
- **M11** The footer's machine line, only with several machines.
- **M12** Send names the machine, only with several machines.
- **M13** The Copy form (browser only) stays for one machine.
- **M14** Forget pairing moves to the connector's row once several profiles share it.
- **M15** No Machine pick while there is nothing to choose.
- **M16** The pick lists every kind and shows "Used by <profile>".
- **M17** Two texts, "No machine picked" and "Machine removed", used everywhere.
- **M18** Pill words "Waiting", "Lost the controller", "Controller failed"; two looks only.
- **M19** Over the cloud path the setup acts are greyed; in the browser they are absent.
- **M20** A fixed machine's row shows `Lock` and "fixed".
- **M21** "Add to my machines" is a symbol button (`BookmarkPlus`) left of the trash; absent, never greyed.
- **M22** After it the new machine is open with the focus on its name; no Name field opens.
- **M23** This computer has the Apply slot only while its connector runs.
- **M24** A job greys Apply only when a row of its own machine differs.
- **M25** "Applies at the next start" stands under the Listen port row.

## 13. Questions, answered by the customer on 2026-12-31

The options are in `specification.md` ("Answered questions"). None is open.

| Frage | Answer | In these notes |
|---|---|---|
| **x3wg** (ADD-MACHINE-PROFILE) | **C:** a button "Add to my machines" at a machine that has none in Curvyo | new 2.6; 2.2 to 2.5, 5.2, 10 |
| **fy9f** (APPLY-LOCAL) | **A:** Apply on this computer, only the changed machine reconnects; the desktop Copy form goes | 6.1 to 6.3 rewritten; 5.3, 8, 10 |
| **61rc** (OTHER-MACHINE-ALARM) | **A:** only the state in the Machines tab turns red | as written (2.2, 2.4, 7) |
| **f4j7** (REMOVE-KEEPS) | **B:** settings and tool table are kept aside, no screen shows them | as written (3.2) |
| **k684** (FIXED-ADD) | **A:** the mark freezes its machine only | as written (3.5); **Machine** stays active beside a fixed machine |
| **n82s** (PROTOCOL-BREAK) | **A:** new protocol major | as written; an old connector's row reads "Update the connector", without machine rows |

## 14. For the product owner and the architect

The points of 2026-12-30 are settled in `specification.md` (criteria 10, 22, 25, 29, 40, 41, 43, 48, 49) and `adrs.md` (MM5, MM6, MM8). Open since the answers:

**Product owner**

1. **Criterion 61:** add that the button is also absent while the machine's family is switched off in this Curvyo, and while the machine has no id yet (2.6).
2. **Criterion 62:** add where it ends: the new machine is open in the Machines list with the focus on its name.
3. **Criterion 59:** "their rows show" is one line under the Listen port row, which holds all three controls.
4. **Criterion 58:** a refusal is the race only; Apply is greyed beforehand with the causes of 6.2, and only when a row of the machine part differs.

**Architect**

1. **"Applies at the next start" needs the running values.** After Apply form and file are equal, so the built comparison would hide the line. The app must know the Listen port, Reachable and Announce the connector was started with, also after the app itself was restarted.
2. **Connector address and Listen port** are coupled at every commit today. While the connector runs the address must keep the port in use; the next start then writes the new port into every profile on this connector, not only the one whose Start was pressed.
3. **Apply's cause** must know which part differs (today it looks at the state only). `ConfigEdit::disturbs` has the rule.
4. **Add to my machines** needs one core function from a `MachineSummary` (`kind`, `spindle`, name, id) to the family, its Blank machine and the free name, used by the desktop app and the browser. With an enrolled connector the binding is the Connector pick's.

## 15. Amendments that land with the build

- `docs/design-system.md`: "Machines tab" (Connectors section without a cloud, machine rows, "Add to my machines"), "Connector program group" (two parts, pick, Apply slot on this computer, "Applies at the next start" under the Listen port row, no desktop Copy form), "Connector group" (pick, Forget), "Machine controls" (machine line, the two states), "Send to machine button" (names), "Hidden, not disabled" (greyed trash and Machine button with cause), "Inline delete confirm" (used by the machine rows), new row "State pill".
- `yccg` 22.4: presence without a device group; its "New machine" button (D4, `Plus` in the row header, never built) becomes "Add to my machines" at the machine row, without the rename field. `yccg` 22.5: as planned there.
- `crx6`: section 1 (this computer applies with Apply while it runs; X2, the desktop Copy form goes), X3 and X9 (M6, M20). `0169`: criteria 7 and 27, by criteria 58 to 60.

## 16. Criteria and checks

| Criterion | Section | Criterion | Section |
|---|---|---|---|
| 4, 41, 49 (pick) | 5.1, 5.2 | 31 | 5.1, 8 |
| 10, 11 | 2.4 | 40 | 8, 9 |
| 15 | 4.3 | 42, 50, 58 | 6.2 |
| 19, 25 | 2 | 43 | 6.3, 7 |
| 20 | 7 | 44 | 5.3, 8 |
| 21 | 5.4 | 48 | 6.1 |
| 26 | 4 | 51 | 6.4 |
| 27, 28, 29 | 3 | 52 | 2.5, 6.4 |
| 30 | 2.2, 2.5, 5.1 | 53, 54 | 3, 4, 3.5 |
| 49 (Start), 59 | 6.3 | 60 | 8 |
| 61, 62 | 2.6 | | |

Browser check (desktop app, `fake` controllers):

1. One machine: the Connection group has the same rows in the same order as before the change, plus the Apply slot's place while the connector runs; the Connectors section has one closed row without "Add to my machines".
2. Add a second `fake` machine with **Machine**: the row appears and has the focus, no notice, and "Add to my machines" stands beside its trash. The first profile's body now shows the pick and names its machine.
3. A new laser profile: "Machine: none"; the rows show "Used by ..." on both. Pick one; the footer names it.
4. Run a job on each: Stop on one page leaves the other running; both pills count.
5. Trash of a running machine: greyed with its cause. Trash of the idle one: red row, second press removes. Its profile reads "Machine removed", its footer buttons are greyed, its fields are unchanged. Pick another machine: the footer is back.
6. Pick a port that the other machine uses: "Used by ...".
7. Stop the connector: rows without pills; rename and add still work; Start shows them.
8. Second app as member: no Machine, rename or trash; the Machine pick works.
9. Close the app with two jobs: the sentence names both.
10. **Add to my machines** on the second machine: a machine of its kind and name is open in the Machines list, the focus is on its name, the button is gone. Its footer sends a job. Delete it: the button is back.
11. Run a job on the first machine. In the second machine's form change the baud rate (or `fake` to a virtual controller) and press Apply: it takes effect, the job runs on, no Stop and Start.
12. In the running machine's form change Require Home: Apply is greyed "A job is running on this machine". Cancel, change Log level: Apply is active.
13. Change Listen port and Apply: "Applies at the next start" under its row, the footer still works, Stop stops. Stop and start the connector: the line is gone, every profile on it has the new port.
14. Keyboard only: steps 2, 3, 5, 10 and 11 without the mouse; the focus never falls to the page.
