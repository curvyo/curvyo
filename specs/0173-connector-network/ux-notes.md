# 0173 Connector network: UX notes

ux-engineer, 2026-12-05. Written for `specification.md` (Ready) with Frage 534 A, 535 A and 536 A answered and Frage 537 answered A (2026-12-05), `adrs.md` (NT1 to NT6, NS1 to NS7) and ADR 0112.

Built state read on 2026-12-05:
- `frontend/src/components/workbench/MachineBody.tsx` (`ConnectionGroup`);
- `ConnectorProgram.tsx` and `ConnectorProgramRows.tsx` (the `0169` Start and Copy forms);
- `ConnectorGroup.tsx` (Test, Pair, the Controller block);
- `frontend/src/components/InlinePickList.tsx`;
- `frontend/src/lib/connectorLaunch.ts`, `connectorText.ts` (`controllerRows`);
- `frontend/src/hooks/useLocalConnector.ts`, which polls every 2 s;
- `specs/0169-connector-launch/ux-notes.md` and `specs/0171-machine-list-and-pills/ux-notes.md`;
- `docs/design-system.md`, rows "Connector group (`0064`)", "Connector program group (`0169`)" and "Hidden, not disabled".

Customer rules applied:
- no popup and no dialog of our own;
- labels name a control or a state only, with no operating tips or hint labels (2026-10-16);
- no notice after a success (2026-10-31);
- the inline armed confirm for anything destructive (nothing here is destructive);
- permit over refuse.

There is no new token, no new colour and no emoji. **(Proposal)** items carry the ids NW1 to NW14 and are vetoable at the demo (section 6).

## 1. Where it lives

Everything is in the Machines tab, in the open body of a maker's laser machine, inside its **Connection** group. The group's order stays as built:
1. Connector address
2. Connector program (`0169`)
3. Connector (`0064`: Test connection, Pair, Controller)

Nothing changes in the Document tab, the Operations tab's Machine controls footer, the strip, the rail or the status bar.

| Slice | What the maker sees |
|---|---|
| 1 `grbl-tcp` | The connector's own words for a network machine in the Controller block and the footer (section 4). The **Network machine** choice of section 2 is app work: it needs a slice and a criterion (mismatch M4) |
| 2 advertise | The **Announce on the local network** switch in the Connector program group (section 3) |
| 3 Discovered list | **Find connectors** beside Connector address and its list (section 5) |

## 2. Network machine in the Connector program group (NT5)

### 2.1 The pick: "Controller" instead of "Serial port" (NW1)

The Start form's pick now offers a choice that is not a serial port. Its label therefore reads **"Controller: <value>"**, as the Copy form's pick already does:
- "Controller: none" before a choice;
- "Controller: /dev/ttyUSB0" (cut at its start with an ellipsis, as built);
- "Controller: Network machine";
- "Controller: Fake controller (no machine)".

The width stays 196. **Detect ports** stays beside the pick.

The rows, top to bottom:
1. a chosen port that is not detected now, with detail "Not found" (as built);
2. each detected port (as built);
3. "Other port…" (`0169` criterion 29);
4. **"Network machine"**, with detail `<host>:<port>` once both are set, otherwise empty;
5. "Fake controller (no machine)", always last (as built).

"No ports found" stays the muted line above the rows.

**Copy form (NW2).** The Controller pick gains the same **Network machine** row between "Serial port" and "Fake controller (no machine)". With it, the `connector.toml` block shows `kind = "grbl-tcp"`, `host` and `port`.

The block's text comes from the webview's `tomlText`, not from core's `launch::apply`, so it is a second writer. It carries `format = 3` whenever it holds `grbl-tcp` or an `advertise` key, the same rule as `needed_format()` (NT4). A connector on another computer driving a Wi-Fi laser is a real case, and the Copy form is where its file is prepared. The spec's "browser shows the text as today" is read as "the Copy form, which makes the text from these rows" (mismatch M5).

### 2.2 Host and Port rows

With Network machine chosen, two rows stand where Baud rate stands for a serial port:
- Baud rate and Homing timeout leave, hidden and not greyed, as for the fake controller.
- Picking a port again brings Baud rate back with its last value.
- Host and Port keep their values while hidden. They are written only while Network machine is chosen.

| Row | Look | Rules |
|---|---|---|
| **Host** | `EntryField` 228, prefix "Host", name "Network machine host", left-aligned, `inputMode="text"`, empty by default | Name or IP as NT4 allows: 1 to 253 bytes, no whitespace or control character. A refusal stays in place with "Enter a host name or IP address" |
| **Port** | `EntryField` 112, prefix "Port", name "Network machine port", right-aligned, `inputMode="numeric"`, **empty by default** (NW3) | 1 to 65535; a refusal reads "1 to 65535", as Listen port does |

**Pasting `host:port` into Host (NW4, permit over refuse).** Core refuses a `:port` suffix (NT4), so the UI splits it before writing:
- `name:23` and `192.168.1.50:23` have exactly one colon. They become Host `name` / `192.168.1.50` and Port `23`.
- `[2001:db8::5]:23` becomes Host `2001:db8::5` and Port `23`.
- A bare IPv6 address (two or more colons, no brackets) is kept whole as Host.
- `[2001:db8::5]` without a port loses its brackets.
- A `%zone` suffix is refused with "Zone ids are not supported" (out of scope in the spec).

The split is one commit: both fields change, and the pending line appears once.

**Why Port has no default (NW3).** Slice 1's first step is to learn what the Ortur answers on. A guessed 23 would look known when it is not. The architect can set a default after that check; until then Port is empty.

### 2.3 Start / Stop causes

The Start button greys in place with its cause, as built, in these new cases:
- "No controller" (NW1; was "No serial port", for "Controller: none");
- "No host", with Network machine chosen and Host empty;
- "No port", with Network machine chosen and Port empty;
- "Port is invalid", while a refused Port value stands.

### 2.4 Order and keyboard

The Start form's rows, top to bottom:
1. Listen port, Reachable from other computers, Announce on the local network (section 3);
2. Controller and Detect ports;
3. Baud rate, **or** Host then Port;
4. Require Home before a job;
5. Advanced.

The Tab order follows the same sequence. Escape in Host or Port reverts the field, as every `EntryField` does.

## 3. Announce on the local network (slice 2, Frage 535 A)

- **Look and place.** A `ToggleButton` in the icon look, glyph `RadioTower`, 28 x 28. It sits right after **Reachable from other computers**, 4px apart, on the Listen port row: Listen port 112, then Reachable, then Announce.
  - Name and tooltip: "Announce on the local network". It uses `aria-pressed`.
  - It is on by default (Frage 535 A).
- **What it writes.** On writes no `advertise` key (absent means on). Off writes `advertise = false`.
- **Shown only while Reachable is on (NW5).** A connector that listens on this computer only never announces (criterion 28), so the switch could not apply.
  - It is hidden, not greyed, by the "Hidden, not disabled" rule.
  - While it is hidden, its last value is kept in the form and in the file (an `advertise = false` stays), and it comes back with that value when Reachable is turned on.
  - **Consequence for the customer (mismatch M2).** 0169's built default is Reachable **off**. A connector that the app starts with defaults therefore does not announce until the maker turns Reachable on. These notes do not turn Reachable on by themselves, because that would change accepted 0169 behaviour.
- **Copy form:** the same switch, with the same rule and the same write. Discovery mostly serves a connector on another computer.
- **A change while running** shows the built "Applies at the next start" line (ADR 0112 decision 4: `advertise` takes effect at the next start).
- **No state line about announcing.**
  - Nothing says "Announced": that would be a notice after a success.
  - When Avahi is missing, the only record is the connector's `admin.log` line `advertise-unavailable: <reason>` (criterion 16). The app shows nothing for it, because `Status` does not carry it.
- **Advanced is not the place.** The switch is a fact about what leaves the computer, so it stays visible next to the switch it depends on and does not fold away.

## 4. Words of a network machine (slice 1; the connector's, shown verbatim)

These strings come from the connector (`Status.detail`, `ControllerInfo.port`). They show unchanged in the Controller block and the Machine controls footer, so these notes rename nothing:
- "Cannot reach <host>:<port>" (criterion 5);
- the 5 s connect timeout wording of NT2 (criterion 6; the architect's exact text);
- the existing loss words "Lost the controller at line <n>" and "Lost the controller" (criterion 3), and "No GRBL answer on <name>", where `<name>` is `host:port`.

**Controller block, Port row.** It shows `192.168.1.50:23` with no baud (NT3: `baud` is `None`). The label "Port" over `host:port` reads correctly. It stays as built (NW6), with no wire change and no special case.

## 5. Find connectors (slice 3)

### 5.1 The button and the list

**Connector address row (desktop app on Linux).**
- The field narrows from 228 to **196**. Then 4px, then the symbol button **Find connectors**: glyph `Radar` 16px, 28 x 28, 36 when coarse; name and tooltip "Find connectors".
- It carries `aria-expanded` and `aria-controls` the list.
- While the list is open it shows the pressed look (`--editor-accent` ground), like a pressed `ToggleButton`.

**Where the button is absent.**
- **Browser build** (criterion 26): the field stays 228.
- **Desktop app on macOS and Windows (NW7):** the button is absent and the field stays 228. Discovery is Linux-only in this story (ADR 0112), so there the host always answers `available: false`. A button that can never work is hidden, not greyed. It appears when a later story adds those platforms.

**The list.**
- It opens **inline, under the Connector address row**, full width (228), with the `InlinePickList` look: `--toolbar-bg` ground, `rounded-[5px]`, 4px padding, a maximum height of 216 that scrolls inside.
- It is a `listbox` named "Connectors on the network". Nothing below it moves except down by the list's height.
- **Rows** are 28px high. The `name` is at the left (one line, end ellipsis, the full name in the tooltip). The `address` (`ip:port`, as the host gives it) is at the right, in 12px `--panel-muted-fg` (criteria 23 and 27).
- **Order.** Rows sort by name, then by address, so a row never jumps. A new entry takes its sorted place. Two connectors with the same name are two rows, and their addresses tell them apart.
- **Another protocol version (NW8).** If the app does not speak the entry's `proto`, the row stays listed and can still be picked (permit over refuse). Its detail reads "<address> · newer version" or "<address> · older version", whichever applies. The compatibility rule (which `proto` values the app speaks) is the architect's.

### 5.2 Search window (Frage 537 A, mapped)

The built UI has no separate add-connector flow (mismatch M3). The open **Find connectors list is the add flow**:
- **The search starts** when the list opens. The LAN learns that a Curvyo app is looking only from then on.
- **The search stops** whenever the list closes, which happens on:
  - a pick;
  - Escape;
  - Tab out of the list;
  - a second press on Find connectors;
  - a press anywhere outside the list and its button (NW9; the built `InlinePickList` stays open on an outside press, and this list does not, because an open list is an open search);
  - the machine's body folding, Collapse all, the machine being deleted;
  - leaving the Machines tab, the panel closing, the window closing;
  - any unmount.
- **Nothing is searched in the background.** Nothing is searched when the list is closed, and the list never opens by itself. An empty Connector address also does not open it.
- **Data path, following the built status watcher (polling).**
  - Opening calls the host's start. While the list is open the webview reads `{ available, reason, entries }` **every 500 ms** (NW10). The 2 s status poll is too slow for a list the maker is watching, and 500 ms meets criterion 24's 10 s with room to spare.
  - Closing calls the host's stop.
  - The read is a plain list. There is no Tauri event and no new watcher pattern.

### 5.3 States of the list

One muted line (12px `--panel-muted-fg`, 4px 8px padding, not selectable) stands above the rows. It sits in a polite `role="status"` region, so each change is read once. Row arrivals and departures are not announced, to avoid chatter.

| Host answer | Line | Rows |
|---|---|---|
| `available: true`, no entries, during the first answers | "Searching" | none |
| `available: true`, no entries, after the first answers | "No connectors found". The search keeps running, and a connector that appears later takes the line's place | none |
| `available: true`, entries | no line | the entries |
| `available: false` (no system D-Bus, no Avahi name owner, or Avahi gone during the search) | "Not available on this computer: <reason>". `<reason>` is the host's words in sentence case, e.g. "Avahi is not running", "no system bus" (criterion 25: shown, not hidden, NW11) | none; rows already shown leave |

**When "Searching" ends (NW12).** Avahi's `ServiceBrowser` sends `AllForNow` once its first answers are in. NS6's shape `{ available, reason, entries }` does not carry it (mismatch M6). Two ways to end "Searching":
- **(Proposal)** the host adds `searching: bool`, true until `AllForNow` or 3 s, whichever comes first;
- **fallback**, if the architect declines: the webview shows "Searching" for 3 s after opening, or until the first entry arrives.

The unavailable line is muted, not `--destructive`. It describes this computer's state, not a failed press, like "No ports found". Typing an address keeps working in every state (criterion 25).

### 5.4 Picking an entry

- A pick commits the entry's address into **Connector address**, exactly as a typed commit does: a library write and no History step. The list closes and the search stops.
  - The Connector program group then shows the Start or Copy form for that address, as built.
  - The Connector group starts from empty state for the new address, as built.
- **Focus** goes to the Pair row's **Code** field when the Pair row shows (the connector waits for its code; "starts pairing as today", criterion 23). Otherwise it goes to **Test connection** (an address already paired).
- Nothing is paired, stored or sent until the maker types the code and presses Pair (criterion 27).
- Picking the address already in the field changes nothing and only closes the list.
- **This computer's own connector (NW13).** An own connector announces itself too, under a LAN address such as `192.168.1.20:7447`. Writing that address would send the group to the Copy form for a connector that runs right here, against 0169's "one port, two places" rule.
  - **(Proposal)** The host marks such an entry `local`, from Avahi's resolve flags `AVAHI_LOOKUP_RESULT_LOCAL` / `OUR_OWN` (mismatch M6).
  - Its row then shows the detail `127.0.0.1:<port>`, and a pick writes that address, so the Start form stays.

### 5.5 Keyboard and accessibility

- **Find connectors.** Enter or Space toggles the list. On opening, focus goes to the first row if there is one, otherwise it stays on the button.
  - **Down on the button** moves into the list once rows are there (component change, section 7). Rows that arrive later never take the focus.
- **In the list:** Up, Down, Home and End move; Enter, Space or a press picks; Escape closes and returns focus to the button; Tab leaves and closes. This is the built `InlinePickList` behaviour.
- **A focused row that leaves** (its connector stopped) moves the focus to the next row, otherwise to the previous one, otherwise to the button. Focus never drops to the body.
- **Tab order of the Connection group:**
  1. Connector address, Find connectors (and the list's rows while it is open);
  2. Start/Stop, Listen port, Reachable from other computers, Announce on the local network;
  3. Controller, Detect ports;
  4. Baud rate, or Host and Port;
  5. Require Home before a job, Advanced, (Homing timeout, Log level);
  6. the Copy buttons in the Copy form;
  7. the Connector group as built.
- **Contrast** uses existing tokens only. New glyph uses: `Radar` and `RadioTower` (Lucide).

## 6. Decisions for veto (Proposal)

- **NW1** The pick reads "Controller: <value>" in both forms. Start's cause "No serial port" becomes "No controller". This changes accepted 0169 texts.
- **NW2** The Copy form's Controller pick gains Network machine, with Host and Port.
- **NW3** Port has no default until slice 1 learns what the Ortur answers on. Start greys with "No port".
- **NW4** A pasted `host:port` or `[v6]:port` in Host is split into Host and Port. A bare IPv6 address stays whole. A zone id is refused.
- **NW5** Announce sits beside Reachable and is shown only while Reachable is on. It is on by default and keeps its value while hidden.
- **NW6** The Controller block's "Port" row shows `host:port` unchanged.
- **NW7** No Find connectors button on the browser build, macOS or Windows.
- **NW8** An entry of another protocol version stays listed and can be picked, marked "newer version" / "older version".
- **NW9** The Discovered list closes on an outside press, so the search ends with it.
- **NW10** The list is read every 500 ms while open, by polling as the status watcher does.
- **NW11** Without Avahi the list shows "Not available on this computer: <reason>" instead of hiding.
- **NW12** "Searching" ends at Avahi's `AllForNow` (host `searching` flag), with a 3 s timer as the fallback.
- **NW13** This computer's own announced connector is listed as `127.0.0.1:<port>`, so the Start form stays.
- **NW14** No text about the open GRBL socket or about buffered lines after a link loss (see M1).

## 7. Mismatches for the product owner and the architect

- **M1 (spec Out of scope, NT2):** the spec asks for the open-socket fact and the buffered-lines risk to be "said once in the settings form". That would be an explanatory text, which the customer rule of 2026-10-16 forbids. These notes add none (NW14). It was a customer question, answered A (Frage 539, 2026-12-05):
  - A: no text.
  - B: one muted 12px line under Port while Network machine is chosen.
  - Answered A (Frage 539, 2026-12-05). The fact belongs to the machine, and a standing line is a hint.
- **M2 (Frage 535 A against criterion 28 and 0169's default):** Reachable is off by default, so the app's own connector does not announce until Reachable is on. The customer chose A so that the app finds the connector at once. It was a customer question, answered A (Frage 538, 2026-12-05):
  - A: accept. Reachable stays off by default, and announcing starts when the maker turns Reachable on.
  - B: Reachable on by default. This changes accepted 0169 behaviour and opens the listen port to the LAN on every default start.
  - Answered A (Frage 538, 2026-12-05). A connector for a Wi-Fi laser on this computer needs no LAN listener, and the one press that turns Reachable on is the deliberate step that also turns announcing on.
- **M3 (slice 3, criterion 23):** the built UI has no "add-connector flow". The Find connectors list beside Connector address takes its role. The search window of Frage 537 A is that list being open (section 5.2).
- **M4 (Network machine pick):** the spec lists it under "What changes in the demo", but no criterion covers it and no slice includes it (slice 1 is "connector only, no app change"). The PO adds criteria, for example: Network machine writes `grbl-tcp` with `host` and `port`; it reads back from a `curvyoctl` file; Start greys with "No host" / "No port"; the Copy form text. The PO also names the slice it ships in.
- **M5 (spec "browser build shows the `connector.toml` text as today"):** NW2 adds Network machine to the Copy form, which makes that text.
- **M6 (NS6 host shape):** `{ available, reason, entries: [{ name, address, proto }] }` lacks `searching` (NW12) and `local` (NW13). The reason texts ("Avahi is not running", "no system bus", ...) are the host's and should be fixed words that a test can check.
- **M7 (`adrs.md` NT4 and its Questions section, ADR 0112 Status and Consequences):** these still read Frage 535 B: off by default, an absent `advertise` means off, `advertise = true` turns it on. The spec records A as answered: on by default, absent means on. Under A, `needed_format()` returns 3 when an `advertise` key is **present** (that is, `false`), not for `advertise = true`. The architect amends the ADRs.
- **M8 (criterion 25):** "hidden or shows" is decided as **shows** on Linux (NW11) and **hidden** on other platforms (NW7).

## 8. Design-system rows to amend with the build

- **"Connector program group (`0169`)":**
  - "Serial port" pick becomes "Controller" (NW1), with the Network machine row and the Host (228) and Port (112) rows;
  - new causes "No controller", "No host", "No port", "Port is invalid";
  - the Announce on the local network switch (`RadioTower`, icon look) beside Reachable, shown only while Reachable is on;
  - the Copy form's Controller pick gains Network machine.
- **"Connector group (`0064`)" or the Connection group:**
  - the Connector address row with **Find connectors** (`Radar`, Linux desktop only) and the Discovered list;
  - its states: "Searching", "No connectors found", "Not available on this computer: <reason>";
  - the search runs only while the list is open.
- **`InlinePickList`** (component change, the only one):
  - an optional symbol-button trigger beside a field;
  - an `onClose` callback, which the built list lacks;
  - close on an outside press for this list (NW9);
  - rows that change while the list is open, with the focus rule of 5.5;
  - Down from the trigger into the list;
  - the empty line in a polite `role="status"`.
- **"Hidden, not disabled":** no new exception. Announce and Find connectors are hidden where they cannot apply.
- No new token.

## 9. Implementer checklist

- Network machine: pick row, Host and Port rows, `grbl-tcp` written by Start and by the Copy text, the paste split, the causes, and the label "Controller".
- Copy text: `format = 3` whenever it holds `grbl-tcp` or an `advertise` key.
- Announce switch beside Reachable: hidden while Reachable is off, writes `advertise = false` only when off, in both forms.
- Find connectors: Linux desktop only; the list under the address; start on open, stop on every close in 5.2, poll every 500 ms; the states of 5.3; the pick writes the address and focuses Code or Test connection; the focus rules of 5.5.
- Tests:
  - the search runs only while open, and each close in 5.2 stops it;
  - a pick fills the address and pairs nothing (criterion 27);
  - no button in the browser build (criterion 26);
  - the unavailable line (criterion 25).

## Links

Spec: `specs/0173-connector-network/specification.md`; `adrs.md`; ADR 0112. Built notes: `specs/0169-connector-launch/ux-notes.md`, `specs/0171-machine-list-and-pills/ux-notes.md`, `specs/0064-machine-connector/ux-notes.md`. Code: `frontend/src/components/workbench/MachineBody.tsx`, `ConnectorProgram.tsx`, `ConnectorProgramRows.tsx`, `ConnectorGroup.tsx`, `frontend/src/components/InlinePickList.tsx`, `frontend/src/lib/connectorLaunch.ts`, `frontend/src/hooks/useLocalConnector.ts`.
