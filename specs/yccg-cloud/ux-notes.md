# yccg Curvyo cloud: UX notes

Status: Draft for Ready. Owner: ux-engineer, 2026-12-09. **Slice a (PRs a0 to a4) in full; sub-slice
b1 in full (section 14, 2026-12-13); sub-slice b2 in full (section 15, 2026-12-14); sub-slice b3 in
full (section 16, 2026-12-15); sub-slice b4 in full (section 17, 2026-12-15); sub-slice c1 in full
(section 18, 2026-12-17); c1b in full (section 19, 2026-12-22); c2 and c3, one PR, in full (sections 20
and 21, 2026-12-22); d in full (section 22, 2026-12-23); e in full (section 23, 2026-12-23).**

Authority: `specification.md` (slice a criteria 1 to 17, 109, 125 to 131), ADR 7xv5 (the transport
rule, its two fixed texts), ADR 49wc (public URL, discovery), `plan.md` tasks R4, R5, W3, N3, N4, Q5.
References: `docs/design-system.md` ("Interaction conventions", "Share tab since `0105`", "My devices
and the sync switch", "Properties panel: shared workspace"), `docs/ui-elements.md` (§0 States and Copy,
§4 Text link, §11 Text field, §16 Notice, §17 Inline form box, §19 Dialog), `specs/0096-own-devices-sync/ux-notes.md`
(sections 2, 5, 7.2, 9.1, 14, 15), `ShareTab.tsx`, `ShareSettingField.tsx`, `MyDevicesBlock.tsx`,
`WorkspaceShareBlock.tsx`, `ShareInviteJoin.tsx` (`JoinEntry`), `KeyBackupBlock.tsx`, `useDevices.ts`
(`pairReason`, the `needs-tls` text), `useSyncedWorkspaces.ts` (`blocked`, `needs-tls`).

Rules applied throughout:
- **No verbose surface** (customer 2026-10-16 and 2026-11-27): labels that name a control or a state
  stay; how to operate something goes into a tooltip; no counts or result chatter on the surface; no
  notice after a success (the visible result is the feedback).
- Everything English. Every text with a name, number or address is formatted in Rust
  (`curvyo-ui-core`; new module `cloud_text` for this epic, the existing `devices_text`,
  `share_text`, `sharing_text` for changed rows). Error texts name the next step.
- No new token, no dialog of our own, no new tab (Share tab and File tab only).
- **(Proposal)** marks a reversible choice of these notes, vetoable at the demo.

## 1. Where things live

| Surface | Slice a content |
|---|---|
| Share tab, Server row | typed address and its refusal (3.1); the "Find a cloud" list (6.1, desktop); read-only cloud address with Copy and QR (6.2, browser on the cloud's origin) |
| Share tab, My devices block | the plain-address notice and **Change address…** for the device group (3.2, 3.3); passkey restore that meets a plain address (3.6); "Server busy" and "cannot store" lines (4.1, 7.3) |
| Share tab, Workspace block | the plain-address notice for the open workspace (3.2); server storage and the full lines (7.1, 7.2); **Delete from server** (7.4); "Deleted on the server" (7.5) |
| Share tab, Join… | an invite link with a plain address (3.5) |
| File tab, Workspace header line | state words only ("Address must change", "Server full", "Deleted on the server") |
| Collaboration pill | state text for an open document of an affected workspace (3.2) |
| Canvas notice slot | "Deleted on the server" alert (7.5); nothing after a success |
| Server console and `admin` command | start lines (4.2), operator room list and delete (7.6) |

## 2. Addresses as the UI shows them

### 2.1 Shown form (changes `share_text::server_shown`, a0)

Today the shown form strips `ws://` (`192.168.1.20:8787`). After a0 a bare `host:port` means
`wss://`, so that form would read back as a different address. New rule: **whatever is shown, typed
back, gives the same address.**

| Stored (normal form) | Shown |
|---|---|
| `wss://cloud.lan:443` | `cloud.lan` |
| `wss://cloud.lan:8443` | `cloud.lan:8443` |
| `ws://localhost:8787`, `ws://127.0.0.1:8787`, `ws://[::1]:8787` | `localhost:8787`, `127.0.0.1:8787`, `[::1]:8787` |
| `ws://192.168.1.20:8787` (a stored plain address, never dialled) | `ws://192.168.1.20:8787` (in full, so the maker sees what is wrong) |

Sentences that name a server use the shown form ("Cannot reach cloud.lan."). The passkey backup
sentence of `0096` 9.1 keeps the full `wss://` form (it names where keys are stored). Address text
is plain text, mono 12px where it stands alone, cut in the middle with the full text in the tooltip.

### 2.2 Reading a typed address (criterion 127)

Rust `normalize_server_address`, then `check_encrypted`; one rule for every field of these notes.

| Typed | Read as |
|---|---|
| `cloud.lan` | `wss://cloud.lan:443` |
| `cloud.lan:8443` | `wss://cloud.lan:8443` |
| `https://cloud.lan` or `https://cloud.lan/` (pasted from the browser) | `wss://cloud.lan:443` **(Proposal, item 11.3)** |
| `localhost:8787`, `[::1]:8787`, `127.0.0.1:8787` | `ws://...` as typed |
| `localhost` (no port) | `ws://localhost:8787` **(Proposal, item 11.3)** |
| `ws://192.168.1.20:8787`, `http://cloud.lan` | refused with text T1, never changed to `wss://` |
| `https://cloud.lan/path`, `ftp://x`, empty host | "Not a server address." (today's text) |

### 2.3 Fixed texts

| Id | Text | Source |
|---|---|---|
| T1 | Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address. | ADR 7xv5 decision 3, criterion 125, verbatim |
| T2 | Not encrypted: this server's address must change | ADR 7xv5 decision 4, criterion 128, verbatim (no full stop, as in the ADR) |
| T3 | Ask for a new invite. | ADR 7xv5 decision 4, appended after T1 for an invite link |
| S1 | Address must change | state word for the short slots (File tab header, detail lines, pill) **(Proposal)** |
| S2 | Not encrypted | state word of a found cloud whose announced `url` is not `https` (6.1, the row's second line; T1 is its tooltip and description); T1's first words, no new wording |
| R1 | Use the server's wss:// address. | reason line of a greyed button whose server is plain; it is T1's last sentence, no new wording |

## 3. a0: no unencrypted data on the network

### 3.1 The typed Server field (criteria 125, 127)

Component: `SettingField` (`ShareSettingField.tsx`), unchanged except the refusal line (below).

- Commit on Enter or blur, as today. A plain non-loopback address: the field keeps the typed text,
  gets the invalid look (`aria-invalid`), and **T1** shows under it as an `AlertLine` (`role="alert"`,
  12px `--field-invalid`, `TriangleAlert`), linked by `aria-describedby`. Nothing is stored, no
  socket is opened, no name is looked up, the reachability line is absent. Escape restores the stored
  value and clears the line.
- **Change to the existing component:** today the refusal is a plain `<p>`; it becomes the `AlertLine`
  so every refusal of the field (also "Not a server address.") is announced once.
- A bare address is stored in its normal form and shown in the shown form (2.1): typing `cloud.lan`
  leaves `cloud.lan` in the field; its tooltip shows `wss://cloud.lan:443`.
- **A stored plain value** (the webview's or browser's `curvyo.share-server` from before a0): on
  load the field shows it in full (`ws://192.168.1.20:8787`), invalid look, T1 under it. No probe
  runs. Correcting the field is the fix; this is not the Change address flow (that one is for the
  device group and workspaces, 3.3), but 3.3 also rewrites this value when it held the same old
  address.
- Buttons that need the tab's server (Add device, Join… with a device code, Restore with passkey,
  Invite person) are greyed (`aria-disabled`, 40 %, Tab stop kept) with reason **R1** as their
  reason line or tooltip and `aria-description`, the same slot as "Set a server address." today.
- Desktop and browser identical. In the browser the old `needs-tls` reason ("A browser needs a
  server address that starts with wss://.") stays only for an `https` page with a loopback `ws://`
  address (mixed content); for every non-loopback plain address T1 replaces it (`useDevices.ts`
  `pairReason`, `useSyncedWorkspaces.ts` `blocked`).

### 3.2 A device group or workspace with a stored plain address (criteria 126, 128)

Never dialled at app start, workspace open, pairing, sync, collaboration, key backup or background
sync. What the maker sees instead, on desktop and in the browser:

| Place | Shows |
|---|---|
| My devices block (the group's `server` is plain) | under the device list: the **plain-address notice** (below); own row line 3: S1; other rows: their last "Last seen ..." (never "Online"); the own row's detail lines: S1 for every synced workspace on that address |
| Workspace block (open workspace whose `share.json` server is plain) | header right: S1 instead of Synced/Shared; the plain-address notice as the block's first line; participants as last known, all "offline"; Invite person greyed with R1 |
| File tab Workspace header line | S1 (`role="status"`) |
| Collaboration pill (open document of that workspace) | `CloudOff`, text S1; accessible name "Collaboration, workspace Box job, address must change"; a press opens the Share tab as today |
| Sync switch "Sync to my devices" | off-limited: greyed with R1 under it |

**Plain-address notice** (new component `PlainAddressNotice`): an `AlertLine` with **T2**, then the
address it means on its own line (12px mono muted, shown form, i.e. `ws://192.168.1.20:8787`), then
**Change address…** (outline `Button`, `PencilLine` 16px, sized to its label). Shown while the stored
address is plain, in each place of the table at most once (one notice for the group, one per open
workspace, never one per row), and gone in the frame the address is changed. It cannot be
dismissed: it is a state, not a message **(Proposal; see item 11.2 on "once")**. When a workspace's
old address equals the group's, both notices name the same address and either one's flow fixes both.

Actions the maker presses on a plain address (switch on, Add device, Back up with passkey, Try
again, Invite person, Join with a device code) are greyed with R1; if one is triggered by a key or
a race anyway, its own alert line shows **T1** and nothing is sent (criterion 126's refusal). Back-
ground triggers show nothing beyond the notice (no repeated alert per retry).

### 3.3 Change address… (criterion 128)

One flow, opened from either notice. It replaces the button in place by an **inline form box**
(`docs/ui-elements.md` §17), `role="group"` named "Change address", 8px gaps:

1. **Old address**: label 12px, value 12px mono muted, read-only text (`ws://192.168.1.20:8787`).
2. **Used by**: one 12px line formatted in Rust naming what will be rewritten: "Used by My devices,
   Box job and Poster." / "Used by Box job." / "Used by My devices and 4 workspaces." (names cut at
   24 characters, at most two names, then the count). Desktop: the group and every workspace whose
   `share.json` names this exact address (known workspaces: the group's list and the recent list);
   browser: the group record and its workspaces. It is the confirmation of what changes, a fact,
   not a tip **(Proposal; drop it if the customer counts it as a hint)**.
3. **New address**: text field (§11, mono 12px, `autocomplete="off"`, `spellcheck="false"`,
   autofocus, placeholder "Server address"). Prefill: empty on the desktop; in a browser served by a
   cloud, the page origin's address (2.1), selected **(Proposal)**.
4. **Cancel** (secondary, `X`) and **Change** (primary, `Check`), equal width, Cancel left. Enter in
   the field = Change; Escape = Cancel, focus back on Change address….

Validation on Change (not per keystroke, as every field of the Share tab):

| Input | Result, under the field (`AlertLine`, field `aria-invalid`, text kept) |
|---|---|
| empty | "Enter the new address." |
| not an address | "Not a server address." |
| plain, not loopback | T1 |
| the same normal form as the old address | T1 (it is plain by definition) |
| `wss://...` or loopback | goes on to the check |

**Same-cloud check, then rewrite.** After a valid address the form is read-only with
`aria-busy` and the status line "Checking cloud.lan..." (`role="status"`); Cancel stays operable
and aborts the check with nothing written. The app opens the device group's room (or, from a
workspace notice whose address the group does not use, that workspace's room) at the new address
over `wss://` and checks that the server holds that room with the keyring this device holds
**(needs a protocol answer; item 11.1)**. Only then it rewrites, in one step, the server field of the
group, of every workspace in "Used by", and of the tab's Server setting when it held the same old
address; rooms, keys, members, device list and local copies are not touched. A pairing in progress
ends with the usual "Pairing stopped. The code no longer works."

| Outcome | Shows |
|---|---|
| success | the form and the notice leave; states return ("Syncing 3 of 14", "In sync"); no notice; focus to the own row's details button, else Add device (the `0096` rule after a Remove) |
| unreachable or TLS refused | "Cannot reach cloud.lan. Nothing was changed." with **Try again** (`TryAgain`, 28px, `RefreshCw`); the form stays editable |
| the server does not hold the room | "This server does not hold your devices. Check the address. Nothing was changed." (from a workspace notice: "This server does not hold Box job. ...") |
| not a Curvyo cloud (no relay answer) | "cloud.lan is not a Curvyo server. Nothing was changed." |
| no check for 30 s | "The server did not answer in time. Nothing was changed." with Try again |

Every device of the group does this once on its own: it cannot learn the new address from the
others (they are not connected) and never looks it up (no `/.well-known` over the plain address).

**Desktop vs browser.** Same form and texts. Desktop writes `devices/group.json`, each
`.curvyo-workspace/share.json` and the webview's `curvyo.share-server` through the host; a write the
host refuses: "Could not write Box job's settings. Nothing was changed." (all-or-nothing, the
others are rolled back). Browser writes `curvyo.share-server` and the group record; on a cloud's
origin the CSP allows only the page origin, so another address ends as "Cannot reach ...".

### 3.4 What a plain address never does

No socket, no DNS lookup, no reachability probe, no retry timer, no "Reconnecting..." spinner. The
UI never says "Offline" for it (offline is a network state; this is an address state).

### 3.5 Invite links (criteria 125, 128)

Join… field (`JoinEntry`): a `2.` link whose server is plain is refused on parse, before any byte:
`AlertLine` under the field, "T1 T3" as one line ("Not encrypted: ... Use the server's wss://
address. Ask for a new invite."), field `aria-invalid`, text kept, no Join button. The same for a
device code while the tab's server is plain (3.1: Connect greyed with R1).

### 3.6 Restore with a plain address in the record (criterion 128)

Passkey restore (`0096` 9.1, browser): the backup is read from the tab's (encrypted) server; when its
record names a plain group address, the restore does not connect. After the passkey prompt the
restore row is replaced by the **Change address…** form of 3.3 with its first line the `AlertLine`
T2 and "Used by My devices."; the field is prefilled with the tab's server (the backup was just read
there, so it is most likely the same cloud), selected. Buttons **Cancel** and **Restore**. The
same-cloud check runs; then the restore completes as in `0096` ("This device was restored from its
passkey backup."). Cancel: nothing is written, the device stays unpaired, the backup stays on the
server. The recovery-code restore of slice b uses the same step.

### 3.7 Connector and `curvyoctl` (criterion 125)

`--relay` or the configuration with a plain non-loopback address: standard error prints exactly T1
on one line and the process exits with code 2; nothing else is printed after it. (Built in d2; the
text is fixed here.)

### 3.8 Server start, listen part (criteria 1, 129)

No refusal, no warning for an explicit `listen`. The start lines are in 4.2.

## 4. a1: a cloud that holds up against strangers

### 4.1 What a paired device sees (criteria 9, 10)

Limits and the 60 s block are invisible while sync keeps up. When the relay refuses a connection
or a write for `rate` (or too many connections from this device's address) the client retries with
its back-off and the sync state reads **"Server busy, 2 changes waiting"** (`role="status"`, the
`0096` 5.1 table gains this row; `CloudOff` in the pill with the same words). It goes in the frame
the next write is acknowledged. No alert: nothing is lost and nothing is for the maker to do. If it
lasts 5 minutes, one `AlertLine` in My devices: "The server is refusing this device's connections.
Changes are kept. Ask the cloud's operator to list the proxy in trusted_proxies." **(Proposal; the
likely cause is criterion 109's empty list behind a proxy, plan A8)**.

### 4.2 Server console (criteria 1, 14; operator text)

```
Curvyo cloud 0.9.0
Listening on 127.0.0.1:8787 (plain HTTP)
No public URL set: login and discovery are off.
Data directory /var/lib/curvyo opened as is (format 1).
```

With `public_url`: "Public URL https://cloud.lan". Behind a proxy with no `trusted_proxies` (A8
Proposal): "Warning: public URL is https and trusted_proxies is empty; every client counts as the
proxy's address. List the proxy in trusted_proxies." A newer data directory: "This data directory
was written by a newer Curvyo cloud (format 3). Nothing was opened. Start the newer version or
restore a backup." and exit code 2. A held lock: "Another Curvyo cloud is using /var/lib/curvyo.
Nothing was opened." See item 11.4 on "only this computer can use this cloud".

## 5. a2: the cloud in the browser behind the proxy

### 5.1 Browser on the cloud's origin (criteria 2, 7)

- **Server row read-only** **(Proposal)**: label "Server", the page origin's address in the shown
  form (14px, `--toolbar-icon`), a 28px **Copy** icon button (`Copy`, tooltip and name "Copy
  address") and the QR toggle of 6.2. The CSP lets the page reach only its origin, so an editable
  field would only produce "Cannot reach ...". The Pages demo keeps the editable field.
- **Copy feedback** (corrected after the a2 review): the tooltip closes on every press (Radix), so
  a "Copied" tooltip is never seen. For 2 s after a copy the glyph is `Check` instead of `Copy`, and
  a visually hidden `role="status"` beside the button says "Copied" once; the name stays "Copy
  address". A refused clipboard changes nothing (the address is selectable text).
- At `http://localhost:<port>` (also `127.0.0.1`, `[::1]`) the same, address `localhost:8787`.

### 5.2 Not a secure context (W3)

When `window.isSecureContext` is false (an operator's proxy serving plain HTTP on a LAN): the
editor works as usual; in the Share tab the My devices block shows, in place of Add device and
Restore with passkey, an `AlertLine` "This cloud needs https for browsers." followed by a text link
(§4) **"How to set up https"** opening the guide's proxy section in a new tab (a navigation the maker
starts, not a request of the app; criterion 3 holds). The Server row and Join… are absent (they
cannot work). The text is its own constant (`cloud_text::NEEDS_HTTPS`); the `needs-tls` text of
3.1 stays unchanged for its own case, an `https` page with a loopback `ws://` server (mixed
content), so the two never stand for each other (decided in the a2 review; this replaces the
earlier "the `needs-tls` key gets this text"). The rule under My devices ends with the block when
Join… is absent (no divider with nothing below it).

### 5.3 The cloud names another public URL

When `/.well-known/curvyo-cloud` names a `public_url` whose origin differs from the page's: the
same slot shows `AlertLine` "This cloud's address is cloud.example.org." with the text link
**"Open it there"** (same tab) to that URL's origin. Nothing is paired or synced from this origin
(pairing binds the address text). The link stands only for an `https` public URL; for any other
accepted one (an `http` loopback URL) the line stands alone, without the link, and the Server row
and Join… stay absent all the same (corrected after the a2 review).

### 5.4 The server's own page without a web app (W1, operator text)

The one static page when the web directory is missing or of another version, plain HTML in the
browser's own look (`<meta name="color-scheme" content="light dark">`, no style, no script, no
other request; reviewed in a2): heading "Curvyo cloud", then "No web app of version 0.9.0 is installed
on this server. Devices keep syncing. The operator installs it as the guide describes." Nothing
else (no version list, no directory path).

## 6. a3: the desktop finds the cloud

### 6.1 "Connect to a Curvyo cloud" (criteria 5, 130; desktop)

- **Entry**: a 28px icon button at the right of the Server field, `Radar` 16px, tooltip and name
  "Connect to a Curvyo cloud", `aria-expanded`, `aria-controls` the list. Its top is level with the
  input's top (not with the label). Absent while the Server row is read-only (linked) and in the
  browser. Nothing is sent before the maker picks and confirms (R-SYS-007); the browse is local mDNS.
- **List** (in place under the field **and its reachability line**: the label, the field and its
  line are one block and stay together; decided in the a3 review). The `InlinePickList` look of the
  connector list (`0173`), one list look in the app (decided in the a3 review, replacing the 40px
  rows with a `Cloud` glyph first drawn here): `listbox` named "Clouds on this network", rows 28px
  minimum (44 coarse), the cloud's name 12px (ellipsis) over its address 11px muted, the shown form of
  the announced `url` **cut in the middle** (the port stays visible); the tooltip holds the full name
  and address, the accessible name "Workshop, cloud.lan" the full address. No Tab stop of its own:
  Down from the button enters it; Up, Down, Home, End move; Enter picks; Escape, in the list **or on
  the button while the list is open**, closes it and leaves focus on the button. Rows appear as
  found, sorted by name, and never take the focus. Tab order: field, the line's Try again when
  shown, the button, the list.
- **States** (one 12px muted line at the top of the list, `role="status"`): "Searching..." until
  the first row or the end of the search (Avahi's "all for now" or 10 s); then nothing if rows
  exist, else "No clouds found." with **Try again** (a press keeps the focus on the button, the
  search restarts). Where discovery does not exist (no Avahi, other systems): "Clouds cannot be
  found on this system. Type the address." and no rows. An announced `url` that is not `https://`
  (also `http://localhost`: another computer announcing "localhost" means nothing): the row is
  shown with the state words **"Not encrypted"** (S2) as its second line in `--field-invalid`, T1 as its
  tooltip and `aria-description`, `aria-disabled`, and cannot be picked (criterion 125 for discovery
  input; T1 cut to one line of the list said nothing, decided in the a3 review).
- **Confirm** (criterion 5): picking replaces the list by an inline form box, `role="group"` named
  "Connect to <name>": the name 14px (ellipsis, full name as tooltip), the address 12px mono cut in
  the middle to 30 characters (full address as tooltip), **Cancel** (focused) and **Connect**
  (primary, `Check`). The field and the Radar button stay where they are (no jump); the button is
  pressed (`aria-expanded` true) while the confirm stands and a press on it is Cancel. Escape and
  Cancel go back to the list with a fresh search, focus on the Radar button (decided in the a3
  review).
- **Connect**: "Connecting..." (`aria-busy`); the host reads `https://<url>/.well-known/curvyo-cloud`
  (https only). Cancel or Escape while it runs drops the answer when it comes: nothing is changed.
  Success: the Server field holds the cloud's relay address, the list closes, focus to the field
  after it has rendered; when the well-known names another `public_url`, that one is used and one
  status line under the field says "This cloud's address is cloud.example.org." until the tab is
  hidden. Failures, under the confirm, the confirm stays: "Cannot reach cloud.lan. Nothing was
  changed." (Try again; a press moves the focus to Connect, since Try again leaves while it runs)
  / "cloud.lan is not a Curvyo cloud. Nothing was changed." (no Try again: asking again changes
  nothing).
- It sets only the Server field. A device group on another address is not moved: that is Change
  address… (3.3) when its address is plain, else the existing "other server" alert of `0096`.

### 6.2 The cloud's address as a QR code (criterion 5, N4; browser)

Browsers cannot discover, so the web app on the cloud's origin shows its address for typing or
scanning: in the read-only Server row of 5.1 a 28px toggle button (`docs/ui-elements.md` §6, look
"icon": `QrCode`, `aria-pressed`, the Pressed look while the code shows; name and tooltip "Show QR
code" in both states, since a toggle's name does not change with its state; decided in the a3
review) shows under the row the QR of the public URL: a square of whole pixels per module, the
largest that stays within 160px (37 modules: 4px each, 148px; a fractional module size draws
uneven modules), black modules on a white square with a 4-module quiet zone in both themes
(scanners need the contrast; no theme token), `role="img"` with `aria-label` "QR code of
https://cloud.lan". Closed by the toggle or Escape on it. Absent where the page has no public
`https` URL (`http://localhost:<port>`: only Copy address). Drawn by the frontend, not an image
file; no request.

## 7. a4: room full and delete from server

### 7.1 Server storage (criterion 11)

**(Proposal, item 11.5)**: below 90 % the usage is not on the surface (customer rule: no counts).
It is the tooltip of the Workspace block's header state word ("Synced" / "Shared") and that
section's `aria-description`: "Server storage: 1.2 GB of 2 GB." Sizes in Rust, decimal units, one
decimal under 10 ("850 MB", "1.2 GB", "12 GB"). A room with no quota (none set) has no line.

### 7.2 Almost full, full (criteria 11, 58)

| Level | Workspace block, under the state line | Elsewhere |
|---|---|---|
| from 90 % | status line 12px muted, `role="status"`: "Box job is almost full on the server: 1.8 GB of 2 GB." | none |
| 100 %, a write refused (`Nack{full}`) | `AlertLine`: "Box job is full on the server (2 GB). New changes stay on this device until the cloud's operator raises the limit." | sync state "Server full, 3 changes waiting" (My devices detail line, File tab header, pill text); own row line 3 by the worst-state rule |

Other devices keep syncing what fits; nothing stored is lost. When the quota is raised writing
resumes and the lines go in the same frame (no notice). The device group's own room uses the same
texts with "Your devices' list" as the name.

Note 2026-12-13 (UX review 2): with nothing waiting (a new share's snapshot was refused) the sync
state is "Server full" without a count, never "Server full, 0 changes waiting"; likewise "Server
cannot store". The pill's accessible name follows ("Collaboration, 2 people, Server full").

### 7.3 The server cannot store (criterion 16, app part)

`Nack{store}`: sync state "Server cannot store, 2 changes waiting" and one `AlertLine` in My devices
(and the open Workspace block when it is that room): "The server cannot store changes. They are kept
on this device. Ask the cloud's operator to check its disk." Reads keep working; it goes with the
next acknowledged write.

### 7.4 Delete from server (criterion 12)

- **Where** **(Proposal)**: the Workspace block of the Share tab, last control, for a synced or shared
  workspace: outline `Button` "Delete from server" (`Trash2`). The plan's place (My devices block)
  has no per-workspace control: its detail lines are not interactive. So the workspace is opened
  first, as for Invite person.
- **Who**: an admin of the room (a device-group admin for a synced workspace). Others see it greyed
  with the reason "Only an admin can delete it from the server." (tooltip and `aria-description`, the
  Invite person pattern).
- **Confirm**: an **Inline confirm**, destructive variant (not the armed action, because the
  criterion requires the sentence; ui-elements §19 allows either), in place of the button, Cancel
  focused, **Delete** `--destructive` ignoring presses for 400 ms. Sentence in Rust: "Delete Box job
  from the server? Its data there is deleted for your 3 devices and for Ben. Every device keeps its
  copy as local files." (other makers by name, at most two, then "2 other people"; without them only
  the devices). Escape and Cancel close it, focus back on the button.
- **Busy**: "Deleting..." (`role="status"`, `aria-busy` on the block).
- **Done**: the block shows the Local state (header "Local", Invite person, the switch off); focus on
  Invite person; no notice.
- **Refused**: not connected: `AlertLine` "Not connected. Try again when connected." (existing text),
  confirm stays; no answer in 30 s: "Could not delete Box job from the server: the server did not
  answer in time." with Try again. (2026-12-13, a4 UX review: "Nothing was deleted." dropped, the
  app cannot know it; a deletion that arrives after the time-out is shown as the deleted alert of
  7.5 with OK, the device did not see the answer.)

### 7.5 Deleted on the server (criterion 12, other devices)

On a device that learns of the deletion (`Refused{deleted}`, at once or on its next connect): one
alert block, the `0096` 7.2 shape: `AlertLine` "Box job was deleted on the server. Your copy stays
here as local files." with **OK** (`Check`), at the top of the Workspace block when it is open and
in the My devices block otherwise (one block, one OK; dismissing either dismisses both); the same
words once as a canvas notice alert (8 s). Until OK the detail line and the File tab header read
"Deleted on the server". After OK the workspace is Local; sharing it again (Invite person or the
switch) makes a new room. Nothing is deleted locally.

### 7.6 Operator command (criteria 13, 16; operator text)

`curvyo-sync-server admin rooms` prints one header and one line per room, newest activity first,
no names (the server has none):

```
ROOM                              SIZE     RECORDS  DEVICES  LAST ACTIVITY
3fa9c2d1e07b4a55c0de11aa98b2f310  412 MB    18204        3   2026-12-09 14:02
```

`admin delete-room <id> --confirm <id>`: mismatch "The confirmation does not match the room id.
Nothing was deleted." (exit 2); unknown "No room <id> on this server."; done "Deleted room <id>
(412 MB). Its devices are told when they connect." `admin settings` lists the quotas;
`admin settings set room_quota 5GB` answers "Room quota is now 5 GB." No command prints a name,
content or device name. Without the admin socket: "No Curvyo cloud is running on /var/lib/curvyo."

## 8. Keyboard and screen reader (slice a)

| Control | Keys | Name, role, announcement |
|---|---|---|
| Server field | Enter commits, Escape restores | label "Server"; refusal `AlertLine` via `aria-describedby`, announced once |
| Connect to a Curvyo cloud | Enter or Space toggles the list; Down enters it; Escape closes it | icon button, `aria-expanded`, `aria-controls` |
| Cloud list | Down from the button; Up, Down, Home, End; Enter picks; Escape closes, focus on the button | `listbox` "Clouds on this network", rows "Workshop, cloud.lan"; a refused row has `aria-disabled` and T1 as `aria-description` |
| Connect confirm | Tab between Cancel and Connect; Escape = Cancel | `role="group"` "Connect to Workshop"; focus on Cancel; after Cancel on the Radar button, after success on the Server field |
| Change address… | Enter or Space opens the form | outline button; the notice's `AlertLine` is announced once when it first mounts in a session, not on every tab switch **(Proposal)** |
| Change address form | focus on the field; Enter = Change; Escape = Cancel, focus back on Change address… | `role="group"` "Change address"; old address and "Used by" are text in the group's description; check status polite; refusals assertive once |
| Copy address, QR toggle | Enter or Space | names "Copy address", "Show QR code" (in both states) with `aria-pressed`; QR `role="img"` with the address |
| Delete from server | Enter or Space opens the confirm; Escape and Cancel close it | confirm `role="group"` named by its sentence; focus on Cancel; Delete ignores presses for 400 ms |
| Deleted alert, OK | Enter on OK | `role="alert"` once; OK is the block's only stop |

Tab order of the Share tab is unchanged; each new control takes the place of the one it stands
beside (Radar after the Server field, Change address… after its notice, Delete from server last in
the Workspace block). Hit targets 28px (36 coarse). Nothing is colour-only: every invalid state has
its text and `aria-invalid`. No motion beyond the existing `RefreshCw` (static under reduced motion).

## 9. Components

Reused: `SettingField` (refusal line becomes `AlertLine`), `AlertLine`, `Button`, `TryAgain`,
`Tooltip`, the text field look, the Inline confirm (destructive variant), the inline form box, the
`0096` removed-alert block with OK, the canvas notice slot, the pill's `CloudOff` state, the greyed
button with reason (Invite person pattern), `useArm` not needed.

New: **`PlainAddressNotice`** (T2, the address, Change address…), **`ChangeAddressForm`** (used by
the notice and by the passkey restore), **cloud finder** (icon button, list, confirm; desktop),
**address QR** (toggle and square; browser), the **Delete from server** button with its confirm
(Workspace block). To enter into `docs/design-system.md` when each ships (no new token): rows
"Plain address and Change address (a0)", "Connect to a Curvyo cloud (a3)", "Cloud address and QR
(a3)", "Server storage and Delete from server (a4)", and the `0096` 5.1 state table gains "Address
must change", "Server busy, n changes waiting", "Server full, n changes waiting", "Server cannot
store, n changes waiting", "Deleted on the server".

## 10. Review checklist (slice a)

The criterion 125 spelling table typed into the Server field (accepted ones stored, refused ones
show T1 and store nothing); `cloud.lan`, `cloud.lan:8443`, a pasted `https://cloud.lan/`, `localhost`;
shown form round-trips; a stored plain tab server (field invalid, no probe); a plain group address:
notice once in My devices, S1 on rows, detail lines, File tab header, pill; a plain workspace
address different from the group's (own notice in its Workspace block); Change address…: empty,
not an address, plain, same as old, unreachable, wrong cloud, time-out, Cancel during the check,
success (rooms, keyring, document unchanged, sync resumes, notices gone, focus rule); desktop
host write refused (all rolled back); browser variant; invite link with a plain address; device
code with a plain tab server; passkey restore with a plain record (form prefilled, Cancel keeps
the device unpaired); no socket and no lookup in any of these (the test seams); server busy line
and its 5-minute alert; console lines; browser on the cloud origin (read-only Server, Copy, QR);
insecure context line and link; other public URL line; missing web app page; cloud list: searching,
found, none, unsupported system, a non-https announcement, confirm, other public URL, failures;
quota tooltip, 90 % line, full alert and state, raised quota; cannot store; Delete from server as
admin, as non-admin (greyed), offline, time-out; Deleted on the server on an online and an offline
device (one block, OK in either place); operator commands; keyboard-only run of every flow; 800 x
600; 36px coarse targets; both themes (QR square stays white).

## 11. Spec items that cannot be designed as written (suggested rewording; the spec is not edited)

1. **Criterion 128, the wrong cloud.** Nothing says what happens when the maker enters a `wss://`
   address of another server or a typo that reaches one. If the app rewrites first and connects
   after, a server without the room may take the client's upload as a new room and the group
   silently splits. Suggested addition: "Before it rewrites anything the app connects to the new
   address and checks that the server holds the device group's room (or the workspace's room) with
   the keyring the device holds; otherwise nothing is rewritten and the app says the server does
   not hold them." The plan's R5 needs a relay answer that tells a member, after admission, that a
   room is absent (criterion 8 only forbids telling an unadmitted peer). Architect to confirm.
2. **Criterion 128, "show once".** Read literally the notice could be dismissed and the group would
   then stop syncing with no visible reason. Suggested: "My devices and each affected workspace show,
   until the address is changed, one line 'Not encrypted: ...' with one action 'Change address…'".
3. **Criterion 127, bare host and pasted URLs.** It does not say which port a bare host takes, nor
   what a typed `https://` means. Suggested: "a bare host takes port 443 (`wss://`) or, for a loopback
   host, 8787 (`ws://`); a typed `https://host[:port]` is read as `wss://host[:port]` and
   `http://<loopback>` as `ws://`; a path is refused." (Today's normaliser requires a port.)
4. **Criterion 1 and ADR 49wc decision 1, "only this computer can use this cloud".** False under
   criterion 5 itself (a cloud without a public URL is "reached by a typed `wss://` address" through
   a proxy) and under W3 (a browser through the proxy uses the page origin). Suggested console line:
   "No public URL set: login and discovery are off."
5. **Criterion 11, "<used> of <quota>" in the "Sync block".** There is no Sync block since `0105`
   (Workspace block and My devices), and a permanent size line is the kind of count the customer
   removed from the surface. Suggested: "the app shows '<used> of <quota>' in the tooltip and
   accessible description of the workspace's state in the Share tab, and as a line from 90 percent".
6. **Criterion 2, "stated plainly ... in the app's connect page".** The app has no pages, and a
   standing explanation is a hint label. Suggested: "the guide states it; the app shows 'This cloud
   needs https for browsers.' with a link to the guide where a browser is not in a secure context,
   and the desktop app's refusal text (criterion 125) says it for a typed address". Likewise
   criterion 5's "the web app's 'Connect a device' page" becomes "the web app's Share tab shows the
   address with a QR code".
7. **Criterion 126 vs 128.** 126 says "the same refusal as in criterion 125 appears" for a stored
   address, 128 says the notice T2 appears. Suggested for 126: "it is never dialled: the notice of
   criterion 128 appears, and an action the maker starts on that address is refused with the text of
   criterion 125".
8. **Criterion 12, place.** The plan puts "Delete from server" in `MyDevicesBlock.tsx`, which has no
   per-workspace control; these notes put it in the Workspace block (7.4). No spec change needed;
   the plan's Q5 file list changes.

## 12. Slices b to e: outline (full notes when each slice starts)

- **b Accounts and login.** **b1 (sign-in, sign out, the refusals, the operator texts) is written
  in full in section 14; b2 (login required, link, admin view, deletion, the refusals) in section
  15; b3 (desktop sign-in, Sessions) in section 16; b4 (recovery code, Restore my devices, Start
  over) in section 17; the items of this outline are superseded by them.** For b2 to b4, in the Account block of 14.1: **Link to my account** with
  its one-sentence fact (30). The unlock step after sign-in in a fresh browser: **Restore my devices**
  with recovery code or passkey (31), the honest text and "Start over with an empty cloud space"
  behind a destructive confirm (32). "This cloud requires a login" (29), "this cloud requires a
  newer Curvyo" (41), "Sign in again" with sync paused (42, building on 14.3's "Your sign-in has
  ended."), desktop sign-in through the system browser (40), the session list (b3). The **admin view**
  (accounts, quotas, login required with its counts, disable with the room table of 34, delete with
  typed name): open question where it lives (a separate admin page of the web app, Proposal, versus
  a Share tab block); settings with a fresh sign-in (36).
- **c Cloud documents in the browser.** **c1 (the cloud sections with workspace rows, New workspace in
  a browser, the keys step, Save, Download a copy and Save to cloud, the quota lines, no cloud, two
  clouds) is written in full in section 18; c2 (thumbnails, Keep on this device, not available offline,
  the open progress) in section 20 and c3 (Recent) in section 21, one PR; the items below are
  superseded by them.** File tab: one section per cloud by name (66) with the
  workspace list (place mark "in the cloud" / "on this device only", 45) and **Recent** (at most 12,
  thumbnails from the `0095` document row, placeholder first without moving rows, 45, 46, 65),
  virtualised rows and thumbnail fetch near the view (48), open with a cancellable progress (47),
  **Keep on this device** (53), "not available offline" (52), Remove from Recent, Clear Recent,
  "Keep a recent list" (50), New workspace in a browser (44), "Save to cloud" never the default
  for a file from disk (60), the full state of 7.2 in the File tab (58). Desktop shows the same
  lists beside local workspaces (61); no cloud, nothing new (62).
- **d Connector through the cloud.** **Written in full in section 22 and e in section 23 (2026-12-23); the
  items below are superseded by them.** Machines tab: enrol by code with the `0096` code field, check
  words and fingerprint, Pair pressed on the device (67); the path word "through the cloud" / "on the
  local network" on every machine (92); "link lost" and the true job state on return (82, 117);
  "The connection to this machine could not be verified" (71); "machine offline" (84); "update the
  connector" with versions (83); "owner disabled" (76); the owner shown (77); "a job is running"
  refusals and "The connector exits after this job" (118, 124); Rotate credentials (armed) listing
  the devices that must reconnect (80); log-head and keyring-behind warnings (75, 81); "cloud only"
  setting (68); the `curvyoctl` texts (89). Job-safety texts never suggest stopping a running job.
- **e Operations.** No app surface. Operator texts only: image health output, metrics names, log
  lines, backup and restore command output, the upgrade copy report (96 to 106); written with the
  conventions of 4.2 and 7.6 (one fact per line, next step in every error, no names or content).

## 13. Open UX questions (each with a default)

Slice a below; b1's questions are in 14.12.

- **CLOUD-SERVER-RO:** the Server row on a cloud's own origin is read-only with Copy and QR (5.1) /
  editable as on the Pages demo. Default: read-only. **(Proposal)**
- **CLOUD-USED-BY:** the "Used by ..." line in Change address (3.3) / no line. Default: the line,
  because the rewrite reaches workspaces that are not open.
- **CLOUD-QUOTA-LINE:** usage in the tooltip below 90 % (7.1) / the spec's permanent line. Default:
  tooltip (customer rule on counts), item 11.5.
- **CLOUD-DELETE-CONFIRM:** Delete from server asks with the destructive Inline confirm and its
  sentence (7.4) / the armed action without a sentence (the `0096` amendment 15 style). Default: the
  confirm, because criterion 12 requires naming what is deleted and what stays and the act cannot
  be undone for other devices and people.
- **CLOUD-BUSY-ALERT:** the 5-minute "refusing this device's connections" alert naming
  `trusted_proxies` (4.1) / the status line alone. Default: the alert, since the maker cannot see
  why otherwise.

## 14. b1: sign in with your OpenID provider

Authority: `specification.md` criteria 4 (refusal half), 21 (the refusal text), 22 to 27, 37, 38,
39, 110 to 112; ADR k68q (decisions 1 to 6, 9, 11); ADR 1zr0 decision 2 (`/.well-known/curvyo-cloud`
carries the effective `login`); `plan.md` B1.2, B1.4, B1.5, B1.7. Same house rules as the head of
these notes: labels name a control or a state, operation in tooltips, no notice after a success,
every text formatted in Rust. Texts of the app go into a new module
`curvyo-ui-core::account_text` (one responsibility: the words of the Account block); operator texts
into `curvyo-sync-server` (`admin_text.rs` for the admin command, the start lines beside
`Config::start_lines`). Every text below has the name the implementer uses (14.8).

### 14.1 Where sign-in lives

The app has no pages (11.6): the plan's "sign-in page" and "account page" (B1.7) and ADR k68q's
"the page says" are one **Account block** in the Share tab **(Proposal)**. No new tab, no dialog, no
start screen.

| Where | b1 shows |
|---|---|
| Browser on the cloud's origin (`CloudPlace` `cloud`), effective `login` `optional` (or `required`, b2) | the Account block, directly under the read-only Server row (and its QR), above Name shown to others: the Server row names the cloud, the block says who you are on it. A section with the 16px gap and the 1px rule under it, like the Workspace block |
| The same, `login` `off` (default, criterion 112) | nothing: no block, no heading, no greyed button, no line, no `/api/me` request, no console noise in the browser |
| Browser not in a secure context, or on another origin than the public URL (5.2, 5.3; also `http://localhost:<port>` of a cloud with an https public URL) | nothing new: 5.2 and 5.3 stand, and "Open it there" leads to the origin where the block is |
| Desktop app, any cloud (also one with login) | nothing (14.6) |
| Pages demo pointed at a cloud | nothing (criterion 59: a page on another site cannot sign in) |
| Server console, admin command | the operator texts of 14.7 |

The block mounts once the well-known answer and the first `/api/me` answer are both in (no flash
of Sign in buttons for a person who is signed in); `/api/me` failing or not answering in 5 s
keeps the block away (accepted at the b1 review): the signed-out answer is the only one that names the
providers, and a page that cannot name them shows nothing rather than buttons it cannot name. The next
check (Share tab shown, window focus) asks again; a cloud that is down behind its proxy (a 502, 504, or
a 503 without the cloud's JSON body) counts as no answer, so a start or a sign-out then says "Not
connected. Try again when connected.". Signing in is optional in b1: nothing in the Share tab waits for it, nothing
else is greyed or hidden while signed out, and the block says nothing about what signing in is for
(b2's Link to my account carries that sentence).

**One provider and several.** One full-width outline `Button` per configured provider, in the
order of `[[oidc]]` entries in the config file, 8px apart; label "Sign in with Keycloak" (the
provider's `name`, cut with an ellipsis at the button's width, the full label in the tooltip's first
line). Nothing else distinguishes one provider from two: no chooser, no "or" line, no provider
logos (the server serves no image of the provider, and the page fetches nothing from elsewhere,
criterion 3).

### 14.2 How a sign-in runs (criterion 22)

1. **Press** "Sign in with Keycloak" (Enter or Space). If the open document has unsaved changes,
   the existing unsaved-changes check runs first (the one Open and Join… use), because the page
   leaves; Cancel there ends the sign-in with nothing sent.
2. **Busy**: the pressed button takes the Busy look (`LoaderCircle`, label and width kept,
   `aria-busy`), the other provider buttons are `aria-disabled`; a visually hidden `role="status"`
   says "Opening Keycloak..." once. The app asks the cloud to start (14.10 item 2: a JSON `POST`
   answering the provider's URL or a refusal), then navigates this tab there.
3. **At the provider**: the provider's own page; nothing of ours. Browser Back from it restores the
   page (`pageshow` with `persisted`): the busy look is cleared, nothing is shown.
4. **Return**: the cloud's callback sends the tab back to the app with the outcome in the URL
   fragment (14.10 item 2), never a claim, token or code in it. The app reads the outcome once,
   removes it from the address (`history.replaceState`, so a reload shows nothing again), opens the
   panel on the Share tab **(Proposal: the result is in that tab; this is a page load, so the rule
   "no action here changes the selected tab" is not touched)** and puts the focus on the Account
   heading (`tabindex="-1"`).

Start-time refusals (cannot reach the provider, throttled, cloud not reachable) show in place under
the pressed button without leaving the page.

### 14.3 States and their texts

| State | The block shows | Announced |
|---|---|---|
| Signed out | heading **Account**, the provider buttons | nothing |
| Signed out, the session ended on its own (idle 7 days, absolute 30 days, criterion 26) or by Sign out everywhere elsewhere | above the buttons one 12px muted line **"Your sign-in has ended."** (`role="status"`) until the next sign-in or Sign out here **(Proposal, 14.12 CLOUD-SIGNIN-ENDED)**. The page knows it was signed in from a per-browser flag (`localStorage` `curvyo.cloud-signed-in`, no name in it, read and written in `try`/`catch`; without storage the line never shows). Checked when the page loads, when the Share tab is shown and when the window gets the focus back; no timer | polite, once |
| Redirect in progress | 14.2 step 2 | "Opening Keycloak..." |
| Signed in | the **display name** (14px, `dir="auto"`, ellipsis, full name as tooltip) over one 12px muted line, the provider's name, with " · Admin" when this sign-in made the account an admin (ADR k68q decision 3) **(Proposal, 14.12 CLOUD-SIGNIN-ADMIN)**; then a row of **Sign out** (outline, `LogOut`) and **Sign out everywhere** (outline, `LogOut`, Armed action), sized to their labels, wrapping | after a return only: hidden status "Signed in as Marc." once; the section is `role="group"` named "Signed in as Marc with Keycloak" (", admin" appended) |
| Provider cannot be reached (criterion 25), at start or at the callback | `AlertLine` under that provider's button: **"Cannot reach Keycloak. Try again later."** The button itself is the retry (no Try again beside it, it would repeat the button) | assertive, once |
| Sign-in refused: no account (criterion 24), the e-mail domain or group filter (criterion 22), a disabled account (criterion 21, b2) | `AlertLine` under the button: **"This cloud refused the sign-in. Ask your cloud admin and give the reference K7QD."** One text for every refusal, so a stranger learns nothing about the rules; the reason is the operator's (`admin identities`, 14.7) **(Proposal, 14.12 CLOUD-SIGNIN-REF)** | assertive, once |
| Throttled (criterion 27; also 30 starts a minute) | `AlertLine` under the button: **"Too many sign-in attempts from this network. Try again in 4 minutes."** ("in a minute" up to 60 s; minutes rounded up, at most 15) | assertive, once |
| Did not complete (state or nonce wrong, the 10-minute transaction gone, a server restart in between, a replayed callback, a token the checks refuse, `error=access_denied` because the person cancelled at the provider, cookies blocked) | `AlertLine` under the button: **"Sign-in did not complete. Try again."** Never which check failed (that goes to the audit log, criterion 39) | assertive, once |
| The cloud does not answer the start | `AlertLine` under the button: "Not connected. Try again when connected." (the existing text) | assertive, once |
| Sign out | busy look on Sign out, hidden status "Signing out..."; then the signed-out state with, above the buttons, one 12px muted line **"You are still signed in at Keycloak."** (`role="status"`; ADR k68q decision 6) until the next sign-in or the tab is hidden; focus on the first provider button. A session that had already ended counts as signed out (no error) | polite, the line once |
| Sign out everywhere | Armed action (design-system "Armed action", the Send-and-start timings): the first press arms (`--destructive` fill, white glyph, name and tooltip **"Press again to sign out everywhere"**, a polite status repeats it), a press within 400 ms is ignored, the second press acts; it disarms after 4 s, on Escape, a press elsewhere or focus leaving. No sentence, no Cancel (Share tab rule). Then as Sign out, the same line | as Sign out |
| Sign out or Sign out everywhere refused | `AlertLine` under the row: "Not connected. Try again when connected." (no answer) or **"Could not sign out. Try again."** (any other failure); the signed-in state stays, because the cookie cannot be removed by the page (`HttpOnly`) | assertive, once |

Each outcome `AlertLine` stays until the next press of a provider button or Sign out; a new one
replaces it. With several providers the line stands under the button of the provider the outcome
names; an outcome without a provider (a damaged fragment) shows "Sign-in did not complete. Try
again." under the last button.

**What the person can tell the admin** (criterion 21, 24, without leaking claims): the reference, a
random 4-character code (the alphabet of `scripts/new_id.py`) that the server makes for each refused
sign-in and keeps beside it in the in-memory list of ADR k68q decision 3; it is not derived from the
subject or any claim. It reaches the page in the fragment and the operator in `admin identities`
(REF column); with it the admin knows exactly which line is this person's (b2's "Allow" acts on the
same line), instead of guessing by a display name that the person chose at the provider. No name,
subject, e-mail or group is ever shown on a refusal.

**Display name rule** (ADR k68q decision 4, criterion 38): what the server stored at the first
sign-in (`preferred_username`, else the subject, cut to 64 characters). The app shows it after
`account_text::shown_name`, which drops control and bidirectional formatting characters (the rule of
the found clouds' names, criterion 5); a subject-shaped name is shown as it is. No e-mail, picture
or other claim is shown, because none is stored.

### 14.4 Sign out and the provider

Sign out ends the cloud's session only (no RP-initiated logout, ADR k68q decision 6). The line "You
are still signed in at Keycloak." is the one place that says so, as a state after the act, not a
tip. On a shared computer the person signs out at the provider in its own page; the app offers no
link there (it knows no provider logout address and keeps no ID token for one).

### 14.5 Login off, effective login and changes while the page is open

- `login` `off` in the well-known answer: no block (14.1). The app never calls `/api/me` then (the
  account routes answer 404, ADR k68q decision 11).
- Login turned off while a page shows the block: the next check (tab shown, window focus) finds
  `off` and the block leaves without a line; a press in between gets "Sign-in did not complete. Try
  again." and the block leaves at the following check.
- Login turned on while a page is open: the block appears at the next check.
- Several tabs of the same cloud: each re-reads `/api/me` on focus; signing out in one tab shows
  "Your sign-in has ended." in the other when it gets the focus.

### 14.6 The desktop app in b1

Nothing, on purpose: desktop sign-in is b3 (criterion 40). No Account block, no greyed Sign in, no
"sign in in the browser" line, no menu entry, no read of the well-known `login` field for display.
The cloud finder (6.1) and the Server field are unchanged for a cloud with login. Pairing,
syncing and collaboration of slice a and `0096` work exactly as before with `login` `optional`
(criterion 28 is b2's, but nothing in b1 may break it).

### 14.7 Operator texts (server console and admin command)

Same conventions as 4.2 and 7.6: one fact per line, the next step in every refusal, no token, code,
claim value or client address (the log rule of `log.rs`). Console lines carry the built prefix
`curvyo-sync-server: ` and start in lower case like the built start lines ("listening on",
"public URL"); the admin command's answers are sentences.

**Start lines** (after the "public URL" line; criteria 4, 110, 111, 112; ADR k68q decisions 1 to 3):

| Case | Line |
|---|---|
| no `[[oidc]]` entry, `login` `off` | nothing new (criterion 112) |
| providers, `public_url` https, `login` `off` (default) | `login off; OpenID providers keycloak, authentik are configured (admin settings set login optional turns sign-in on)` |
| providers, `public_url` https, `login` `optional` | `login optional; sign-in with keycloak, authentik` |
| providers, `public_url` missing or not https | `login off: sign-in needs an https public_url (it is not set)` / `(it is http://localhost:8787)`; the providers are not contacted |
| `login` set but no provider | `login off: no OpenID provider is configured` |
| exactly one provider, `login` `off` | `login off; OpenID provider keycloak is configured (admin settings set login optional turns sign-in on)` (singular, accepted at the b1 review) |
| providers and no `[[admin]]` entry | `no admin named: nobody is admin; name one in an [[admin]] entry and restart (admin identities lists refused sign-ins with their subjects)` |
| per provider, discovery at start | `OpenID provider keycloak: ready` / `OpenID provider keycloak: cannot read its discovery document at https://id.example.org (timed out after 10 s); sign-in with it fails until it answers`; reasons: `timed out after 10 s`, `connection refused`, `TLS failed`, `not an OpenID discovery document`, `it names the issuer https://other.example, not https://id.example.org`. The server keeps running (criterion 110) |
| that provider answers again (at a later sign-in start) | `OpenID provider keycloak: reachable again` |
| sign-in limits reached for an address | `sign-in attempts limited for one address; its failures are in accounts/audit.log` (no address on the console; no criterion number on an operator's console) |

A config error (an `[[admin]]` naming a provider id that no `[[oidc]]` entry has, an unreadable
`client_secret_file`, an `http` issuer that is not loopback) is reported like the other config
errors and exits with code 2 **(Proposal; architect to confirm against B1.2)**, naming the key and
the provider id, never the secret file's content: `[[admin]] names provider "kc", which no [[oidc]]
entry defines` / `[[oidc]] keycloak: cannot read client_secret_file /etc/curvyo/keycloak.secret
(permission denied)` / `[[oidc]] keycloak: issuer must be https (http only for localhost)`.

**`curvyo-sync-server admin identities`** (ADR k68q decision 3; criterion 111): the refused
sign-ins of the last 24 hours, newest first, at most 20, from memory:

```
TIME              PROVIDER  REF   REASON         NAME          SUBJECT
2026-12-13 14:32  keycloak  K7QD  no account     marc          3f1c9e2a-77b0-4c1e-9a52-0d8e1f6b2c11
2026-12-13 09:05  authentik R2XW  e-mail domain  ben.example   a81f00c4e5d2
```

Times in UTC (`utc_minute`), REASON one of `no account`, `e-mail domain`, `group`, `disabled` (b2);
NAME the display name cut at 24 characters with "...", SUBJECT in full (the operator copies it into
`[[admin]] subject`). Control characters in NAME and SUBJECT print as `?` (a provider-supplied
string must not drive the operator's terminal). Empty: "No refused sign-ins in the last 24
hours." or, when the server started less than 24 hours ago, "No refused sign-ins since the server
started at 2026-12-13 09:00." Login off: "Login is off: nobody signs in, so no sign-in is refused."

**`curvyo-sync-server admin accounts`** (b1 columns; b2 adds STATE, ROOMS, SIZE, QUOTA):

```
ACCOUNT                           PROVIDER  NAME   CREATED     LAST SIGN-IN  ADMIN  SESSIONS
9c2e41d07b4a55c0de11aa98b2f310aa  keycloak  marc   2026-12-13  2026-12-13    yes           2
```

ADMIN is `yes` when an `[[admin]]` subject entry names the account or a live session holds admin
rights from its sign-in (group form), else `-`; SESSIONS counts live sessions. Days only (the store
keeps days). Empty: "No accounts yet." No e-mail, group or token is printed (there is none).

**`admin settings`** gains one line, "Login: optional", with the effective value in brackets when it
differs: "Login: optional (off: sign-in needs an https public_url)". If b1 adds the switch (14.10
item 3): `admin settings set login optional` answers "Login is now optional." (with a provider not
reachable: "Login is now optional. OpenID provider keycloak cannot be reached yet; sign-in with it
fails until it answers."); `settings set create_on_first_login on` answers "New accounts are now
created at the first sign-in. The e-mail domain and group filters of each provider still apply." and
`off` "New accounts are no longer created at the first sign-in. Only people named in an [[admin]]
entry get a new account." (accepted at the b1 review; an existing account still signs in);
`admin settings` lists "Accounts at first sign-in: created|not created"; the refusal reason `full`
reads "account limit" and its footnote ends "nobody new can sign in." until b2 brings the deletion of
accounts; refused: "Login stays off: configure an OpenID provider first."
(criterion 110's words) / "Login stays off: sign-in needs an https public_url."; `set login off`:
"Login is now off." Without the admin socket: the existing "No Curvyo cloud is running on
/var/lib/curvyo."

### 14.8 Text names

App, `curvyo-ui-core::account_text` (provider and person names passed in; `minutes` already rounded):

| Name | Text |
|---|---|
| `ACCOUNT` | Account |
| `sign_in_with(provider)` | Sign in with Keycloak |
| `sign_in_tooltip(provider)` | Opens Keycloak's sign-in in this tab. (second tooltip line) |
| `opening_text(provider)` | Opening Keycloak... |
| `provider_line(provider, admin)` | Keycloak / Keycloak · Admin |
| `signed_in_group(name, provider, admin)` | Signed in as Marc with Keycloak / ..., admin |
| `signed_in_status(name)` | Signed in as Marc. |
| `SIGN_OUT` | Sign out |
| `SIGN_OUT_EVERYWHERE` | Sign out everywhere |
| `SIGN_OUT_EVERYWHERE_ARMED` | Press again to sign out everywhere |
| `SIGNING_OUT` | Signing out... |
| `still_signed_in_text(provider)` | You are still signed in at Keycloak. |
| `SESSION_ENDED` | Your sign-in has ended. |
| `cannot_reach_provider_text(provider)` | Cannot reach Keycloak. Try again later. |
| `refused_text(reference)` | This cloud refused the sign-in. Ask your cloud admin and give the reference K7QD. |
| `throttled_text(minutes)` | Too many sign-in attempts from this network. Try again in 4 minutes. (1: "in a minute") |
| `SIGN_IN_INCOMPLETE` | Sign-in did not complete. Try again. |
| `SIGN_OUT_FAILED` | Could not sign out. Try again. |
| `shown_name(raw)` | the display name without control and bidirectional formatting characters |
| reused `devices_text::NOT_CONNECTED` | Not connected. Try again when connected. |

Server, `curvyo-sync-server`: `login_start_line(effective, providers)`, `login_off_not_https(public_url)`,
`LOGIN_OFF_NO_PROVIDER`, `NO_ADMIN_NAMED`, `provider_ready_line(id)`,
`discovery_failed_line(id, issuer, why)`, `provider_back_line(id)`, `THROTTLE_LINE`;
`admin_text::identities_table(rows)`, `no_refused_text(started)`, `IDENTITIES_LOGIN_OFF`,
`accounts_table(rows)`, `NO_ACCOUNTS`, `login_setting_line(setting, effective)`,
`login_now_text(setting, unreachable)`, `LOGIN_NEEDS_PROVIDER`, `LOGIN_NEEDS_HTTPS`.

**One-line meaning of each new operation:**
- **Sign in with <provider>**: opens the provider's sign-in in this tab and comes back signed in to
  this cloud; no device, workspace, key or setting changes.
- **Sign out**: ends this browser's session on this cloud; the provider's own session stays.
- **Sign out everywhere**: ends every session of this account on this cloud, this browser's too.
- **`admin identities`**: lists the refused sign-ins of the last 24 hours so the operator can name
  an admin or find the person who asks.
- **`admin accounts`**: lists the cloud's accounts with provider, name, days, admin and live sessions.
- **`admin settings set login off|optional`** (only if 14.10 item 3 is taken): whether this cloud
  offers sign-in.

### 14.9 Keyboard, focus, screen reader; components

| Control | Keys | Name, role, announcement |
|---|---|---|
| Account block | Tab order: after the Server row's last control (Copy, QR toggle), before Name shown to others | `section` named "Account", heading 12px semibold (`tabindex="-1"`, the focus target after a return) |
| Sign in with <provider> | Enter or Space | button named by its label; tooltip label plus `sign_in_tooltip`; busy `aria-busy`; the others `aria-disabled` while one runs |
| Signed-in group | not a stop | `role="group"` named by `signed_in_group`; the name and provider line are its text |
| Sign out | Enter or Space; focus to the first provider button after | button "Sign out" |
| Sign out everywhere | Enter or Space arms, again after 400 ms acts; Escape disarms; a held key repeats nothing | name and tooltip change to the armed text while armed; polite status repeats it |
| Outcome lines | not stops | `AlertLine` (`role="alert"`, assertive once); state lines `role="status"` polite once, not again on a tab switch |

Hit targets 28px (36 coarse). Nothing colour-only (every refusal is a sentence with `TriangleAlert`).
`LoaderCircle` static under reduced motion. Works at 800 x 600 and in the 244px panel: provider
labels cut with an ellipsis, the Sign out row wraps.

Reused: `Button` (outline, Busy look), `AlertLine`, the Armed action hook of the Share tab, the
section heading look, the `role="status"` muted line, the unsaved-changes check, `Tooltip`. New:
**`AccountBlock`** and its hook (well-known `login`, `/api/me`, start, sign out, the fragment
outcome, the per-browser flag). No new token. Icons **(Proposal, to add to `docs/ui-elements.md`'s
common symbols when built)**: Sign in `CircleUserRound` (`LogIn` is Join…'s; a key glyph would
suggest the login unlocks keys, which it never does, Frage sw00 A), Sign out and Sign out everywhere
`LogOut`. To enter into `docs/design-system.md` when it ships: a row "Account block (`yccg` b1)" in
"Share tab since `0105`" and "Account" in that table's Order row.

### 14.10 Spec, ADR and plan items that cannot be designed as written

1. **Plan B1.7 and ADR k68q decision 6, "sign-in page", "account page", "the page says".** The app
   has no pages; both are the Account block of 14.1. Criterion 40's "account page" (b3) likewise.
2. **How the outcome of a sign-in reaches the page.** ADR k68q and B1.4 say what is checked, not
   what the browser sees afterwards. Suggested: the callback always answers `303` to
   `<public_url>/#signin=<outcome>` with `outcome` one of `ok`, `refused`, `unreachable`,
   `throttled`, `incomplete`, plus `provider=<id>`, and `ref=<code>` (refused) or `wait=<seconds>`
   (throttled); a fragment, so it is in no server or proxy log; never a claim. And the web app
   starts with a JSON `POST /api/oidc/start` (CSRF rule of decision 7) that answers the provider's
   URL or one of `unreachable`, `throttled`, so start-time refusals show without leaving the page;
   b3's desktop start stays the `GET` with `app=` of decision 5. Architect to confirm (falls back
   to: a `GET` start that redirects back with the same fragment; the texts do not change).
3. **How login becomes `optional` in b1.** The setting exists from B1.0's store, but its command is
   B2.3's, so b1's demo ("signs in with it") has no way to turn sign-in on. Suggested: B1.5 adds
   `admin settings set login off|optional` (14.7); `required` stays b2 (the usage text of b1 lists
   only the two). Alternative: effective `optional` whenever a provider and an https `public_url`
   exist, which would change k68q decision 1's default `off`. Plan owner and architect to choose.
4. **The refused sign-in's reference** (14.3) adds a field and a REASON to the in-memory list of
   k68q decision 3 and to B1.5's `identities`. Architect to confirm.
5. **`/api/me`** must answer the display name, the provider's `name` and whether this session holds
   admin rights (14.3); 401 when signed out. Not named in B1.4.
6. **Wording.** ADR k68q says "<provider> cannot be reached", B1.7 "<provider> is not reachable";
   these notes use the app's existing "Cannot reach X." form. Criteria 21 and 24 quote "ask your
   cloud admin": it is inside `refused_text`.

### 14.11 Review checklist (b1)

Login off with no provider (no block, no `/api/me`, no browser console error, criterion 112); a
provider with no or a plain `public_url` (start line, no block); one provider and two (button
order, long provider name cut); signed in after a return (focus, hidden status, Share tab shown,
fragment gone, reload shows nothing); unsaved document before the press (check runs, Cancel stops);
browser Back from the provider (busy cleared); each outcome: refused (reference shown and found in
`admin identities`), provider down at start and at the callback (under 10 s), throttled (minutes),
did not complete (bad state, cancelled at the provider, server restarted in between); sign out and
the still-signed-in line; Sign out everywhere armed (400 ms, 4 s disarm, Escape) and the other
browser's "Your sign-in has ended."; sign out with the cloud down; no claim, token or code in the
address bar, the history or the page text; desktop app on a cloud with login (nothing new); start
lines for every combination of 14.7; `admin identities` empty, after a restart, with a control
character in a display name; `admin accounts`; keyboard-only run; screen reader announcements once
each; 800 x 600; coarse targets; both themes.

### 14.12 Open UX questions (each with a default)

- **CLOUD-SIGNIN-PLACE:** the Account block in the Share tab under the Server row (14.1) / a block at
  the top of the File tab / a control in the window header. Default: the Share tab, where the cloud
  already is. **(Proposal)**
- **CLOUD-SIGNIN-REF:** a random reference in the refusal and in `admin identities` (14.3) / the text
  without a reference (the admin matches by time and name). Default: the reference, because b2's
  "Allow" otherwise acts on a name anyone can choose at the provider.
- **CLOUD-SIGNIN-ENDED:** "Your sign-in has ended." after a session ended on its own (14.3) / the
  signed-out state alone. Default: the line; b2's "Sign in again" builds on it.
- **CLOUD-SIGNIN-ADMIN:** " · Admin" in the provider line (14.3) / no admin word before b2's admin
  view. Default: the word, so the demo shows that naming the admin worked and that nobody is admin
  without a name.
- **CLOUD-SIGNIN-RETURN:** after the return the panel opens on the Share tab with the focus on the
  Account heading (14.2) / the panel as it was. Default: the Share tab, the only place the result is.
- **CLOUD-SIGNIN-NAME:** "Name shown to others" stays its own setting (b1) / prefilled from the
  account's display name. Default: its own setting; the name a maker shows to collaborators is his
  choice, and b2 decides what the relay `Welcome` carries.

No question for the customer: every choice above is inside the accepted slice and reversible in one
PR.

## 15. b2: require a login, link your devices

Authority: `specification.md` criteria 21, 28 to 30, 34 to 37, 41, 42, 110 (as reworded by the
product owner on 2026-12-14) and Frage n3zg; ADR zway decisions 1 to 3, 6, 7 and its note of
2026-12-14; ADR k68q decisions 1, 3 to 5, 8 item 6, 10, 11; ADR m3wr decision 3 (owner name in
`Welcome`); `adrs.md` dated notes of 2026-12-09 (criterion 34) and 2026-12-14 (b2 pre-build pass);
`plan.md` B2.1 to B2.7. House rules of the head of these notes and of 14: labels name a control or a
state, operation goes into tooltips, counts go into tooltips or the confirm that needs them (a table
of accounts or rooms on the admin page is content, not a hint), no notice after a success, every text
formatted in Rust with a stable name (15.12), destructive acts use the Inline confirm (destructive
variant), the Armed action or the new **typed-name variant** (15.8), never a dialog. **(Proposal)**
marks a reversible choice of these notes.

**Frage n3zg (CLOUD-DESKTOP-LOGIN): A (2026-12-14).** On a cloud that requires a login, a device of a
device group that is linked to an account acts for that account and does not sign in itself.
(Rejected: B, every device signs in itself; C, b2 and b3 as one PR.)

**Two PRs.** Every subsection and every row below is marked **b2a** or **b2b**; the implementer of
b2a builds only what is marked b2a and leaves the rest of the section alone.

| PR | What | Subsections |
|---|---|---|
| **b2a** | tickets, Link to my account, "login required" switched by the operator's command, disable and enable on the admin socket, the device texts (states, refusals, grace line, Sign in again) | 15.0 to 15.5, the b2a rows of 15.1, 15.11, 15.12, 15.13, 15.14 |
| **b2b** | the admin view at `/#admin`, deletion (admin, self, operator), Allow, per-account quotas, the room and byte numbers | 15.6 to 15.10, the b2b rows of 15.1, 15.11 to 15.14 |

b2 ships before b3: **the desktop app cannot sign in** (criterion 40 is b3's). It does not need to
on a linked group (15.0); b3 adds nothing to the desktop texts below except a sign-in for a desktop
whose group is not linked.

### 15.0 What admits a device (Frage n3zg: A; b2a)

On a cloud whose login is required a connection has an **owner** or none. A browser with a ticket is
owned by its account. A device (a desktop, or a browser that is signed out) whose identity is in the
keyring of a device group that is linked to an account is owned by that account, with no sign-in of
its own. A device with neither has no owner (ADR zway note 2026-12-14). What each device sees:

| Device | Grace running | Grace ended |
|---|---|---|
| Owned (a ticket, or a linked group) | syncs and creates rooms; no grace line; **nothing is new on screen** | the same |
| Not owned | syncs the rooms it already has; cannot create a room; shows the grace line (15.3, 15.4) | refused `login-required` (15.4) |
| Owned by a disabled account | refused `account-disabled` (15.4), within a minute | the same |

So turning "login required" on cuts nobody off who has linked: the maker's own desktop of a linked
group keeps working before, during and after the grace. Criterion 42 is read as the product owner
reworded it (15.15 item 1): a signed-in browser whose session ends keeps syncing when its group is
linked; syncing pauses only for a device without an owner after the grace.

### 15.1 Where things live

| Surface | Shows | PR |
|---|---|---|
| Browser on the cloud's origin, Account block (14.1), signed in | the state word "Linked" in the provider line (15.2); **Link to my account** while this browser's group is not the account's linked group; **Open cloud admin** (text link, only when `/api/me` says `active` or `renew`, 15.7); **Delete my account** (15.6) | Linked and Link b2a; the other two b2b |
| The same, signed out | b1's block; above the provider buttons "Your sign-in has ended." (14.3) when a session ended, and the grace line when the relay sent `Grace` (15.4) | b2a |
| Share tab, My devices block, any build | one access `AlertLine` for the device group's room (15.4), the grace line on the desktop (15.3), the sync-state words of 15.4 on rows and detail lines | b2a |
| Share tab, Workspace block | the access `AlertLine` of the open workspace's room (15.4) | b2a |
| File tab Workspace header line, collaboration pill | the short state words of 15.4 ("Login required", "Account disabled", "Sign in again", "Needs a newer Curvyo") | b2a |
| `/#admin` on the cloud's origin, the admin view of the same web app (a fragment, no route) | 15.7 to 15.10; only for a session whose `/api/me` says `active` or `renew` | b2b |
| Desktop app | no Account block, no Link, no sign-in control (b3); only the states and lines of 15.3 and 15.4 | b2a |
| Server console, `admin` command | 15.11 | b2a and b2b |

### 15.2 Link to my account (criterion 30; b2a)

**Where**: the Account block, signed in, in a browser that is a device of a device group on this
cloud and whose group room is not the account's linked group (`GET /api/account` returns the linked
group's room id; the browser compares it with its own, 15.15 item 4). A row under the provider
line, above Sign out: outline `Button` **Link to my account** (`Link2` 16px, sized to its label).
Not shown: on the desktop (it has no ticket and so no Link), in a browser that is in no device group
(nothing to link), once its group is the account's linked group.

**Who**: the relay admits `Link` only from a ticketed admin of the room (ADR zway decision 2). A
browser that is a member but not an admin of its group sees the button greyed (`aria-disabled`, Tab
stop kept) with the reason "Only an admin device can link My devices." as tooltip and
`aria-description` (the Invite person pattern).

**Confirm** (Inline confirm, **start variant**, accent look, because it changes what the cloud knows
and the app has no Unlink; Cancel focused, the action ignores presses for 400 ms). The sentence, in
Rust, carries criterion 30's one sentence:

> Link your devices to marc? The cloud then knows which rooms are yours and their sizes, not what
> is in them. A device group belongs to one account.

Buttons **Cancel** (76px) and **Link** (accent, `Link2`). No sentence about the desktop: linking
cuts no device off (15.0).

**Busy**: "Linking..." (hidden `role="status"`), `aria-busy` on the block. The app sends `Link` on
the group room, then on every room where this device is an admin (B2.4). The answer is a `LinkDone`
frame: it is **not a refusal**, the connection and the sync go on, so no state word and no change of
the sync state follows from any outcome below.

**Done** (`LinkDone` `done`): the row leaves, the provider line reads "Keycloak · Linked" (" · Admin ·
Linked" for an admin); the word "Linked" has the criterion 30 sentence as its tooltip ("The cloud
knows which rooms are yours and their sizes, not what is in them."); focus on Sign out; no notice.
The signed-in group's accessible name gains ", devices linked".

**The other outcomes of the group room** (`AlertLine` under the row, the confirm closes, focus back
on the button; the alert stays until the next press of Link or a reload):

| `LinkDone` / event | Text |
|---|---|
| `linked-room`: the group room already belongs to another account | "Not linked: these devices belong to another account on this cloud. Sign in with that account." |
| `linked-account`: this account already has another device group | "Not linked: this account already has other devices on this cloud. Ask your cloud admin." |
| `store`: the server could not save the link | "Could not link: the cloud could not save it. Try again." with Try again |
| no ticket (session ended meanwhile) | the Sign in again state of 15.5 |
| not connected, no answer in 30 s | "Not connected. Try again when connected." / "Could not link: the server did not answer in time." with Try again |

The two `linked` texts are the two words of the answer; the app never has to guess which applies.
**On any other room** (a workspace this browser administers) every outcome, `linked-room` and
`store` included, is silent: a workspace someone else created stays theirs, and a `store` is tried
again at the next connection (B2.4).

**Every other device of the group**: nothing changes on screen except the provider line of a
signed-in browser of the same account. A desktop of the group needs nothing: it was admitted
before (during the grace) and is owned by the account from its next connection on (15.3).

### 15.3 The desktop app in b2 (b2a)

The desktop cannot sign in, so it never shows a sign-in, Link or account control: no dead control.
What it sees, by the cloud's effective login:

| Cloud, and the desktop's device group | The desktop sees and can do |
|---|---|
| login `off` or `optional` (criterion 28) | exactly slice a and `0096`: pair, sync, share, invite, delete from server. A browser of the group may link it; the desktop shows nothing about it |
| `required`, **group linked** (also after the grace) | **nothing changes**: it syncs, creates rooms (linked to the account at once), pairs and invites as before; no grace line, no state word, no alert |
| `required`, grace running, **group not linked** | syncs every room it has. My devices shows the **grace line** (status, 12px muted, `role="status"`, under the device list): "Your devices need an account on this cloud from 13 Jan 2027. Link them in the web app at cloud.lan." (from the `Grace` frame, 15.4). Pairing works. Every control that makes a **new room** (switch Sync to my devices on for a new workspace, Share, Add a device when there is no device group yet) is refused by the relay: the first refusal shows its `AlertLine` "This cloud requires a login to add rooms. Link your devices in the web app at cloud.lan. Your work stays on this device." under the pressed control, and from then on (per server address, in memory) those controls are greyed with the reason "This cloud requires a login." Join with a device code and Add a device on an existing group stay enabled: they are the way out |
| `required`, grace ended, **group not linked** | refused `login-required`: state "Login required" on the own row, detail lines, File tab header and pill; one `AlertLine` in My devices: "This cloud requires a login. Add a browser at cloud.lan as a device and choose Link to my account there. Your work stays on this device." No retry spinner; the app asks again at start, on window focus and every 10 minutes **(Proposal)**, so a link or the switch turned off is found without a press |
| `required`, the account of its group disabled | 15.4 "Account disabled" |
| a newer cloud | 15.4 "Needs a newer Curvyo" |

**The way out** of the last two states: on the desktop, Add a device; in a browser at the cloud's
address, Join with a device code, sign in, **Link to my account** (15.2). The group is then linked;
the desktop is owned by the account from its next connection (the grace line and the state leave
without a press, no notice). A device group that does not exist yet cannot be created on a required
cloud without an owner: that desktop joins a browser's group the same way (15.15 item 6).

Local work never stops: documents open, edit and save to the local workspace folders; changes
wait and are sent when the cloud admits the device again. The desktop never reads `/api` and never
shows a provider name.

### 15.4 States and refusals on a syncing device (criteria 21, 29, 34, 41, 42; b2a)

One rule for all: the relay's refusal becomes a **state word** in the short slots (own device row
line 3 by the worst-state rule, detail lines, File tab header, pill text and accessible name, with
", n changes waiting" as in 7.2) and **one `AlertLine`** per room kind: in My devices for the group
room (it covers "every synced workspace" because they all share the cause, a device with an owner
is not refused for one room alone), in the Workspace block for the open workspace. No canvas notice,
no repeated alert per retry; the alert announces once (assertive) when the state first appears in a
session. Every sentence ends with what stays ("Your work stays on this device."). Nothing is deleted
locally by any of them.

| Cause (relay) | State word | `AlertLine`, group room | `AlertLine`, a workspace room (Box job) |
|---|---|---|---|
| `login-required`, browser, group not linked, signed out or never signed in | Login required | "This cloud requires a login. Sign in to keep syncing. Your work stays on this device." | "This cloud requires a login. Sign in to keep syncing Box job. Your work stays on this device." |
| `login-required`, browser, group not linked, whose session ended (criterion 42) | Sign in again | 15.5 | 15.5 |
| `login-required`, desktop, group not linked, grace ended | Login required | "This cloud requires a login. Add a browser at cloud.lan as a device and choose Link to my account there. Your work stays on this device." | "This cloud requires a login to keep syncing Box job. Your work stays on this device." (the way out is in My devices) |
| `account-disabled` | Account disabled | "The cloud admin disabled the account your devices belong to. Your work stays on this device. Ask your cloud admin." | "Box job is closed on this cloud: the account it belongs to is disabled. Your copy stays here." (the device cannot tell whose account; it never guesses a name) |
| `deleted` (an account deletion deleted the room, also while it runs; since b4b also Delete old cloud space, 17.9) | Deleted on the server | "The cloud space of your devices was deleted. Every device keeps its work as local files." on the desktop, "The cloud space of your devices was deleted." in a browser (b4b text, 17.9 U5 and M4; before: "The account your devices belong to was deleted on this cloud. ...") with OK, in the 7.5 shape; the device stops dialling the room; after OK it is "Only this device" and Add device starts a new group | 7.5 (exists) |
| `Refused{protocol}` (criterion 41) | Needs a newer Curvyo | "This cloud requires a newer Curvyo. Update this app. Your work stays on this device." | the same sentence once, in My devices only |

A device of a **linked group** is never in the `login-required` rows (15.0): it is owned. A room
that belongs to another account (Ben's workspace, linked to Ben) admits a member whose own group is
linked, so no state names another maker; the device that is refused has no owner at all, which is
why the workspace line for it carries no name. The former lines "Ask Ben to link his devices" and
"the desktop app cannot sign in to a cloud" do not exist.

**Grace running** (required, the device has no owner; the relay sends `Grace{end}` after `Welcome`
to such a connection, so a device that is owned never learns of the grace): no state word (sync
works); the grace line of 15.3 on the desktop, and in the browser's Account block, above the
provider buttons of a **signed-out** browser: "Your devices need an account on this cloud from 13
Jan 2027." (status, polite once). A signed-in browser has a ticket and an owner, shows no line and
has the Link row. The day is the day of `end`, in UTC, the day the operator's `grace_end` names
**(Proposal)**. From 7 days before the end the line is an `AlertLine` instead **(Proposal, 15.16
CLOUD-GRACE-ALERT)**. **Grace ended**: the rows above. **Login turned off again, or the group
linked**: the line and the states leave at the next connection, which is admitted; no notice.

**Old app** (criterion 41): an app before protocol 4 shows its own text for `Refused{protocol}`
("Could not sync Box job: the server refused the connection." today); nothing in b2 can change it.

### 15.5 Sign in again (criterion 42; b2a)

When the browser's session ends while it syncs (expiry, Sign out in another tab, Sign out
everywhere elsewhere, a disable) the app learns it at its next `/api` call or reconnection (a ticket
request answered "signed out"):

- **Workspaces keep working locally** and, **when this browser's group is linked, keep syncing**:
  the browser is owned by the account through its group (15.0), no word, no alert, no pause. Only
  the actions that need a ticket (Link, Delete my account, the admin view) are greyed with the
  reason "Your sign-in has ended." (tooltip and `aria-description`; "Sign in again" is only the refusal's state word and button below); the Account block shows 14.3's "Your sign-in has ended." and the provider
  buttons.
- **When the group is not linked and the grace has ended** the relay refuses `login-required`: the
  sync **pauses**; open documents edit and save to the browser's store; changes are counted as
  waiting. **State word** "Sign in again" (", 3 changes waiting") on the own row, detail lines, File
  tab header and pill.
- **My devices**, one `AlertLine` (only in that second case): "Your sign-in has ended. Changes wait
  on this device until you sign in again." followed by the outline `Button` **Sign in again**
  (`CircleUserRound`, sized to its label). A press runs the b1 sign-in with the provider of the ended
  session (its id is kept in the per-browser flag of 14.3, never a name; **Proposal**), including the
  unsaved-changes check; with no provider known it moves the focus to the Account heading. After the
  return, sync resumes and the waiting changes go; no notice.
- **During the grace** a browser without a linked group keeps syncing whatever its session does: the
  Account block shows "Your sign-in has ended." and the grace line, nothing else.

### 15.6 Delete my account (criterion 36; b2b)

**Where**: the Account block, signed in, last control: destructive `Button` **Delete my account**
(`Trash2`), full width, 16px above it (separated from Sign out). Desktop: none (b3).

**Confirm** (typed-name variant of 15.8, in place of the button, `role="group"` named by its first
sentence): sentence in Rust from `GET /api/account` (rooms and bytes of the linked group, 15.15 item 4):

> Delete your account marc and its 4 rooms (1.2 GB) from this cloud? They are deleted for your
> devices and for everyone you share them with. Your key backups on this cloud are deleted too.
> Every device keeps its copy as local files. This cannot be undone.

(no rooms: "Delete your account marc from this cloud? This cannot be undone."). Then the field
"Type marc to confirm" (label above, text field §11, `autocomplete="off"`, `spellcheck="false"`,
autofocus), **Cancel** and **Sign in and delete** (destructive, `aria-disabled` until the field
equals the display name exactly, after trimming spaces at both ends; reason "Type marc to
confirm."). Escape and Cancel close it, focus back on Delete my account.

**Fresh sign-in**: the press runs the unsaved-changes check and the b1 start with the deletion
intent (`prompt=login`, `max_age=0`; ADR k68q decision 8 item 6), "Opening Keycloak..."; the person
signs in again at the provider; the server deletes only when that sign-in is the same account and
its `auth_time` is within 300 s.

**Return** (the fragment `#delete=<outcome>`, B2.5; read once, then removed like b1's); focus on the
Account heading:

| Outcome | The Account block shows |
|---|---|
| deleted | the signed-out state (provider buttons) with, above them, the status line **"Your account was deleted. Every device keeps its work as local files."** until the tab is hidden (criterion 36's "told the local copies stay"; a state after the act, not a success notice). The devices of the deleted group then show 7.5's "Deleted on the server" per room |
| another account signed in at the provider | `AlertLine` under Delete my account: "You signed in as another account. Nothing was deleted." The session is the old one |
| the provider did not ask again (`auth_time` too old) | "Keycloak did not ask for your sign-in again. Nothing was deleted." |
| provider unreachable | "Cannot reach Keycloak. Nothing was deleted." |
| did not complete | "Sign-in did not complete. Nothing was deleted." |
| the deletion failed after the sign-in (store) | "Could not delete your account. Try again." |


### 15.7 The admin view: where and who (criteria 25, 35, 37, 111; b2b)

**Where** (decided by the architect, 2026-12-14; formerly CLOUD-ADMIN-PLACE): the admin view lives at
`/#admin` on the cloud's origin, full window, a view of the same web app opened from the Account
block's text link **Open cloud admin** (§4 Text link, `ShieldCheck` 14px, opens a new browser tab,
`rel="noopener"`). The link is shown only while `GET /api/me` answers `admin` `active` or `renew`
(`none`: no link). The 244px panel cannot hold an account table, and the editor must not be left
with unsaved work to manage accounts. **(Proposal)** The tab at `/#admin` does not start the editor,
the wasm or any sync connection: the entry reads the fragment and `/api/me` first, so the admin tab
holds no device identity and cannot disturb the other tab's sync.

**Who sees it**: a session whose `/api/me` says `active` or `renew`. Everybody else sees **no
trace**: no link, no greyed button, no word; a person who types `/#admin` gets the editor, and the
page removes the fragment (`history.replaceState`) before it renders anything, because every
`/api/admin` answer to them is the same 404 (criterion 37). The admin code is a lazily loaded chunk
requested only after `/api/me` answered `active` or `renew`, so a non-admin's browser never requests
it. A signed-out visitor is a non-admin.

**Admin rights older than 12 hours** (`admin` `renew`, ADR k68q decision 3): the page shows only its
header and "Admin functions need a sign-in from the last 12 hours." with one outline button per
provider ("Sign in with Keycloak"); before leaving, the app keeps "admin" in `sessionStorage`, and
after the sign-in outcome is read (b1's fragment) it sets the fragment back to `#admin` (the app's
own intent, no server field, 15.15 item 4). The same view when an action is
answered 404 while the page is open (rights ended): the action's line says "Your admin rights
ended. Sign in again." and the page switches to this view.

**Layout**: `--panel-bg` page, content column max 1040px, 16px gutter, 24px between sections; a
header row: "Curvyo cloud admin" (16px semibold) and the cloud's name (12px muted), at the right the
admin's display name and **Back to Curvyo** (text link to `/`, same tab). Sections in this order,
each a `section` with an `h2` (14px semibold): **Accounts** (15.8), **Sign-in requests** (15.9),
**Login and quotas** (15.10), **Providers and admins** (15.10). Tables are real `table`s with
`th scope="col"`, 32px rows (40 coarse), 12px text, numbers right-aligned; under 720px a table
scrolls sideways inside its own frame (the page never does). Nothing on the page shows a document,
workspace, device or maker name (the server has none).

### 15.8 Accounts (criteria 21, 34, 35; b2b)

**List**: a filter field "Find account" (search field §11, filters by display name, case-insensitive,
as typed) over the table; rows sorted by last sign-in, newest first; virtualised (up to 10,000).
The count of accounts is the section heading's tooltip ("12 accounts"), not a line.

| Column | Content |
|---|---|
| Name | display name (`shown_name`, `dir="auto"`, ellipsis at 200px, full in tooltip); a disclosure button on it opens the row's details (`aria-expanded`) |
| Provider | the provider's `name` |
| Created, Last sign-in | "13 Dec 2026" |
| Rooms | linked rooms, a number (rooms: the server cannot tell a device group's room from a workspace's) |
| Stored | bytes of the linked rooms ("1.2 GB", 7.1's units) |
| Quota | "5 GB" or "None" |
| State | "Disabled" in `--destructive` text, "Admin" (from the `[[admin]]` subject form or a live admin session), or empty |

**Row details** (one open at a time, under the row, the inline form frame): **Quota** (number field
§10, unit GB, empty = none; commit on Enter or blur; refusals under it: "Enter a size in GB.", "Must
be at least 0.001 GB." (the 1,000,000-byte floor of the a4 note), "Not connected. Try again when
connected."); **Disable** (destructive outline, `UserX`) or **Enable** (outline, `UserCheck`, one
press, no confirm: it lets people back in); **Delete** (destructive, `Trash2`). Escape closes the
details, focus back on the name.

**Disable** opens the Inline confirm, **destructive variant**, in the details (Cancel focused, 400
ms): the sentence, then the **room table**:

> Disable marc? Their sessions end and these 3 rooms close within a minute, for marc's devices and
> for everyone else in them. Nothing is deleted; Enable opens them again.

**Room table** (criterion 34, `adrs.md` note 2026-12-09, plan open point 1), one row per room linked
to the account; a `table` named "Rooms of marc":

| Room | Size | Last write | Members | Online | Also used by |
|---|---|---|---|---|---|
| 3fa9c2d1 | 412 MB | 9 Dec 2026 | 3 | 2 | ben, 1 member without an account |

Room = the first 8 hex digits (mono; the full id in the tooltip); Members from the public keyring;
Online = connections now; Also used by = display names of other accounts whose linked device group
shares a member identity with the room's keyring, at most three then "and 4 more", plus "n members
without an account"; empty when only the account's own devices are members ("-"). More than 10 rooms:
the 10 largest, then one row "and 14 more rooms, 3.1 GB" **(Proposal)**. No room: the sentence alone
("Disable marc? Their sessions end within a minute."). The view never says workspace, machine or
device: it cannot tell them apart.

Confirmed: busy "Disabling..." (status); then the row's State reads "Disabled", the details show
Enable, focus on Enable; no notice. Refused: "Could not disable marc: the server did not answer in
time." with Try again.

**Delete** opens the **typed-name variant** (new, enter into `docs/ui-elements.md` §3 and the
design-system "Inline confirm" row when built): the destructive Inline confirm plus, between the
sentence and the buttons, a text field labelled "Type <name> to delete" (autofocus instead of Cancel,
because typing is the first act); the action is `aria-disabled` until the trimmed field equals the
display name exactly (reason as tooltip: "Type marc to delete."); Enter in the field acts only then;
the 400 ms guard counts from the moment it becomes enabled; Escape and Cancel close it. Sentence and
room table:

> Delete marc and their 3 rooms (1.4 GB) from this cloud? The rooms are deleted for marc's devices
> and for everyone else in them; marc's key backups on this cloud go too. Every device keeps its copy
> as local files. This cannot be undone.

Confirmed: "Deleting..." then the row leaves the table; focus on the filter field; no notice.
Two accounts with the same display name: the typed name confirms the row it was opened from (the
account id is what is sent). A named admin deleted here gets a new, empty account at their next
sign-in (ADR k68q decision 3); the view says nothing about it.

### 15.9 Sign-in requests: Allow (ADR k68q decision 4, criterion 24; b2b)

The refused sign-ins of the last 24 hours (the in-memory list of 14.7, at most 20), newest first:

| Time | Provider | Reference | Name | Reason | |
|---|---|---|---|---|---|
| 13 Dec 14:32 | Keycloak | K7QD | marc | No account | **Allow** |

Reference mono semibold (the person reads it to the admin, 14.3); Reason one of "No account",
"E-mail domain", "Group", "Disabled", "Account limit". **Allow** (outline, `UserPlus`, 28px, one press:
it creates an account, which the admin can disable or delete): busy, then the cell reads "Allowed"
(state word) and the row stays until the list is read again. Allow is absent on "Disabled" (Enable is
in Accounts) and greyed on "Account limit" ("The cloud holds 10,000 accounts. Delete one first.").
The person then signs in again; the view tells nobody. No subject in the view (the operator's
`admin identities` has it). Empty list: the table is replaced by "No refused sign-ins in the last 24
hours." (the state of an empty list, as "No clouds found."). Read when the page opens and when the
window gets the focus.

### 15.10 Login and quotas; providers and admins (criteria 29, 110; b2b)

**Login required** (Toggle button §6, row-wide 320px, `ShieldCheck`, label "Login required",
pressed while required). The view switches only `optional` and `required` (decided by the architect,
2026-12-14; formerly CLOUD-ADMIN-OFF); **off** stays the operator's command, because turning sign-in
off from a page that needs a sign-in locks the admin out of it. The operator can switch
`required` on from the console in b2a already (15.11); this toggle is the same setting. Its tooltip is the effective setting in words ("Rooms without
an account need one from 13 Jan 2027.").

- **Turning it on** opens the Inline confirm, **start variant** (accent), under the button, with the
  numbers read from the server when it opens (`role="status"` "Counting rooms..." meanwhile):

  > Require a login on this cloud? 12 of 40 rooms have no account. They keep syncing for the grace
  > period, then this cloud refuses them until an account links them; their data stays. From now on
  > only a signed-in account and the devices linked to it can create a room.

  Nothing is said about the desktop app: devices of a linked group are not affected (15.0), and
  the rooms of a group that is not linked are in the count. No unlinked room: "Require a login on
  this cloud? Every room has an account. From now on only a signed-in account and the devices
  linked to it can create a room." Then the field **Grace period** (number field, "days", 0 to 365,
  default 30, the setting `grace_days`; 0 reads in the sentence as "this cloud refuses them at
  once"), **Cancel** and **Require login**. Done: the button is pressed, the grace row appears; no
  notice.
- **Grace row** (only while required): label "Grace period ends", a text field with the date (the
  setting `grace_end`, `2027-01-13`, ISO as typed, committed on Enter or blur; refusals "Enter a date as 2027-01-13.",
  "Must be today or later."); its `aria-description` and tooltip "12 rooms without an account". After
  the end the label reads "Grace period ended" and the field stays editable (a later date lets them
  in again).
- **Turning it off** (pressing the pressed button): one press, no confirm, because it only lets
  rooms in; the grace row leaves.
- **Refusals** under the button: "Configure an OpenID provider first." (criterion 110; `no-provider`,
  only reachable when the configuration changed under a running page), "Sign-in needs an https
  public_url." (`no-https`), "Not connected. Try again when connected."

**Create accounts at first sign-in** (Toggle button, `UserPlus`): pressed = `create_on_first_login`;
tooltip "The e-mail domain and group filters of each provider still apply." One press, no confirm.

**Quotas**: **Room quota** (number field, GB, at least 0.001, default 2) and **Total quota** (GB,
empty = none), committed on Enter or blur, the refusals of the account quota.

**Providers and admins** (read only; criterion 22; the section heading's tooltip "Set in the
configuration file on the server."): table Providers (Name, Id, Issuer mono middle-cut, Filters:
"e-mail domain example.org", "group curvyo-users" or "-", State "Ready" or "Cannot be reached");
table Admins (Provider, "Subject 3f1c9e2a-..." mono middle-cut or "Group curvyo-admins"). Plain text,
no control, no edit look.

### 15.11 Operator texts (admin command; style of 14.7; b2a unless marked)

One fact per line, the next step in every refusal, no name of a document, workspace or device;
display names cut at 24 characters with control characters printed as `?`. Accounts are named by
their 32-hex id or a unique prefix of at least 8 hex digits (display names are not unique).

`admin accounts` gains STATE (`disabled`, `-`) in **b2a**, and ROOMS, SIZE, QUOTA in **b2b** (after
SESSIONS):

```
ACCOUNT                           PROVIDER  NAME  CREATED     LAST SIGN-IN  ADMIN  SESSIONS  STATE     ROOMS  SIZE    QUOTA
9c2e41d07b4a55c0de11aa98b2f310aa  keycloak  marc  2026-12-13  2026-12-13    yes           2  -             4  1.2 GB  none
```

`admin rooms` gains ACCOUNT (the display name, or `-` for an unlinked room) in **b2a**.

| Command | Answer | PR |
|---|---|---|
| `admin settings set login required` | "Login is now required. 12 of 40 rooms have no account; they keep syncing until 2027-01-13 (30 days), then they are refused until an account links them. Their data stays." / with none unlinked: "Login is now required. Every room has an account." Refused as in 14.7: "Login stays off: configure an OpenID provider first." / "... sign-in needs an https public_url." | b2a |
| `admin settings set login optional` (from required) | "Login is now optional. Rooms without an account sync again." | b2a |
| `admin settings set grace_days 14` | "The grace period is now 14 days. It starts when login becomes required." | b2a |
| `admin settings set grace_end 2027-02-01` | "Rooms without an account sync until 2027-02-01." / not required: "Login is not required; set grace_days instead." / past: "The date must be today or later." | b2a |
| `admin settings` | adds "Login: required (rooms without an account sync until 2027-01-13)" or "(... are refused since 2027-01-13)", "Grace period: 30 days" | b2a |
| `admin disable <account>` | "Disabled marc (9c2e41d0). Their sessions ended; these rooms are refused now:" then the room table of 15.8 with columns ROOM, SIZE, LAST WRITE, MEMBERS, ONLINE, ALSO USED BY; "Already disabled." | b2a |
| `admin enable <account>` | "Enabled marc (9c2e41d0). Their rooms are open again." / "Not disabled." | b2a |
| `admin delete-account <account>` without `--confirm` | the room table, then "Nothing was deleted. To delete marc and these 3 rooms (1.4 GB), run: admin delete-account 9c2e41d0 --confirm 9c2e41d07b4a55c0de11aa98b2f310aa" (exit 2) | b2b |
| `admin delete-account <account> --confirm <id>` | "Deleted marc (9c2e41d0) and 3 rooms (1.4 GB). Their devices are told when they connect." / mismatch: "The confirmation does not match the account id. Nothing was deleted." (exit 2) | b2b |
| `admin quota <account> 5GB` / `none` | "Quota of marc is now 5 GB." / "marc has no quota now." | b2b |
| `admin allow <REF>` | "Allowed K7QD: an account for marc (keycloak) was created. They sign in again." / "No refused sign-in K7QD in the last 24 hours." / "K7QD was refused for a disabled account: run admin enable." / "The cloud holds 10,000 accounts, the most it keeps; delete one first." | b2b |
| any account argument | unknown: "No account 9c2e41d0 on this cloud." / ambiguous prefix: "9c2e matches 2 accounts; give at least 8 hex digits." | b2a |

The `admin disable` table is the operator's own; the browser's (15.8) is b2b. Start lines (after the
login line of 14.7, **b2a**): `login required; sign-in with keycloak; rooms without an account sync
until 2027-01-13` / `... are refused since 2027-01-13`. The account-limit footnote of 14.7 ends
"delete an account to let somebody new sign in." from **b2b** on (the deletion exists then).

### 15.12 Text names

App, `curvyo-ui-core` (names and numbers passed in, sizes and dates formatted there). PR column: the
PR that builds the name; a name not listed here is unchanged.

| Module | Name | Text | PR |
|---|---|---|---|
| `account_text` | `LINK_TO_MY_ACCOUNT`, `LINK` | Link to my account / Link | b2a |
| | `link_confirm(account)` | Link your devices to marc? The cloud then knows ... (15.2; no desktop sentence) | b2a |
| | `LINKED_WORD`, `LINKED_TOOLTIP` | Linked / The cloud knows which rooms are yours and their sizes, not what is in them. | b2a |
| | `LINKING`, `LINK_ONLY_ADMIN` | Linking... / Only an admin device can link My devices. | b2a |
| | `LINK_REFUSED_OTHER_ACCOUNT` (`linked-room`), `LINK_REFUSED_OTHER_GROUP` (`linked-account`) | Not linked: these devices belong to another account on this cloud. Sign in with that account. / Not linked: this account already has other devices on this cloud. Ask your cloud admin. | b2a |
| | `LINK_STORE_FAILED` (`store`), `LINK_TIMEOUT` | Could not link: the cloud could not save it. Try again. / Could not link: the server did not answer in time. | b2a |
| | `grace_account_line(day)` | Your devices need an account on this cloud from 13 Jan 2027. | b2a |
| | `SESSION_ENDED_SYNC`, `SIGN_IN_AGAIN` | Your sign-in has ended. Changes wait on this device until you sign in again. / Sign in again | b2a |
| | `OPEN_CLOUD_ADMIN` | Open cloud admin | b2b |
| | `DELETE_MY_ACCOUNT`, `SIGN_IN_AND_DELETE` | Delete my account / Sign in and delete | b2b |
| | `delete_account_confirm(name, rooms, bytes)` | 15.6's sentence (rooms 0: the short form) | b2b |
| | `type_to_confirm(name)` | Type marc to confirm | b2b |
| | `ACCOUNT_DELETED`, `DELETE_OTHER_ACCOUNT`, `delete_not_fresh(provider)`, `delete_unreachable(provider)`, `DELETE_INCOMPLETE`, `DELETE_FAILED` | the outcomes of 15.6 | b2b |
| `cloud_access_text` (new: the words of a cloud refusing a device) | `LOGIN_REQUIRED_WORD`, `ACCOUNT_DISABLED_WORD`, `SIGN_IN_AGAIN_WORD`, `NEEDS_NEWER_WORD` | Login required / Account disabled / Sign in again / Needs a newer Curvyo | b2a |
| | `login_required_browser(room)`, `login_required_desktop(room, cloud)` | the `login-required` lines of 15.4 (`room` `None` = the group); the desktop group line carries the way out ("Add a browser at cloud.lan as a device and choose Link to my account there.") | b2a |
| | `account_disabled(room)` | the `account-disabled` lines | b2a |
| | `NEEDS_NEWER_CURVYO` | This cloud requires a newer Curvyo. Update this app. Your work stays on this device. | b2a |
| | `grace_devices_line(day, cloud)` | Your devices need an account on this cloud from 13 Jan 2027. Link them in the web app at cloud.lan. | b2a |
| | `REQUIRES_LOGIN_TO_ADD`, `REQUIRES_LOGIN_REASON` | This cloud requires a login to add rooms. Link your devices in the web app at cloud.lan. Your work stays on this device. / This cloud requires a login. | b2a |
| `cloud_admin_text` (new: the words of the admin page) | headings and labels | Curvyo cloud admin, Back to Curvyo, Accounts, Find account, Sign-in requests, Login and quotas, Providers and admins, column names of 15.8 to 15.10, Login required, Grace period, Grace period ends / ended, Create accounts at first sign-in, Room quota, Total quota, Disable, Enable, Delete, Allow, Allowed | b2b |
| | `accounts_tooltip(n)`, `disable_confirm(name, rooms)`, `delete_confirm(name, rooms, bytes)`, `type_to_delete(name)`, `room_short(id)`, `also_used_by(names, more, anonymous)`, `more_rooms(n, bytes)` | 15.8 | b2b |
| | `require_login_confirm(unlinked, total)`, `grace_tooltip(n)`, `login_tooltip(setting, day)` | 15.10 | b2b |
| | `ADMIN_FRESH_SIGN_IN`, `ADMIN_RIGHTS_ENDED`, `NO_REFUSED_SIGN_INS`, `ACCOUNT_LIMIT_REASON`, `PROVIDERS_TOOLTIP` | 15.7, 15.9, 15.10 | b2b |
| | refusals | Enter a size in GB. / Must be at least 0.001 GB. / Enter a date as 2027-01-13. / Must be today or later. / Configure an OpenID provider first. / Sign-in needs an https public_url. / Could not disable marc: the server did not answer in time. | b2b |
| reused | `devices_text::NOT_CONNECTED`, 7.5's deleted texts, 14.8's sign-in texts | | |

**Dropped** from the earlier draft of these notes (they existed only for the other reading of Frage
n3zg): `link_stops_devices(names, more)`, `login_required_unlinked_room(room, admins)`,
`login_required_no_desktop_sign_in(room, cloud)`, `desktop_cannot_sign_in(reading)`, `LINK_REFUSED`
(the combined `linked` text; the answer now says which). **Changed text, same name:**
`login_required_desktop` (now carries the way out), `REQUIRES_LOGIN_TO_ADD` (no "the desktop app
cannot sign in"), `require_login_confirm` (no desktop sentence). **New:** `LINK_STORE_FAILED`.

Server, `curvyo-sync-server` `admin_text` (and the start lines): **b2a** `accounts_table` (STATE
column), `rooms_table` (ACCOUNT), `login_required_now(unlinked, total, end, days)`,
`LOGIN_OPTIONAL_AGAIN`, `grace_days_now(days)`, `grace_end_now(day)`, `GRACE_END_NOT_REQUIRED`,
`GRACE_END_PAST`, `disabled_text(name, id, rooms)`, `ALREADY_DISABLED`, `enabled_text(name, id)`,
`NOT_DISABLED`, `no_account(arg)`, `ambiguous_account(arg, n)`, `impact_table(rooms)`,
`login_required_start_line(end, ended)`; **b2b** `accounts_table` (ROOMS, SIZE, QUOTA),
`delete_account_dry_run(name, id, rooms, bytes)`, `account_deleted_text(name, id, rooms, bytes)`,
`ACCOUNT_CONFIRM_MISMATCH`, `quota_now(name, quota)`, `allowed_text(ref, name, provider)`,
`no_refused_ref(ref)`, `ALLOW_DISABLED`, `ALLOW_FULL`.

**One-line meaning of each new operation:**
- **Link to my account** (b2a): tells this cloud that this device group, and every room its admin
  devices hold, belongs to the signed-in account; from then on the devices of that group act for the
  account without signing in; nothing about content, names or keys changes.
- **Login required** (on; b2a by command, b2b in the view): from now on only a signed-in account, and
  the devices linked to it, create a room, and a room that belongs to no account is refused after the
  grace period; nothing is deleted. (Off: today's rule.)
- **Grace period ends** (b2a): the day until which rooms without an account keep syncing.
- **Create accounts at first sign-in** (b2b): whether a person who passes the provider's filters gets
  an account by signing in.
- **Quota** (per account, room, total; b2b): the most bytes the cloud stores for it; nothing stored is
  dropped when it is lowered.
- **Disable** (b2a command, b2b view): ends the account's sessions and closes its rooms for everyone,
  devices of its linked group included, keeping all data; Enable undoes it.
- **Delete** (admin; b2b): deletes the account, its rooms and its key backups from the server; every
  device keeps its copies.
- **Delete my account** (b2b): the same for the signed-in person's own account, after a fresh sign-in.
- **Allow** (b2b): creates an account for a person whose sign-in was refused, so their next sign-in
  works.
- **Sign in again** (b2a): signs this browser in to this cloud again so waiting changes sync.
- **`admin disable`, `enable`, `settings set login required`, `grace_days`, `grace_end`** (b2a) and
  **`delete-account`, `quota`, `allow`** (b2b): the operator's forms of the acts above.

### 15.13 Keyboard, focus, screen reader; components

| Control | Keys | Name, role, announcement | PR |
|---|---|---|---|
| Link to my account | Enter or Space opens the confirm | confirm `role="group"` named by its first sentence; Cancel focused; after Link, focus on Sign out; refusal assertive once | b2a |
| Sign in again | Enter or Space | button "Sign in again"; its `AlertLine` assertive once per session | b2a |
| State words, access lines, grace line | not stops | state words in the pill name and rows; `AlertLine` assertive once, grace line polite once, not again on a tab switch | b2a |
| Delete my account | Enter or Space opens the typed confirm; focus in the field; Enter acts only when it matches; Escape closes, focus back on the button | field labelled "Type marc to confirm"; the action's disabled reason as `aria-description` | b2b |
| Open cloud admin | Enter | link; its accessible name says "opens in a new tab" | b2b |
| Admin view | Tab order: Back to Curvyo, Accounts (filter, table), Sign-in requests, Login and quotas, Providers and admins; F6 is not used (one page, no panes) | landmark `main` named "Curvyo cloud admin"; each section `h2`; on load focus on the `h1` (`tabindex="-1"`) | b2b |
| Account row | Tab reaches the name's disclosure button; Enter or Space opens the details, focus on Quota; Escape closes them, focus back | the button named "marc, details", `aria-expanded`, `aria-controls` the details | b2b |
| Disable / Delete confirm | as Inline confirm (Cancel focused) / typed variant (field focused); Escape closes, focus on the button | the room table is a `table` with a caption "Rooms of marc", read before the buttons | b2b |
| Allow | Enter or Space; focus stays on the cell ("Allowed") | button "Allow marc, reference K7QD" | b2b |
| Login required | Enter or Space; on opens the confirm (Cancel focused); off acts at once | toggle `aria-pressed`; the tooltip text as `aria-description` | b2b |

Hit targets 28px (36 coarse); nothing colour-only ("Disabled" is a word); `LoaderCircle` static
under reduced motion; the admin view works at 800 x 600 (tables scroll inside their frame) and in
both themes with the app's tokens; the Share tab additions fit the 244px panel (buttons sized to
their labels, rows wrap).

Reused: Account block (14.9), `Button` (outline, destructive, Busy look), the Inline confirm
(destructive and start variants), `AlertLine`, the status line, the Toggle button, number and text
fields, the search field, Text link, the 7.5 deleted alert, the greyed button with a reason, the
unsaved-changes check, `Tooltip`. New, **b2a**: **`LinkRow`**, **`AccessAlert`** (one per room kind,
15.4), the grace line. New, **b2b**: the **typed-name variant** of the Inline confirm (15.8),
**`DeleteAccountForm`**, the **`AdminView`** with **`AccountsTable`**, **`RoomImpactTable`** (used by
Disable and Delete), **`SignInRequests`**, **`LoginSettings`**, **`ProvidersAdmins`**. No new token.
Icons **(Proposal)**: `Link2` (b2a), `ShieldCheck`, `UserX`, `UserCheck`, `UserPlus` (b2b). Into
`docs/design-system.md` when built: **b2a** rows "Link to my account (b2)" and "Cloud access states
(b2)" (the state words join the `0096` 5.1 table); **b2b** rows "Delete my account (b2)", "Cloud admin
view (b2)", and the typed-name variant in "Inline confirm".

### 15.14 Review checklist (b2)

**b2a.** Login off and optional with no account anywhere: `0096` pairing and sync unchanged
(criterion 28), no new control on desktop or browser. Browser: Link as admin and as member (greyed),
the confirm, `done`, `linked-room`, `linked-account` and `store` (each its own text, the sync keeps
running, no state word), the cascade silent on another maker's workspace, "Linked" and its tooltip,
the Link row gone once the group is the account's. Operator switches `required`: devices during the
grace (grace line on a desktop and a signed-out browser, none on a signed-in browser or a linked
group, the 7-day alert), after the grace (a desktop whose group is not linked: state, alert, way out
by pairing a browser and Link; a desktop whose group is linked: **nothing changes**), the refused
create controls (first refusal, then greyed; Join with a device code and Add a device on an existing
group stay enabled), the grace line and the state leaving at the next connection after the link,
`grace_end` moved. Session ended while syncing: linked group keeps syncing and only Link, Delete
my account and the admin view are greyed with "Your sign-in has ended."; unlinked group after the grace pauses, edits
continue, changes wait, Sign in again with one and two providers, the waiting changes go after the
return. Disable and enable by command: own devices, a linked desktop ("Account disabled" within a
minute), another maker's shared workspace ("closed on this cloud"), Enable brings them back without
a press. A protocol 3 app on a required cloud (its own text), a current app getting
`Refused{protocol}`. Operator commands of 15.11 marked b2a. Keyboard-only run of every flow,
announcements once, 244px panel, coarse targets, both themes.

**b2b.** Admin view: no trace for a non-admin and a signed-out visitor (`/#admin` becomes `/`, no
chunk request, the editor starts), the 12-hour view and its return to `#admin`, no editor or sync
connection in the admin tab, 10,000 accounts (filter, scroll), room table with more than 10 rooms,
Allow (each reason), quotas and their refusals, providers and admins read only, the Login required
toggle (counts with and without unlinked rooms, grace 0 and 30, the grace row and a changed end, off
only by the command). Admin delete and self-delete: typed names (match, near miss, spaces, two
accounts of one name), fresh sign-in outcomes, the deleted alerts on the other devices, local copies
untouched. Operator commands of 15.11 marked b2b including the dry run of delete-account. 800 x
600, both themes.

### 15.15 Cannot be designed as written (for the architect and the product owner)

1. **Closed by Frage n3zg: A (2026-12-14).** Plan B2.1's "every room connection needs a ticket" and
   criterion 42's "syncing pauses" are read through 15.0: a device of a linked group is owned by
   its account, so it neither stops nor pauses. Criterion 42 becomes (product owner): "the open
   workspaces keep working locally; an action that needs the login (link, delete the account, the
   admin view) asks to sign in; syncing pauses with 'Sign in again' only when the relay refuses
   `login-required`, for a browser whose group is not linked, after the grace". The specification carries it.
2. **Criterion 41's text in an old app.** An app before protocol 4 shows its own words for
   `Refused{protocol}`; the PO's rewording already says so. Architect: `Refused{protocol}` also
   means a malformed frame, so a current app reads every `protocol` refusal as "needs a newer
   Curvyo"; acceptable only if a current app's own frames are never malformed by design. Also:
   an app of slice a or b1 (protocol 4 without `Ticket`) meets the new refusals and `LinkDone` and
   `Grace` as unknown bytes; no release was cut, so possibly nothing to do.
3. **Closed by the architect (2026-12-14):** `linked` is not a refusal but the non-fatal `LinkDone`
   answer with the words `linked-room` and `linked-account` (and `store`); 15.2 gives each its text.
4. **Routes, closed by the architect, and what 15.2 and 15.6 need from them.** `GET /api/me` returns
   `admin` as `active|renew|none`. `GET /api/account` returns the account's rooms, bytes and **its
   linked device group (room id)**. The Link row, the word "Linked" and the criterion 30 tooltip
   need only that linked-group field, and they are b2a; if `GET /api/account` is built in b2b, b2a
   needs the field through `/api/me` instead (lead to decide). The rooms and bytes are b2b (15.6).
   The deletion outcomes (`deleted`, `other-account`, `not-fresh`, `unreachable`, `incomplete`,
   `failed`) come in `#delete=<outcome>`. The admin's return goes to `#admin` by the app's own
   `sessionStorage` intent (15.7), so no `return` field exists.
5. **Closed by the architect:** the grace end reaches a device in a `Grace` frame, sent to a
   connection without an owner while the grace runs. Open point for the architect: a device that is
   linked later learns it only at its next connection (15.3); the relay may close an owned-by-now
   connection once after a `Link` so the line leaves at once; otherwise the 10 minute asking of 15.3
   covers it.
6. **A desktop that has no device group on a required cloud.** Creating the group room is a room
   creation, which needs an owner; so that desktop cannot start its own group. Pairing needs no login
   (architect, 2026-12-14), so it joins a browser's group with a device code (15.3, the way out).
   Said in the guide (B2.7), not on screen. If the customer wants a desktop-only maker to start a
   group on a required cloud before b3, that is a new question; it is not asked here.
7. **Closed by the architect:** the settings are `grace_days` and `grace_end` (15.10, 15.11).
8. **"Sync block"** (criterion 30) and **"Settings"** (criterion 36): neither exists (11.5, 14.10 item
   1); the sentence is the Link confirm's and the "Linked" tooltip; self-deletion is in the Account
   block (product owner, wording).
9. **Criterion 29's "how many device groups"**: the server cannot tell a device group's room from a
   workspace's; the confirm counts rooms only (the PO's rewording and the architect, 2026-12-14).
10. **Closed by the architect:** turning login off from the admin view does not exist; the view
    switches only `optional` and `required`.
11. **Disable and a running machine job** (ADR m3wr decision 7): no machine rooms exist before slice
    d; the disable sentence gains "A machine job that is running completes." in d.
12. **A room created before linking, that only desktop devices administer.** `Link{room}` needs a
    ticket, which a desktop has not. Such a room keeps syncing (its members are owned through the
    group) but stays "without an account" in the counts of 15.10 and `admin rooms` until a browser of
    the group that is an admin of it links it, or b3 gives the desktop a ticket. Architect to confirm
    this is the intended outcome; nothing on screen depends on it.
13. **The state of a linked desktop after a disable** is delivered by the identity rule of the ADR
    zway note within a minute (the `account-disabled` row of 15.4); the browser of the same account
    shows the same word. Said here because the text "the account your devices belong to" is true only
    because of that rule.

### 15.16 Open UX questions (each with a default)

**Decided since the first draft:** Frage n3zg (CLOUD-DESKTOP-LOGIN): A (2026-12-14); the admin view at
`/#admin` (formerly CLOUD-ADMIN-PLACE) and its switch to `optional` and `required` only (formerly
CLOUD-ADMIN-OFF), by the architect. The proposed customer question is withdrawn: no question is open
for the customer.

- **CLOUD-LINK-CONFIRM:** Link asks with the start-variant confirm carrying criterion 30's sentence
  (15.2) / one press with the sentence as a standing line. Default: the confirm, because the app has
  no Unlink. (b2a)
- **CLOUD-GRACE-ALERT:** the grace line turns into an `AlertLine` 7 days before the end (15.4) / it
  stays a status line. Default: the alert. (b2a)
- **CLOUD-RETRY:** a device refused `login-required` asks again at start, on focus and every 10
  minutes (15.3) / only at start and on focus. Default: every 10 minutes too, so an Enable or a link
  elsewhere is found. (b2a)
- **CLOUD-SIGNIN-AGAIN-PROVIDER:** Sign in again goes straight to the last provider (15.5) / it moves
  the focus to the Account block. Default: straight, one press. (b2a)
- **CLOUD-ADMIN-TAB:** the tab at `/#admin` does not start the editor or any sync connection (15.7) /
  it starts the editor behind the admin view. Default: it does not. (b2b)
- **CLOUD-ROOMS-CAP:** the room table lists the 10 largest rooms and a summary row (15.8) / every
  room. Default: 10 and the summary. (b2b)

No question for the customer: every choice above is inside the accepted slice and reversible in one
PR.

## 16. b3: sign in from the desktop app

Authority: `specification.md` criteria 40, 26 (app sessions have the same limits), 43 (part); ADR
k68q decision 5 (the app start `/api/oidc/start?app=<port>&challenge=<S256>`, a one-time code of 60 s
redeemed with the verifier for a session of kind `app`, the bearer kept in the credential store and
sent only in `Authorization: Bearer`), decision 7 (the bearer in place of `Origin`), its b1 note
(`sessions.json` `kind`, at most 100 live sessions per account); ADR 7xv5 exception X1 (the loopback
listener); Frage n3zg A; `plan.md` B3.1 to B3.3. House rules of the head of these notes, of 14 and
of 15. Texts: `curvyo-ui-core::account_text` (the Account block, the session list, the loopback page)
and `cloud_access_text` (three changed desktop lines, 16.6); every name in 16.8. **(Proposal)** marks
a reversible choice of these notes.

**What b3 is for.** Frage n3zg A stands: a desktop of a linked device group needs no sign-in, and
nothing on its screen changes. A desktop signs in for three things: (1) **Link to my account** from the
desktop, which is also the way out of "Login required" for a desktop-only group and the way a desktop
starts its group on a required cloud (15.15 items 6 and 12 close); (2) **Sessions**: seeing and ending
the account's sessions, in the browser and on the desktop alike; (3) **Sign in again** for a desktop
whose group is not linked. Signing in stays optional: nothing on the desktop waits for it, and nothing
says that a linked desktop does not need it.

**Superseded by this section:** 14.6; the "Desktop app" row of 15.1; 15.3's "the desktop cannot sign
in ... no dead control" and its "way out" through a browser; "Desktop: none (b3)" in 15.6; the texts
`login_required_desktop`, `grace_devices_line`, `requires_login_to_add` (16.6). Everything else of 14
and 15 holds on the desktop as written for the browser unless this section says otherwise.

### 16.1 Where the desktop shows the Account block

| Where | b3 shows |
|---|---|
| Desktop, Share tab: the Server row holds a stored cloud address (not refused by T1), the cloud's `/.well-known/curvyo-cloud` answers effective `login` `optional` or `required`, and its `/api/me` answered | the **Account block** of 14.1 in the browser's slot: directly under the Server row (the finder of 6.1 or the field), above Name shown to others. The Server row names the cloud, the block says who you are on it. Same section look, gap and rule |
| Desktop, effective `login` `off`; no address; a plain address; the well-known or `/api/me` not answering in 5 s | nothing: no block, no heading, no greyed button (14.1: a block that cannot name the providers is not drawn). The next check asks again |
| Desktop whose device group is on another address than the Server row | the block is the Server row's cloud's only; nothing for the other address **(Proposal)** |
| Browser on the cloud's origin | b1 and b2 as built, plus **Sessions** (16.5) |

**When the desktop asks.** The host reads the well-known and `/api/me` (with the bearer when it keeps
one for this cloud) when the Share tab is shown, when the window gets the focus back and after the
Server row changed; never at app start before the Share tab is shown, never on a timer, never for a
plain address (ADR 7xv5; `http` only to loopback, as everywhere). The host makes every request and
hands the webview the answers: the bearer never enters the webview, a log or an error text
(criterion 40).

**One session per cloud.** The host keeps one app session per cloud, named by its `public_url`
origin. Changing the Server row to another cloud keeps the first cloud's session; the block shows it
again when the row returns **(Proposal)**. A session of one cloud is never sent to another origin.

### 16.2 How a desktop sign-in runs (criterion 40)

1. **Press** "Sign in with Keycloak" (Enter or Space). Its tooltip's second line on the desktop is
   "Opens Keycloak's sign-in in your browser." (`sign_in_app_tooltip`, in place of b1's "in this
   tab"). No unsaved-changes check: nothing leaves. The host first asks `/api/me` again (5 s); no
   answer: `AlertLine` "Not connected. Try again when connected." under the button, no browser opens.
2. **The host** listens on `127.0.0.1`, a free port, for one request (X1), and opens the system
   browser at the cloud's start address (`open::that_detached`, as the licence links of the library
   do). The block shows the **waiting** state (16.3).
3. **In the browser**: the provider's own page; then the cloud sends the browser to the loopback
   address, and the browser shows the page of 16.4.
4. **The host** reads the request, redeems the code with its verifier (at most 10 s), stores the
   bearer, then answers the browser with the page of 16.4, and asks for the window: `unminimize`,
   `set_focus`; where the desktop refuses to hand over the focus (Wayland, focus-stealing prevention)
   the taskbar entry asks for attention (`request_user_attention`, informational) **(Proposal,
   16.12 CLOUD-APP-FOCUS)**.
5. **In the app**: the signed-in state; if the Share tab is shown, the focus goes to the Account
   heading; the hidden status "Signed in as Marc." once (b1's `signed_in_status`, through the
   panel's `AccountStatus`). The selected tab never changes: the person started from the Share tab,
   and a sign-in that finishes while another tab is shown is found there.

### 16.3 States on the desktop and their texts

| State | The block shows | Announced |
|---|---|---|
| Signed out | as 14.3: heading **Account**, one outline button per provider | nothing |
| **Waiting for the browser** | the pressed button keeps the Busy look (`LoaderCircle`, label and width kept, `aria-busy`), the other provider buttons `aria-disabled`; under the pressed button one row: a 12px muted status line **"Signing in with Keycloak in your browser..."** and **Cancel** (outline, `X`, sized to its label, at the right; the row wraps in 244px). The focus moves to Cancel, the one live control. Escape anywhere in the block acts as Cancel | the line, polite once |
| **No browser could be opened** (`open` failed) | in place of the status line an `AlertLine` **"Could not open a browser. Open this address in a browser on this computer:"**, under it the start address read-only (mono 12px, cut in the middle, the full address in the tooltip, named "Sign-in address") with the **Copy address** icon button of 5.1 (`Copy`, `Check` for 2 s, hidden "Copied"), then Cancel. The address holds the port, the challenge and the state, no secret (the verifier stays in the host); "on this computer" because the browser must reach `127.0.0.1`. The host keeps listening. Focus on Copy address **(Proposal, 16.12 CLOUD-BROWSER-ADDRESS)** | assertive once |
| The browser tab was closed, or the person stopped at the provider | the app cannot know: it keeps waiting until Cancel or the end of the wait. No guess, no second line | nothing |
| **The wait ended** (10 minutes, the life of the server's sign-in transaction, ADR k68q decision 8 item 2) | the listener closes; `AlertLine` under the button: "Sign-in did not complete. Try again." (b1's text) | assertive once |
| **Cancel** | the listener closes; the signed-out state, no line, focus on the pressed provider button. A browser that arrives later gets its own "cannot connect" page (nothing listens any more): accepted, nothing of ours can show there | nothing |
| **Signed in** | as 14.3 and 15.2: display name, provider line (" · Linked" when the group is linked), the Link row (16.6), Sign out and Sign out everywhere, then **Sessions** (16.5). Not on the desktop: " · Admin", Open cloud admin, Delete my account (16.7) | after a sign-in only: "Signed in as Marc." |
| **Refused, provider unreachable, throttled, did not complete** | 14.3's sentences under the pressed button, unchanged: "This cloud refused the sign-in. Ask your cloud admin and give the reference K7QD.", "Cannot reach Keycloak. Try again later.", "Too many sign-in attempts from this network. Try again in 4 minutes.", "Sign-in did not complete. Try again."; the outcome arrives in the loopback request (16.9 item 1). A code that cannot be redeemed (its 60 s passed, the cloud went away in between) is "did not complete". Focus on that provider button, which is the retry | assertive once |
| **Sign out**, **Sign out everywhere** | as 14.3: the host sends them with the bearer and, once answered, deletes the bearer; then "You are still signed in at Keycloak." (true: in the system browser). Refused or no answer: as 14.3, the signed-in state stays and the bearer is kept, so this device can still end its session when connected | as 14.3 |
| **The session ended** (idle 7 days, absolute 30 days, ended in Sessions elsewhere, Sign out everywhere elsewhere, the account disabled) | found at the next `/api` request or ticket request (401): the host deletes the bearer; above the buttons "Your sign-in has ended." (14.3) until the next sign-in. The desktop's flag is the deleted record, no storage of its own. A group whose account was deleted: 15.4's alert alone, no line here (the b2b rule) | polite once |

Each outcome line stays until the next press of a provider button, as in the browser. No notice after
a success; the signed-in block is the result.

### 16.4 The page on 127.0.0.1

One HTML document served by the host: `lang="en"`, `<title>Curvyo</title>`, one paragraph, no script,
no image, no link, nothing fetched; inline style only (the system font at 16px, one centred column
of at most 480px, light and dark by `prefers-color-scheme` with the panel grounds of both themes as
literal colours). Headers: `Content-Type: text/html; charset=utf-8`, `Cache-Control: no-store`,
`Referrer-Policy: no-referrer`, `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'`.
The host answers only after the redeem settled, so the page never claims a sign-in the app does not
hold.

| Outcome | The paragraph |
|---|---|
| signed in | **"Signed in to cloud.lan. You can close this tab."** (the cloud in its shown form, 2.1) |
| any other | the sentence the app shows under the button, then " You can close this tab.": "This cloud refused the sign-in. Ask your cloud admin and give the reference K7QD. You can close this tab." / "Cannot reach Keycloak. Try again later. You can close this tab." / "Sign-in did not complete. Try again. You can close this tab." |
| a request that is not this sign-in's (another path, no or a wrong `state`) | no page; the connection is closed and the host keeps waiting (16.9 item 1) |

"You can close this tab." is the page's one operating sentence **(Proposal, 16.12
CLOUD-LOOPBACK-PAGE)**: the browser is not ours, the page has nothing else, and without it a person
waits for something more to load. No "Back to Curvyo" button: a web page cannot raise an app
window; the host does that (16.2 step 4).

### 16.5 Sessions (browser and desktop)

**Where**: the Account block, signed in, under the Sign out row and its outcome line, above Delete
my account (browser). A **disclosure row** (`docs/ui-elements.md` §17): chevron 12px, label
"Sessions" 14px, `aria-expanded`, `aria-controls` the list; closed each time the block mounts
**(Proposal, 16.12 CLOUD-SESSIONS-FOLDED)**. Opening it reads the list (16.9 item 4); while it is
open the list is read again when the window gets the focus. The muted count at the right ("3") and
the count in the row's name appear after the first opening, not before: the list is not read
at mount, so the many who never look cost no request (UX review of b3, 2026-12-15). The
rows appear when the answer is in (no spinner below 500 ms; after that `LoaderCircle` in the chevron
slot); no answer: `AlertLine` "Not connected. Try again when connected." under the row.

**Row** (40px, 44 coarse; the look of a My devices device row without details and fingerprint):

- glyph `Globe` (kind `browser`) or `Monitor` (kind `app`), 16px, as My devices;
- line 1, 14px: **"Browser"** or **"Desktop app"**; the session of the device that shows the list
  adds the muted "this device" (`membership_text::THIS_DEVICE`, the My devices word);
- line 2, 12px muted: **"Signed in 13 Dec 2026 · last used today"** ("today", "yesterday", else the
  day; the hour the server keeps is not shown); this device's row: "Signed in 13 Dec 2026" only.
  Days in the local time zone (the caller passes its offset, 16.9 item 9);
- action slot 28px: plain icon button `LogOut` (24px, 36 coarse), tooltip "Sign out", accessible
  name "Sign out the desktop app signed in 13 Dec 2026". **Absent on this device's row**: Sign out
  above is that act, and one act gets one control.

Nothing else: the server keeps no device name, address or browser name (criterion 38), so two
desktops read alike except for their days; this is honest, not a gap to fill. No "Admin" on a row.

**Order**: this device first; then by last use, newest first; equal last use by sign-in day, newest
first. **Long lists** (the server keeps at most 100 per account): the first 10 rows, then the text
link **"Show all"** (§4), which puts the rest in place; the focus goes to the 11th row's button. No
inner scroll frame **(Proposal, 16.12 CLOUD-SESSIONS-CAP)**. **Only this device**: its one row, the
count "1"; there is no empty list while signed in.

**Sign out a session**: one press, no confirm, no arm **(Proposal, 16.12 CLOUD-REVOKE-ONE-PRESS)**:
it ends a sign-in, deletes nothing, and the other device signs in again; it weighs what Sign out
weighs, which is one press too. The pressed button takes the Busy look; done: the row leaves, the
count follows, the focus goes to the next row's button, else the previous one, else the disclosure
row; no notice. A session that had already ended counts as done. Refused: `AlertLine` under the
list, "Not connected. Try again when connected." or "Could not sign out. Try again." (b1's texts).
The other device learns it at its next request: "Your sign-in has ended." (14.3 in a browser, 16.3
on a desktop); its sync goes on when its group is linked (15.0, 15.5).

**Sign out and Sign out everywhere** stay above the disclosure, unchanged. Sign out everywhere ends
every row, this device's too.

### 16.6 Link and "Login required" from the desktop

**Link to my account** on the desktop: the Link row of 15.2 under the same conditions (signed in; the
desktop is a device of a device group on this cloud; that group's room is not the account's linked
group), greyed with "Only an admin device can link My devices." for a member that is not an admin.
Confirm sentence, busy, `LinkDone` outcomes, focus: 15.2 unchanged. The host fetches a ticket with
the bearer and sends `Link` on the group room, then on every room where this desktop is an admin;
so a room only desktops administer gets its account too (15.15 item 12).

**A signed-in desktop presents a ticket on every connection**, as a signed-in browser does (16.9
item 8): signing in alone readmits a desktop refused `login-required` and lets it create rooms;
Link makes that last beyond the session. Right after a sign-in the host dials every room refused
`login-required` again at once, without waiting for 15.3's ten-minute ask.

**Changed desktop texts** (`cloud_access_text`; the way out is now on the desktop itself):

| Where | Was (b2a) | b3 |
|---|---|---|
| My devices `AlertLine`, group not linked, grace ended | "This cloud requires a login. Add a browser at cloud.lan as a device and choose Link to my account there. Your work stays on this device." | **"This cloud requires a login. Sign in to this cloud and choose Link to my account. Your work stays on this device."** |
| My devices grace line | "Your devices need an account on this cloud from 13 Jan 2027. Link them in the web app at cloud.lan." | **"Your devices need an account on this cloud from 13 Jan 2027. Sign in and choose Link to my account."** |
| first refused room creation | "This cloud requires a login to add rooms. Link your devices in the web app at cloud.lan. Your work stays on this device." | **"This cloud requires a login to add rooms. Sign in to this cloud. Your work stays on this device."** |
| workspace line, greyed reason "This cloud requires a login." | unchanged | unchanged |

They name no place in the tab ("above", "under Account"): the Account block is in the same tab, and
its buttons are named "Sign in with ...".

**The way back in, in clicks** (a desktop-only group on a required cloud after the grace; My
devices shows "Login required" and the first line of the table above):

1. Share tab (where the alert is; the Account block stands above My devices).
2. **Sign in with Keycloak**: the browser opens.
3. In the browser: sign in at Keycloak; the page says "Signed in to cloud.lan. You can close this tab."
4. In Curvyo: the block shows the person; the host dials again with a ticket; "Login required" and
   the alert leave without a press or a notice; the **Link to my account** row is in the block.
5. **Link to my account**, then **Link** in the confirm: the provider line reads "Keycloak · Linked";
   the group belongs to the account for good, with or without a session.

Three presses in Curvyo plus the provider's form; the desktop syncs from step 4.

**Signing out on a desktop whose group is not linked** returns it to "Login required" and the first
line of the table above, with no confirm and no extra sentence **(Proposal)**; a linked group
is not affected (it needs no session). When this happens is not settled: the UX passes saw it 0.4 s and
1.6 s after Sign out, the fourth pass saw the open connection stay for the 15 s watched (a ticketed
connection keeps its account until it closes, section 15 and the debt list); at the latest it is the
next connection. The sign-out itself announces only "You are still signed in at
Keycloak.", never "Your sign-in has ended." (that line is for a session that ended elsewhere). When
the cloud refused the pairing of a desktop with no group, the one alert is the add-rooms line of the
table: the group line "choose Link to my account" has nothing to link yet and is not drawn.

**A desktop with no device group on a required cloud** (15.15 item 6): sign in, then Add a device or
the switch Sync to my devices; the new room is created with the ticket and linked to the account at
once (criterion 29). No browser needed.

**Sign in again** (15.5) now applies to the desktop as well: a desktop whose group is not linked,
admitted by its ticket after the grace, whose session ends, is refused `login-required`: the state
word "Sign in again", in My devices "Your sign-in has ended. Changes wait on this device until you
sign in again." with **Sign in again**, which runs 16.2 with the last provider (its id kept by the
host beside the session record, not a secret; with none known, the focus goes to the Account
heading). The desktop's `Who` becomes `SessionEnded` in that case, as the browser's.

**A linked desktop**: nothing new unless the person opens the Share tab, where the block offers the
sign-in like any optional one.

### 16.7 Delete my account and Open cloud admin on the desktop

- **Open cloud admin: not on the desktop.** Recommendation **(architect to confirm, 16.9 item 5)**:
  a session of kind `app` never holds admin rights (`admin_until` stays `null` at its sign-in). Its
  bearer lives in the credential store for up to 30 days, admin functions want a sign-in younger than
  12 hours, and the admin view is a web page that the desktop does not have. So the desktop's
  provider line never says " · Admin" (it states what this sign-in holds, 14.3) and the link is
  absent; an admin opens the cloud in a browser. Nothing on the desktop says so.
- **Delete my account: not on the desktop in b3** **(Proposal; product owner and architect to
  confirm, 16.9 item 6)**: criterion 36's fresh sign-in is a browser flow with its own outcomes
  (15.6); on the desktop it would need a second intent of the app start and six more outcomes over
  the loopback. The web app at the cloud's address offers it, and criterion 36 does not name the
  desktop.
- Sessions, Sign out, Sign out everywhere and Link exist on the desktop.

### 16.8 Text names

App, `curvyo-ui-core` (provider, cloud and days passed in; days formatted there):

| Module | Name | Text | Where |
|---|---|---|---|
| `account_text` | `sign_in_app_tooltip(provider)` | Opens Keycloak's sign-in in your browser. | desktop provider button, second tooltip line |
| | `waiting_text(provider)` | Signing in with Keycloak in your browser... | waiting row, status line |
| | `BROWSER_NOT_OPENED` | Could not open a browser. Open this address in a browser on this computer: | `AlertLine` when `open` failed |
| | `SIGN_IN_ADDRESS` | Sign-in address | accessible name of the shown start address |
| | `LOOPBACK_TITLE` | Curvyo | the loopback page's title |
| | `loopback_signed_in(cloud)` | Signed in to cloud.lan. You can close this tab. | the loopback page |
| | `loopback_outcome(sentence)` | <the app's outcome sentence> You can close this tab. | the loopback page |
| | `SESSIONS` | Sessions | disclosure row |
| | `SESSION_BROWSER`, `SESSION_APP` | Browser / Desktop app | row, line 1 |
| | `session_line(created, last_use, now, offset, own)` | Signed in 13 Dec 2026 · last used today (yesterday / 14 Dec 2026); own: Signed in 13 Dec 2026 | row, line 2 |
| | `session_name(kind, created, last_use, now, offset, own)` | Desktop app, this device, signed in 13 Dec 2026 / Browser, signed in 13 Dec 2026, last used today | the row's accessible name |
| | `revoke_name(kind, created, offset)` | Sign out the desktop app signed in 13 Dec 2026 / Sign out the browser signed in ... | the row's icon button |
| | `SHOW_ALL` | Show all | text link after 10 rows |
| `cloud_access_text` | `login_required_desktop(room)` (`cloud` dropped) | group: This cloud requires a login. Sign in to this cloud and choose Link to my account. Your work stays on this device. / workspace: unchanged | My devices, Workspace block |
| | `grace_devices_line(end)` (`cloud` dropped) | Your devices need an account on this cloud from 13 Jan 2027. Sign in and choose Link to my account. | My devices |
| | `REQUIRES_LOGIN_TO_ADD` (was `requires_login_to_add(cloud)`) | This cloud requires a login to add rooms. Sign in to this cloud. Your work stays on this device. | under the refused control |
| reused | `CANCEL`, `SIGN_OUT` (row tooltip), `SIGN_OUT_FAILED`, `SIGN_IN_INCOMPLETE`, `SESSION_ENDED`, `SESSION_ENDED_SYNC`, `SIGN_IN_AGAIN`, `refused_text`, `cannot_reach_provider_text`, `throttled_text_for_wait`, `still_signed_in_text`, `signed_in_status`, `devices_text::NOT_CONNECTED`, `cloud_text::COPY_ADDRESS`, `COPIED`, `membership_text::THIS_DEVICE` | as in 14 and 15 | |

`loopback_outcome` takes the sentence from the same function the app uses, so the page and the
app never differ. No operator text changes in b3 except `admin accounts` SESSIONS, which now counts
app sessions too (no new column).

**One-line meaning of each new operation:**
- **Sign in with <provider>** (desktop): opens the provider's sign-in in the system browser and keeps
  a session of this cloud for this app in the system's key store; no device, workspace, key or
  setting changes.
- **Cancel** (waiting): stops waiting for the browser; nothing is kept.
- **Sessions**: lists the account's live sign-ins on this cloud, with their kind and days.
- **Sign out** (on a session row): ends that one sign-in on this cloud; its device is signed out at
  its next request.

### 16.9 Cannot be designed as written (for the architect and the product owner)

1. **Outcomes and strangers on the loopback.** ADR k68q decision 5 names only the success (the
   one-time code). The app needs the failures too. Suggested: the cloud always redirects an app
   sign-in to `http://127.0.0.1:<port>/?state=<app's>&` plus `code=<one-time>` or
   `outcome=refused|unreachable|throttled|incomplete&provider=<id>` and `ref=` or `wait=` (the words
   of b1's fragment); `state` is a random value the host puts into the start address and the cloud
   carries through, so the host answers only its own sign-in and ignores any other request (another
   path, a favicon, a page of another site aiming at the port). Architect to confirm.
2. **The used code in the browser's history.** The loopback address with the code stays in the
   history; the code is single use, already redeemed and dead after 60 s. A `303` to a clean
   address would need a second request, against "one request". Recommendation: accept it.
3. **No credential store** (a Linux desktop without a secret service: today the device keys fall back
   to a passphrase key file). **Decided 2026-12-15** (ADR k68q note of that day, criterion 40 c): the
   sign-in is refused before the browser opens, the session is never kept in memory only or in the key
   file. `AlertLine` under the button, assertive once: "This computer has no key store to keep a
   sign-in. Your devices can still be linked from a browser at cloud.lan." **(Proposal, lead)**; the
   button stays enabled, a press repeats the check.
4. **The session routes** are not named in B3.3. Needed: `GET /api/sessions` answering per live
   session of the account an opaque `id` (not the stored hash), `kind`, `created`, `last_use` and
   `current` (true for the asking session); `POST /api/sessions/revoke` with `{"id": ...}` under the
   CSRF rule of decision 7 (cookie with `Origin`, or the bearer), answering done also for an id that
   has already ended. Both 404 with login off, like every account route.
5. **Admin rights of an app session** (16.7): recommended never. **Decided** (implemented as recommended; ADR k68q note 2026-12-15).
6. **Delete my account on the desktop** (16.7): recommended absent in b3. **Decided** (implemented as
   recommended; ADR k68q note 2026-12-15).
7. **Which origin.** The desktop's Server row holds `wss://cloud.lan`; the account routes live at
   `public_url`. Suggested: the host takes `public_url` from the well-known answer and uses it for
   `/api` and the start address only when its host equals the Server row's host; otherwise no block
   (the 5.3 case: "This cloud's address is ..."). **Decided** (implemented as recommended; ADR k68q note
   2026-12-15).
8. **Tickets from the desktop.** The b2 note has a browser fetch a ticket before each socket while it
   holds a session, and a ticket wins over a named group. 16.6 needs the same for the desktop host,
   plus the immediate re-dial after a sign-in. **Decided** (implemented as recommended; ADR k68q note
   2026-12-15).
9. **Days on the session rows** in the local time zone (the webview passes its offset to Rust),
   unlike `day_text` (UTC, the grace day the operator typed). Proposal; "today" in UTC would be wrong
   for a person in UTC+1 after midnight.
10. **Criterion 40's "account page"** is the Account block (14.10 item 1); its "for the first time"
    describes every desktop sign-in, the first and the later ones run the same way.
11. **The guide** (criterion 43, part; B2.7 wrote "desktop sign-in arrives with b3" and "the operator
    moves `grace_end` to rescue a desktop-only group"): replace by the path of 16.6; `grace_end` stays
    the operator's tool, no longer the only rescue.

### 16.10 Keyboard, focus, screen reader; components

| Control | Keys | Name, role, announcement |
|---|---|---|
| Sign in with <provider> (desktop) | Enter or Space; the focus then moves to Cancel | as 14.9; tooltip label plus `sign_in_app_tooltip`; busy `aria-busy`, the others `aria-disabled` |
| Waiting row | Cancel: Enter or Space; Escape in the block cancels; the status line is not a stop | the line `role="status"`, polite once; not announced again on window focus or a tab switch |
| Start address and Copy address | the address is not a stop (read-only text, the full address in its tooltip and accessible name); Copy address Enter or Space | address named "Sign-in address"; Copy as 5.1 (name stays, hidden "Copied" for 2 s) |
| After the sign-in | focus on the Account heading (`tabindex="-1"`) when the Share tab is shown; otherwise nowhere | "Signed in as Marc." once through `AccountStatus` |
| After a refusal | focus on the provider button the line stands under | `AlertLine` assertive once |
| Sessions disclosure | Enter or Space toggles | button "Sessions", `aria-expanded`, `aria-controls`; the count is part of its name ("Sessions, 3") |
| Session rows | not a stop themselves (not selectable rows); each row's Sign out button is one Tab stop, as the action slots of My devices | `ul` named "Sessions"; each `li` named by `session_name`; the button by `revoke_name`, tooltip "Sign out"; after a revoke the focus moves (16.5), no announcement |
| Show all | Enter | text link "Show all"; the focus goes to the 11th row's button |

Hit targets 28px (36 coarse); the row button 24px grows to 36 coarse with its row. Nothing
colour-only. `LoaderCircle` static under reduced motion. Works at 800 x 600 and in the 244px panel:
the waiting row and the address row wrap, the address is cut in the middle, row lines cut with an
ellipsis. The loopback page is readable at 320px wide and at 200 % zoom, in both themes.

Reused: the Account block and its hook (14.9), `Button` (outline, Busy look), `AlertLine`, the
Copy address icon button of 5.1, the disclosure row (§17), the device row glyphs and "this device"
of My devices, the plain icon button (§5), the text link (§4), the Link row (15.2), the access alerts
and Sign in again (15.4, 15.5). New: the waiting row and the address row (inside the Account block,
no new component name needed), **`SessionList`**, the hook's app path (the host commands for start,
cancel, `/api/me`, sign out, sessions and revoke; the webview never sees the bearer), the loopback
page (host side). No new token, no new element in `docs/ui-elements.md`. Into
`docs/design-system.md` when built: a row "Account block on the desktop and Sessions (`yccg` b3)"
beside the b1 row.

### 16.11 Review checklist (b3)

Desktop: login off and no provider (no block, no `/api` request); optional and required (the block
under the Server row); a plain or unreachable address (no block). Sign-in with one and two providers:
waiting row, Cancel, Escape, the wait ending after 10 minutes, the browser tab closed (still
waiting), no browser available (the address, Copy, the sign-in finished by pasting it into a
browser), the window raised or asking for attention, focus on the heading, "Signed in as Marc."
once. Each outcome in the app and on the loopback page with the same sentence (refused with its
reference found in `admin identities`, provider down, throttled, a code redeemed after 60 s); a
stray request to the port (ignored). No token in the app's logs, the webview, the console or an
error text (the log-capture test of B3.2). Sign out and the still-signed-in line; sign out with the
cloud down (stays signed in); session ended elsewhere ("Your sign-in has ended.", the bearer gone
from the key store); app restart keeps the session; no key store (16.9 item 3). Link from the
desktop (`done`, both `linked` texts, a member greyed); the way back in of 16.6 in its five steps;
a desktop without a group creating its group on a required cloud; Sign in again on an unlinked
desktop; a linked desktop (nothing new on screen); the three changed texts. Sessions in the browser
and on the desktop: order, this device's row without a button, "today", "yesterday", a day, 11 and
100 sessions (Show all, focus), revoke one (focus moves, the other device's line), revoke an ended
one (done), revoke with the cloud down, Sign out everywhere empties every device. No " · Admin", no
Open cloud admin, no Delete my account on the desktop. Keyboard-only run; announcements once; 244px
panel; coarse targets; both themes; the loopback page in both themes.

### 16.12 Open UX questions (each with a default)

- **CLOUD-APP-FOCUS:** after a desktop sign-in the host raises the window or, where refused, asks for
  attention (16.2) / the app waits until the person returns. Default: raise or ask.
- **CLOUD-LOOPBACK-PAGE:** the loopback page ends with "You can close this tab." (16.4) / the outcome
  sentence alone. Default: with it.
- **CLOUD-BROWSER-ADDRESS:** when no browser opens, the start address with Copy address (16.3) / the
  alert alone. Default: the address; without it the person cannot finish at all.
- **CLOUD-SESSIONS-FOLDED:** Sessions is a closed disclosure row (16.5) / the list always open.
  Default: closed; the block stays short for the many who never look.
- **CLOUD-SESSIONS-CAP:** 10 rows, then Show all (16.5) / every row. Default: 10.
- **CLOUD-REVOKE-ONE-PRESS:** Sign out of a session row acts at once (16.5) / the Armed action of
  Sign out everywhere. Default: one press, as Sign out.
- **CLOUD-APP-ADMIN** (architect): app sessions never hold admin rights (16.7) / they do, with an
  Open cloud admin that opens the browser. Default: never.
- **CLOUD-DESKTOP-DELETE** (product owner, architect): no Delete my account on the desktop in b3
  (16.7) / the app start with a deletion intent. Default: none.

No question for the customer: every choice above is inside the accepted slice (criterion 40) and
reversible in one PR; Frage n3zg A is unchanged by it.

## 17. b4: Restore my devices

Authority: `specification.md` criteria 31, 32, 33 and "Words" (Unlock: "A login alone never unlocks");
Frage sw00 A (a login never unlocks; a fresh browser needs a passkey, a recovery code or pairing with
an online device); ADR zway decision 4 (recovery code: 128 bits, 26 Crockford characters, a recovery
identity that is an admin member of the group, one code per group, "New recovery code" removes the old
one, a stolen code is an admin device, removing "Recovery code" in My devices revokes it), decision 5
(backups under an account) and the note of 2026-12-14; the architect's **reconciliation of
2026-12-15** (R1 to R9, binding; it answers every item of 17.12); ADR 0040 decision 13 (passkey
backup record v1); `specs/0096-own-devices-sync` ux-notes 2, 4, 9.1 and amendments 14 and 15 (armed
actions, no confirm sentences in the Share tab), 0096 criterion 36; `plan.md` B4.1 to B4.5. House
rules of the head of these notes and of 14 to 16. Texts: new module
`curvyo-ui-core::recovery_code_text` (one responsibility: the words of the recovery code and of
restoring; not `recovery_text`, which is the File tab's autosave Recovery block of `0136`), additions
to `key_backup_text`, and for b4b the new module `curvyo-ui-core::start_over_text` (architect b4b
pass §5 B4b.5; `account_text` is 631 lines) and one changed text in `cloud_access_text`; every name in
17.11. b4b follows the architect's **b4b pass of 2026-12-16** (`adrs.md` note 2026-12-16): the
account's link moves to the new group, everything linked before is the old cloud space. **(Proposal)**
marks a reversible choice of these notes.

**Two PRs (lead, 2026-12-15).** Every subsection and row below is marked **b4a** or **b4b**; the
implementer of b4a builds only what is marked b4a.

| PR | What | Subsections |
|---|---|---|
| **b4a** | make, New and Remove a recovery code (browser and desktop); restore from a code in a fresh **browser**; passkey backup under the account (no visible change); the honest text with pairing | 17.1 to 17.6, 17.7 without Start over, 17.9, 17.10, the b4a rows of 17.11 to 17.15 |
| **b4b** | **Start over with an empty cloud space** and **Old cloud space**, as Frage bg64 A decided (2026-12-15); not built now | the Start over part of 17.7, 17.8, the b4b rows of 17.11 to 17.16 |

**No restore on the desktop in b4** (lead): the desktop makes, renews and removes the code; a desktop
in no group gets keys by pairing, as today.

**The rule of this section: nothing about keys happens silently.** A code is valid only after the
person saved it; a restore writes only after the person pressed Restore (or the passkey restore of
0096); Start over and the deletion of the old space run only after a typed confirm and a fresh sign-in.
No step opens, resets or re-keys anything on its own, no step runs on a timer the person did not
start, and no failure falls back to another way by itself.

**The 0096 "Restore with passkey" button leaves My devices** (Frage zjm7 A, 2026-12-15): the
passkey restore is **Use a passkey**, one of the ways of **Restore my devices** (17.4).

### 17.1 Where things live

| Surface | Shows | PR |
|---|---|---|
| Share tab, My devices, a paired device (browser **and** desktop), any login mode | the **Recovery code row** directly under the device list while a code exists (17.2); the button **Make a recovery code** / **New recovery code** under the passkey row (browser) or the sync lines (desktop), above Add device (17.3) | b4a |
| Share tab, Account block, **browser**, signed in, the account has a linked device group (`GET /api/account`), this browser is in no device group | the row **Restore my devices** at the Link row's slot (under the provider line, above Sign out); its form opens in place (17.4) | b4a |
| the same, signed in with a browser session, the account has **no current group but an old cloud space** (`linked_group` null, `old` non-null: state S, 17.7) | the same row, and above it **Start with an empty cloud space** (17.7) | b4b |
| Share tab, My devices, a **browser** in no device group, in every other case (signed out, login off, the account not linked) | **Restore my devices** under Add device, where the 0096 **Restore with passkey** stood (that button is gone, Frage zjm7 A); the same form opens in place. **One Restore my devices at a time**: while the Account block shows the row, My devices shows no restore entry | b4a |
| Account block, browser, signed in with a browser session, while `GET /api/account` names an old cloud space (`old` non-null), in any browser of the account (in the new group, in no group, or in an old group) | the **Old cloud space** row with **Delete old cloud space** (17.8) | b4b |
| Every other device of the group | the Recovery code row (made, used) and the restored device's row (17.9); nothing else | b4a |
| Desktop app | the Recovery code row, Make, New and Remove; **no Restore my devices**, no honest text, no Start over, no Start with an empty cloud space, no Old cloud space row, also when its app session's account has an old space (17.10) | b4a, b4b |
| Server console, `admin` command | nothing new (backups are counted in `admin accounts` SIZE already) **(Proposal)** | |

**Another tab of the same browser** (criterion 39: two tabs are one device; b4b pass 8): a tab that does not hold the `curvyo-device`
lock shows every entry above (Restore my devices in the Account row and in My devices, Start with an empty cloud space, Join) greyed,
with "This device is open in another tab." as tooltip and accessible description, also when no device name is stored; the acting
functions refuse as well, and a passkey restore there answers "paired already". The tab queues for the lock and becomes the device
when the holder goes, without a reload.

### 17.2 The Recovery code row (states; b4a)

The recovery identity is a member of the group room (ADR zway decision 4). It is **not a device**
(decided, R4): it never syncs, never is online except during a restore, and has nothing to rename. It
is drawn **under** the device list, not as an `li` of the `ul` "My devices", and it is not counted in
the block's count ("2", not "3"). Its data come from its entry in the **sealed devices list** (R4):
`label` "Recovery code", `recovery: true`, `made`, `used`, `used_for` (the member id of the device the
last restore added), `backup_id`, `backup_write`; the server learns none of them.

| State | My devices shows |
|---|---|
| **None made** | no row; the button reads **Make a recovery code** |
| **Made** | the row: glyph `KeySquare` 16px (Proposal) in the device glyph slot, line 1 **"Recovery code"** 14px, line 2 (12px muted) **"Made 15 Dec 2026"** (from `made`, local time zone as the session rows, 16.9 item 9); no fingerprint, no chevron, no details (the slot is reserved, as a row without synced workspaces); the action slot holds **Remove** (`Unlink`, border-less outline, tooltip "Remove", accessible name "Remove recovery code"), the **armed action** of 0096 amendment 14 without a sentence (amendment 15). The button reads **New recovery code** |
| **Used** (a restore added a device with it) | line 2 **"Used 16 Dec 2026 for Firefox"** (from `used` and the devices list's label of `used_for`). The code keeps working (it is not single use); the row is the record that it was used |
| **Removing** | the row's action slot keeps its space, the row `aria-busy`; done: the row leaves, focus on Make a recovery code; no notice. Refused: `AlertLine` under the row, "Not connected. Try again when connected." |

The row's accessible name: "Recovery code, made 15 Dec 2026" / "Recovery code, used 16 Dec 2026 for
Firefox". An app before b4 shows a device named "Recovery code" (accepted, R4).

### 17.3 Make a recovery code (b4a)

**Where**: My devices of a paired device, browser and desktop, the button **Make a recovery code**
(outline, `KeySquare`, 176px like Back up with passkey) under the passkey row on a browser, under the
sync lines on a desktop, above Add device. Hidden while a pairing block is open (as the passkey row).
**Greyed** (`aria-disabled`, Tab stop kept, reason as tooltip and `aria-description`; a press that
cannot save is refused before a code is shown):

| Cause | Reason |
|---|---|
| the group's address is plain | "Use a wss:// address." (R1) |
| a required cloud after the grace and **no session** on this device (the record write needs a ticket, R4) | **"Sign in to make a recovery code."** |
| a refusal state of 15.4 | its state reason ("This cloud requires a login.", "Account disabled") |
| a **frozen group** (ADR 0040 decision 8: a third admin would apply the pending removal) | **"Your devices removed each other earlier. A recovery code would apply that removal."** (Proposal) |
| not connected | "Not connected. Try again when connected." |

Make and New are both greyed by these causes. **One code per group** (ADR zway decision 4, Proposal):
every device of the group shows the same row and offers **New recovery code** once one exists.

The press opens an **Inline form box** (`docs/ui-elements.md` §17) in place of the button, two steps.
**Nothing is written until step 2's Save**: the code is drawn and held in memory by the hook (it
survives a tab switch, never a reload, never storage).

**Step 1, the code.** In order:
1. Label "Recovery code" (12px).
2. The **code display** of 0096 §3 (bordered field surface, `user-select: all`, centred) at **14px
   mono semibold, 0.08em tracking**: **groups 5-5-5-5-6** joined by hyphens (decided, R2; no check
   characters), on **two lines** in the 244px panel, 17 then 12 characters: `7KQD2-M9X4P-TRVH3` /
   `N8CWA-JF6BYE` (the break takes the place of the third hyphen: it is not drawn at the end of the first line); one line where the panel is wider
   than the whole code (`7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE`). Upper case only; the alphabet has no I, L, O, U. Never in an image, never colour-only.
3. A row of two buttons **(Proposal)**: **Copy** (the icon button of 5.1, `Copy`, `Check` for 2 s,
   hidden "Copied"; copies the grouped form) and **Save as text file** (outline, `Download`, sized to
   its label). Browser: a download named `curvyo-recovery-code-cloud.lan.txt`; desktop: the system save
   dialog with that name in the Documents folder. The file (Rust, `recovery_file_text`, LF, UTF-8):
   ```
   Curvyo recovery code
   Server: cloud.lan
   Code: 7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE
   Made: 15 Dec 2026
   Whoever has this code can open your documents and add devices to them.
   ```
   Where the clipboard and the file can carry the code (clipboard history and sync, cloud drives) is in
   the security document §5.5 and §8 (R3), not on screen. **No Print** (the file prints) **(Proposal,
   17.15 CLOUD-RECOVERY-PRINT)**. No screenshot advice anywhere.
4. The sentence (12px `--toolbar-icon`; ADR zway decision 4: "the confirm says so"): **"Whoever has
   this code can open your documents and add devices to them. It is shown only now."** For a new code a
   second sentence: **"Your old recovery code stops working when you save this one."** These are the
   facts of the act, not advice; the step has no other text.
5. **Cancel** (left) and **Next** (right, accent). Focus on the code display (`tabindex="-1"`, so a
   screen reader reads it, the pairing code's rule), not on Next.

**Step 2, "I wrote it down".** The code display leaves the screen (so the check is made against the
person's copy, not the screen). Field **"Type your recovery code"** (the restore field of 17.5, same
reading, autofocus), **Back** (left; shows step 1 again with the same code) and **Save code** (right,
accent, `aria-disabled` until the field holds 26 code characters, reason "Enter all 26 characters.").
Save with a field that does not match: `AlertLine` under the field, **"This does not match the code.
Check what you wrote, or go back to see it."**, the field keeps its text, focus stays. Paste works (a
password manager is a fine place for the code).

**Why retype the whole code, not a checkbox or one group (Proposal, 17.15 CLOUD-RECOVERY-CHECK):** a
checkbox is pressed by reflex and proves nothing; one group catches a code that was not written at all
but not a misread character elsewhere. The whole code catches both, and it is the exact form the person
will meet when restoring, so step 2 is also the rehearsal. The cost is 26 characters once.

**Save**: "Saving..." (hidden `role="status"`, the form `aria-busy`, read only). The device writes the
record (with its ticket when signed in), sends `BackupLink` when it has a ticket, writes
`AddMember{admin}` with the devices list entry, then `reconcile` adds the identity to every synced
workspace (R4). For **New recovery code** the old members, those that existed when the form opened,
are removed after the new one is saved, with one `NewEpoch`, and their records deleted (R4); the group
is never without the code it had. **Done**: the form closes, the Recovery code row shows "Made
<today>", focus on **New recovery code**; no notice. **Not saved** (not connected, no answer in 30 s,
refused): `AlertLine` under the buttons, **"Not saved: not connected. This code does not work until
it is saved."** (or "... the server did not answer in time. ..."), Save code becomes the retry with
**the same code** (the save is idempotent, R4); Back and Cancel stay.

**Closed early**: Cancel or Escape in step 1, Escape in step 2 (= Back), Cancel after Back, the
browser reloaded or closed, the device left its group: the code is dropped, nothing was written, the
old code (if any) still works. No confirm, no armed Cancel. Focus back on the button that opened the
form.

**Remove** (the row's armed action, any device of the group): `RemoveMember`, `NewEpoch` and the
deletion of the record (ADR zway decision 4 stands, R4); after it the code restores nothing.

**Leave my devices on the last device while a code exists** (R4): the armed Leave reads as today (no
sentence, amendment 15). Its press first removes the code (the Recovery code row turns "Removing",
`aria-busy`), then leaves as today; the person sees the row go, then the block's "Only this device"
state. If the removal is refused, the device does not leave: `AlertLine` under the own row, **"Could
not remove the recovery code: not connected. This device did not leave."** The "last device" check
counts devices, not the code.

### 17.4 The fresh signed-in browser: Restore my devices (criterion 31; b4a, browser only)

**What it shows first.** A browser at cloud.lan with no keys, signed in (14.2) to an account whose
device group is linked: the Account block shows the person, the provider line "Keycloak · Linked"
(the account is linked, this browser is not yet one of its devices), and under it the outline
`Button` **Restore my devices** (`ArchiveRestore` 16px, full width) **(Proposal)**. Its tooltip, the
one place the reason is said before the person asks (R8, criterion 32a as the architect proposes it):
"Your documents are encrypted. This browser opens them with a passkey, your recovery code or one of
your devices." (tooltip and `aria-description`). After the sign-in the focus is on the Account heading
(b1); the next Tab stop is this button. Nothing opens by itself; the rest of the Share tab is unchanged
(My devices: the own row, Add device greyed with "Pair this device from a desktop device first.", no
restore entry while the Account block shows its row; Join…).

**The form** (Inline form box, in place of the button; `role="group"` named "Restore my devices"):

| # | Way | Control |
|---|---|---|
| 1 | **Recovery code** | the field "Recovery code" (17.5, autofocus) and **Restore** (accent, right of Cancel in the last row) |
| 2 | **Passkey** | outline **Use a passkey** (`KeyRound`, full width): the 0096 passkey restore, now started only from here (Frage zjm7 A); a browser without WebAuthn PRF shows no passkey way (the 0096 `available` rule) |
| 3 | **One of your devices** | outline **Use a device code** (`MonitorSmartphone`, full width), tooltip "On one of your devices, choose Add device and type the code shown there."; it opens Join… at the foot of the Share tab and puts the focus in its field "Link or code" (the existing pairing of 0096 4, no second code field) |
| 4 | none | the text link **I have none of these** (§4) (17.7) |
| | | last row: **Cancel** (left) and **Restore** (right) |

**Order (Proposal, 17.15 CLOUD-RESTORE-ORDER):** the code first because it works in any browser with
no other device online, and a form puts the focus in its first field; the passkey second (one press,
but only where this browser can reach a passkey of this site); a device code third, because it needs a
second device online. The ways are labels, not explanations; the form has no intro sentence.

**Where 0096's button used to be** (a browser in no group, under Add device): **Restore my devices**,
or nothing while the Account block shows its row; a browser without WebAuthn PRF has no passkey way
anywhere.

Escape (not busy) and Cancel close the form, focus back on Restore my devices. While a restore runs,
the form is read only and has no Cancel once the device writes (17.5).

### 17.5 The recovery code field and restoring by code (b4a)

**Field** (text field §11, **two lines**, `rows=2`, mono 14px, wraps after a hyphen; Enter submits,
never a line break; `autocomplete="off"`, `spellcheck="false"`, `autocapitalize="characters"`).
**Any grouping is accepted** (decided, R2): the one rule is `curvyo-crypto-core::RecoveryCode::parse`
(separators `-`, `.`, `_` and every whitespace; case folded; `O` to `0`, `I` and `L` to `1`; exactly 26
symbols, the first `0` to `7`). `recovery_code_text::normalise` only regroups the input 5-5-5-5-6 for
display as typed (the caret stays where the person types) and names the first character that is not in
the alphabet: the line **"Not a recovery code character: U"** under the field. A **paste of several
lines** (the whole text file) takes the one line that holds exactly 26 code characters after "Code:" or
alone; otherwise the text is pasted as is **(Proposal)**.

**Restore** is `aria-disabled` until 26 code characters are there, reason "Enter all 26 characters."
(more: "A recovery code has 26 characters."; first character 8 or above: "This is not a recovery
code."); Enter in the field acts only then.

**Progress** (one hidden `role="status"` line, polite, and the visible 12px muted line under the
field; the form read only, `aria-busy`): "Reading the backup..." then "Adding this browser to your
devices..." (the `AddMember` is being written; from here there is no Cancel). Then the form closes and
My devices takes over with the pairing's arrival lines of 0096 4.4 ("Receiving 3 of 12", the arrival
notices of each workspace).

**End state**: My devices lists the group's devices with **this browser as a new row** ("this
device", the default name a browser takes when it joins by a device code, its own fingerprint), the
Recovery code row reads "Used <today> for <this browser's name>" (the restoring browser writes `used`
and `used_for`), and the workspaces arrive as after a pairing; none opens by itself. The Account
block's Restore my devices row leaves (the browser is now in the account's linked group). Focus on the
own row (0096 4.4: its details button when it has workspace lines, else its name, never Leave my devices; fifth pass, minor 2); the hidden status **"This browser joined your devices."** once; no visible notice.
The end state and the hidden status come only once the group is online here and its keys and files are
stored (fourth pass, M1); until then the form keeps "Adding this browser to your devices..." (at most 30 s). Until then My devices draws nothing of the group: no own row, no Back up with passkey, no Make a recovery code, no Leave, no focus move (fifth pass, M1; `restoreSteps.groupDrawn`); the passkey way holds the same way behind its "Talking to the server..." line, the form (and its focus) staying where it is; the Account block reads no "Linked" and no Link row until the join answered (sixth pass, N2; `restoreEntry` takes `groupDrawn`, `accountGroupRoom`). The holding draws no member row at all, only the one placeholder (N1; `deviceRowsShown`). A restore that ran out of time while this browser was being added says the not-joined line, not "Nothing changed." (minor 1; `restoreTimeoutKey`).
**Not joined** (the browser may have been added; the group did not open or was not stored here; true whether or not the device list names it): the form's
outcome line **"Not joined: this browser could not open your devices here, and the device list may already name
it. Restore again with the same code."** (`recovery_code_text::JOIN_FAILED`; the same code then adds nothing and
joins); the passkey way says **"Not joined: this device has its key back from the passkey, but could not
open your devices here. Restore again."** (`key_backup_text::JOIN_FAILED`).

**Outcomes** (`AlertLine` under the field, assertive once, the field keeps its text and takes the
focus, `aria-invalid`; Restore is the retry):

| Case | Text |
|---|---|
| a code that does not work: unknown id (a typo, a code of another server), removed, replaced, not a member, a record of another group (decided, R4: one text, criterion 31a) | **"This code does not work on this server. Check it, or use your newest code, a passkey or one of your devices."** (never which part: the server knows only the id) |
| the record does not open (damaged) | "The backup on the server does not open with this code." |
| not connected, no answer in 30 s before the `AddMember`, an a1 per-source limit (backup reads are **not throttled**, R5) | "Not connected. Try again when connected." / "Could not restore: the server did not answer in time. Nothing changed." |
| the record names a plain address | 3.6 unchanged (T2 and the Change address form, then Restore) |
| this browser is in a group already: another group, or a passkey restore (0096 criterion 36) | "This device is paired already. Nothing changed." (0096) |
| `login-required` (a required cloud after the grace, the group not linked, this browser signed out) | "This cloud requires a login. Sign in, then restore again." |
| `account-disabled` | 15.4's group line "The cloud admin disabled the account your devices belong to. ..." |

**Cut off during `reconcile`** (R5): the browser keeps the recovery keys in memory and retries the
remaining workspaces on the a1 reconnect schedule while the tab is open; nothing shows while that
works. If the tab closed or the retries end with workspaces missing, My devices shows the status line
(under the list, until they arrived) **"Some workspaces have not arrived on this browser."** and the
outline button **Use the recovery code** (`KeySquare`, sized to its label). It opens the same code
field in place (form of 17.4 with the code way only; the code may be entered again in the **same
group** to finish, R5: the steps skip the group `AddMember` and add this browser where it is missing);
the end state as above, the line and the button leave. Other online devices may also add it; the line
leaves without a press when they do.

**A sign-in is never required by the restore itself** (the code is the credential, ADR zway note
2026-12-14; criterion 31b): the signed-out entry in My devices works on every cloud that admits the
group; the app asks for a sign-in only through the `login-required` line above.

### 17.6 With a passkey (criterion 33; b4a)

**What the person sees change: nothing on screen** (decided, R1). Back up with passkey, Remove backup
and the own row's backed-up line stay as in 0096 9.1. The device lists its backups under the account
(`BackupLink`, signed with a **stored write key**: the passkey record's in the sealed key store, the
code's in the devices list) at Link to my account, after Make or New code, after a passkey backup, and
once per signed-in session of a linked group: **never a passkey dialog, no line, no word**. A passkey
backup made before b4 is listed at its next passkey use (Back up again or a restore), silently. A
desktop of a linked group without a session makes the code unlinked; the next signed-in device links
it. Delete my account (15.6) already says "Your key backups on this cloud are deleted too"; that
sentence covers the code's record and needs no change.

**Restore with a passkey** (**Use a passkey** in the form, Frage zjm7 A): the browser's passkey
dialog (any passkey of this site); the 0096 lines "Waiting for the passkey..." and "Talking to the
server...". It **brings back the backed-up browser's own row** (decided, R6; 0096 criterion 36): its
old name and fingerprint with "this device", and the workspaces arrive as after a pairing; the
Recovery code row does not change. Outcomes: 0096's texts ("No passkey was used. Nothing changed.",
"This passkey has no backup on this server.", "The backup on the server does not open with this
passkey.", "Could not reach the server. Nothing changed."), under the pressed button, focus back on it.
A code restore makes a new row (17.5); the two ways differ on purpose.

### 17.7 None of these: the honest text (criterion 32; b4a) and Start over (b4b)

**I have none of these** (text link at the foot of the form; b4a) puts, in its place and in the same
form, the text (12px `--toolbar-icon`, `role="group"` named by it, focus on the text,
`tabindex="-1"`):

> **Your documents are encrypted. Without a passkey, your recovery code or one of your devices, they
> cannot be opened: not by signing in, not by the cloud admin.**

The three ways stay above it: pairing with an online device is still offered by **Use a device code**
(criterion 32's "offers pairing"). Cancel closes the form as before. The text is shown only after the
person said they have none, so the surface never carries it as a warning; the reason is in the Restore
row's tooltip (R8). **In b4a nothing follows the text.**

**b4b (Frage bg64 A, 2026-12-15; architect b4b pass §1 to §3)**: under the text the destructive outline
`Button` **Start over with an empty cloud space** (`RotateCcw`, full width). **Only in the Account
block's form** (architect §2.3, U4): browser (never the desktop, 17.10), signed in with a browser
session, the account enabled, this browser in no device group (a removed one included), and `GET
/api/account` names a current group (`linked_group` non-null; the architect's §2.3 also allows an old
space alone, which is state S, where **Start with an empty cloud space** does the same without a second
fresh sign-in, so Start over is not shown there); the form is the one of the Account block's
Restore my devices row. The **My devices restore entry** (signed out, login off, account not linked)
shows the honest text with nothing under it, as in b4a: Start over needs the account. In **state S**
(below) the form's honest text has nothing under it either: the continuation above the form does it.

The button opens the **typed-name variant** of b2b (`TypedNameConfirm`, reused) in place of the
button, with the account's display name **(Proposal, 17.15 CLOUD-START-OVER-CONFIRM)**; sentence
(`start_over_text::START_OVER_CONFIRM`; it covers criterion 32c (1) and (2), U1):

> **Start over with an empty cloud space? Your old documents stay stored on this cloud, encrypted. This
> browser cannot open them, and nobody can, not the cloud admin either, unless a passkey, your recovery
> code or one of your old devices turns up. They count to your account's storage until you delete them:
> in Account, under Old cloud space, press Delete old cloud space (with a new sign-in). This browser
> becomes the first of your new devices.**

Field "Type marc to confirm", **Cancel** and **Sign in and start over** (destructive; `aria-disabled`
until the field equals the display name as 15.6, reason "Type marc to confirm."). Escape and Cancel
close it with nothing changed, focus back on Start over (criterion 32c (4)).

**The press** runs the unsaved-changes check, then `POST /api/account/start-over` with the typed name,
then the fresh sign-in of 15.6 ("Opening Keycloak..."). **Refused at the start** (no redirect): the
sentence under **Sign in and start over**, the confirm stays open with its text, focus stays on the
button, which is the retry (14.2's start-time rule); `AlertLine` assertive once.

**Every outcome** (one sentence each, the tone of 15.6 with **"Nothing changed."** in place of
"Nothing was deleted."; names in 17.11). After a return (`#start-over=<outcome>&provider=<id>[&wait=<s>]`,
read once, then removed, as `#delete=`) the confirm is gone with the reload: the sentence is an
`AlertLine` under **Restore my devices** in the Account block (assertive once), focus on the Account
heading, as 15.6.

| Outcome | At the start (409, 429, 503, no answer) | On the return | Text |
|---|---|---|---|
| **done** | | `done` | no sentence: the continuation runs at once (below), then the end state |
| **cancelled sign-in** (the person left the provider, the transaction ran out) | | `incomplete` | "Sign-in did not complete. Nothing changed." |
| **wrong person signed in** at the provider | | `other-account` | "You signed in as another account. Nothing changed." (the session stays the old one) |
| **refused** (the provider did not ask again: `auth_time` older than 300 s; the audit's `fresh-signin-refused`) | | `not-fresh` | "Keycloak did not ask for your sign-in again. Nothing changed." |
| **throttled** | 429 `throttled` | `throttled&wait=` | "Too many sign-in attempts from this network. Try again in 4 minutes. Nothing changed." (minutes as 14.3) |
| **unreachable** (the provider) | 503 `unreachable` | `unreachable` | "Cannot reach Keycloak. Nothing changed." |
| **not connected** (the cloud did not answer the start) | no answer | | "Not connected. Try again when connected." (`devices_text::NOT_CONNECTED`) |
| **full** (a quota, and less than 1 MiB of it left; architect §3.1, **Proposal**) | 409 `full` | `full` | with an old space: **"Your account's storage on this cloud is full: press Delete old cloud space in Account or ask your cloud admin for more. Nothing changed."**; without one: **"Your account's storage on this cloud is full: ask your cloud admin for more. Nothing changed."** |
| **failed** (the links write failed and was undone; a 400, a 503 busy, any other answer, a damaged fragment) | other | `failed` | "Could not start over. Nothing changed." |
| **signed out** (401: no browser session of an enabled account) | 401 | | no sentence of its own: the Account block turns to 14.3's signed-out state with "Your sign-in has ended." (`account_text::SESSION_ENDED`); the block that offered Start over is gone, so "Nothing changed." would name an act no longer on screen |
| `none` (409: the account has no link at all; not reachable from a correct screen) | 409 `none` | | no sentence: the app reads `GET /api/account` again and the Account block shows what it now says (the Restore row leaves) |

No reason or status sits on the surface before an outcome: the reason for Start over is the honest
text the person asked for, the storage detail is in the Old cloud space row's tooltip (17.8).

**Start with an empty cloud space: the continuation (state S and after `done`).** State S, "set aside,
not started" (architect §3.4, criterion 32d 5): the account has an old space and no current group, and
this browser holds no group (the browser died or lost the connection between the server marking the
old space and the founding of the new group; or the founding was refused). Then the Account block shows,
at the Link row's slot, the outline `Button` **Start with an empty cloud space** (`RotateCcw`, full
width) **(Proposal, U3)**, under it the **Restore my devices** row unchanged (a code or passkey of the old
group still restores into the old group), and the **Old cloud space** row (17.8). Its tooltip and
`aria-description`: "Makes this browser the first of your new devices. Your old cloud space stays as it
is." **No confirm and no fresh sign-in** (architect §2.2 (b)): it touches nothing old, and linking a
group to an account without a current group is b2a's ordinary link. It is the only place besides the
`done` return where a browser founds a group (architect §2.1, §2.2); every other browser in no group
keeps Add device greyed (below). The label differs from **Start over with an empty cloud space** on
purpose: that one sets the old space aside and asks for the typed name; this one only starts.

The **`done` return** runs the same continuation by itself, without a press (it is the second half of
the act the person confirmed), from c1b only once the cloud confirms the act (19.9 item 2); a browser that already holds a group by then (another tab) does nothing
more. **Running** (both ways): the button reads **"Starting..."** with `LoaderCircle`, `aria-busy`, read
only, the hidden `role="status"` "Starting..." polite once; it stays so through the group's first
connection, the stored keys and `LinkDone{done}` (architect §2.1 order).
**The hold (UX fixes round 1, M2):** "Starting..." holds from the press, or from the first render of the
`done` return (so no render shows state S's button before it), until the link is confirmed **and the
account's answer names the new group** (at most 5 s more), or the step failed. Offline it holds until
the 30 s failure. Meanwhile **nothing else of the new group is on screen or focused**: no Link row, and
My devices (Make a recovery code, Leave my devices, the device row) is hidden, not unmounted; the focus
moves once, at the end (`lib/startOver.ts` `continuationState`, `foundingLinked`; tests in
`tests/startOver.test.ts`). **Done**: the button and the
Restore my devices row leave; My devices: this browser as the one device of a new group (own row with
fingerprint), Add device **enabled once "Name shown to others" holds a name** (the existing name rule: its
greyed reason is "Enter a name."; a name is the person's, so none is made up here, UX review b4b minor 5),
Make a recovery code; the Account block: "Keycloak · Linked" and the
**Old cloud space** row (17.8); focus on **Make a recovery code** (a focus move, not a notice)
**(Proposal)**; no notice. **Not started** (no connection, no answer in 30 s, the genesis refused):
`AlertLine` under the button, assertive once, **"This browser could not start your new devices: not
connected. Your old cloud space stays as it is."** (or "... the server did not answer in time. ...",
"... your account's storage on this cloud is full. ...", "... the cloud could not save it. ..."); a local
write that failed is the browser's own failure and has its own sentence, **"This browser could not store the
keys of your new devices, so nothing was linked. Your old cloud space stays as it is."**
(`NotStarted::KeysNotStored`, wasm reason `keys`; UX review b4b M3); the button is the retry, focus on it. **Keys stored, link not sent or refused**: the browser is in its new
group, so the Account block shows b2a's **Link to my account** row (15.2) with its own refusal line of
15.2 under it; no new text. **Lost the founding race** (the `Link` refused `linked-account`, alert
`founding-lost`; fourth pass, minor 1, **Proposal** by the UX engineer, accepted by the lead): the row draws
**no Link to my account** button (a press could only be refused again), only its line "Not linked: another
browser of this account linked its new devices first."; the focus goes to **Leave my devices** (the own
row's icon in My devices), whose `aria-description` is **"Leaves these new devices, so this browser can
join your account's devices with their recovery code, a passkey or a device code."**
(`account_text::LEAVE_AFTER_FOUNDING_LOST`; no visible hint).

**What stays unchanged (architect §2.1, §2.4).** `MyDevicesBlock`'s rule stands: **Add device is
greyed** with "Pair this device from a desktop device first." (`devices_text::BROWSER_CANNOT_START`)
for a browser in no group **in every case, state S included**; the only ways a browser founds a group
are the `done` return and the press of **Start with an empty cloud space**, both in the Account block.
After either, the browser is paired and Add device is enabled by the existing rule. The new group starts
empty: the browser still starts no workspace (`0096` criterion 38) and adds a desktop with Add device.
The **desktop** has no Start over, no continuation and no Old cloud space row (17.10).

Nothing is deleted, opened, reset or re-keyed by Start over: the old documents stay the account's
until **Delete old cloud space** (17.8). The account's link moves to the new group (architect b4b pass
§1, U2; 17.12 item 11), so the new group syncs where a login is required; a repeated Start over adds
the then-current links to the same one old space.

### 17.8 Old cloud space: deleting it later (b4b)

**Where**: the Account block, browser, signed in with a browser session, **while `GET /api/account`
names an old space** (`old` non-null; U6), in **any** browser of the account, not only the one that
started over (criterion 32d 3); a row above Sessions: line 1 **"Old cloud space"** (14px), the action
at the right **Delete old cloud space** (destructive outline, `Trash2`, sized to its label; the row
wraps in 244px). The numbers are the tooltip of the label and of the button, and the button's
`aria-description`, never a line (customer rule): **"4 rooms, 1.2 GB, last changed 3 Dec 2026. Stored
until you delete them."** (`old.rooms`, `old.bytes`, `old.last_write` as a local-zone day, 16.9 item 9;
`last_write` 0: "4 rooms, 1.2 GB. Stored until you delete them."; no rooms, only key backups: "Key
backups only. Stored until you delete them."). No names, no room ids (the server has none). A browser
**of an old group** also sees the row (it knows its group is old from `old.groups`); its own group
goes with the deletion, and the confirm's sentence already says the devices keep their copies.
**Counting (UX fixes round 1, minor 6):** the cloud's `rooms` includes the old device groups' own rooms, so
the tooltip and the confirm count what the person knows: **"2 workspaces and your device list"**
(`old_space_tooltip_with_lists`, `delete_old_space_confirm_with_lists`; `lists` = `old.groups.length`, the
rest of `rooms` are workspaces; several lists read "3 device lists"; only a list: "Your device list"). With
no lists known the cloud's word stays ("4 rooms"). No ids and no names in either text. Desktop:
no row (17.10).

**Confirm**: typed-name variant, sentence (Rust, `start_over_text::delete_old_space_confirm(rooms,
bytes, backups)`, numbers from `GET /api/account` `old`; U6 adds the backups):

> **Delete your old cloud space, 4 rooms (1.2 GB)? Rooms you shared are deleted for everyone in them.
> Its key backups are deleted too: old recovery codes and passkey backups stop working. Devices that
> still hold the rooms keep their copies as local files. This cannot be undone.**

(1 room: "..., 1 room (2.1 MB)? A room you shared is deleted for everyone in it. ..."; no backups: the
third sentence goes; no rooms: "Delete your old cloud space? Its key backups are deleted too: old
recovery codes and passkey backups stop working. This cannot be undone.") Field "Type marc to confirm",
**Cancel**, **Sign in and delete** (destructive, reason "Type marc to confirm."); Escape and Cancel
close it, focus back on Delete old cloud space. The press runs the unsaved-changes check, `POST
/api/account/delete-old` and the fresh sign-in of 15.6.

**Outcomes** (`#delete-old=<outcome>&provider=<id>[&wait=<s>]`; the texts of 15.6, "Nothing was
deleted." unchanged, reused from `account_text`). Start-time refusals under **Sign in and delete**, the
confirm stays (as 17.7); return sentences in an `AlertLine` under **Delete old cloud space**, assertive
once, focus on the Account heading:

| Outcome | Text |
|---|---|
| **done** (`deleted`, and `GET /api/account` then says `old` null) | no sentence: the row leaves, focus on the Account heading; no notice |
| **cancelled sign-in** (`incomplete`) | "Sign-in did not complete. Nothing was deleted." |
| **wrong person signed in** (`other-account`) | "You signed in as another account. Nothing was deleted." |
| **refused** (`not-fresh`) | "Keycloak did not ask for your sign-in again. Nothing was deleted." |
| **throttled** (429 at the start, `throttled&wait=`) | "Too many sign-in attempts from this network. Try again in 4 minutes. Nothing was deleted." |
| **unreachable** (503 at the start, `unreachable`) | "Cannot reach Keycloak. Nothing was deleted." |
| **not connected** (no answer at the start) | "Not connected. Try again when connected." |
| **failed or interrupted** (`failed`; also `deleted` while `GET /api/account` still names an old space) | **"Could not delete all of your old cloud space. Try again to delete what is left."** (`start_over_text::DELETE_OLD_FAILED`; the app cannot tell "nothing" from "part", so the sentence is true for both) |
| **full** | does not apply (deleting needs no headroom) |
| **signed out** (401) | as 17.7: 14.3's signed-out state, "Your sign-in has ended."; no sentence of its own |
| `none` (409: no old space any more, e.g. deleted in another tab) | no sentence: `GET /api/account` again, the row leaves |

**Interrupted** (architect §3.3 step 3 to 4: some rooms tombstoned, others not; the browser closed
during the provider step changes nothing): **what is left stays in the row**, with the smaller numbers
in its tooltip, and the next press, again with the typed name and a fresh sign-in (the customer rule
for destructive acts), deletes the rest. No "Deleting" state and no resume by itself **(Proposal,
architect)**: the row is the reminder.

**Done**: the row leaves, focus on the Account heading; no notice. Devices of an old group that turn up
later see the **group alert** of 17.9 (U5), with no word about an account; the workspace rooms show
7.5's per-room alert; the new group sees nothing.

### 17.9 What the other devices see (b4a unless marked)

| Event | Every other device of the group (desktop and browser) |
|---|---|
| a code was made | the Recovery code row appears ("Made 15 Dec 2026") and the button reads New recovery code; nothing else |
| New recovery code | the row's day changes (two devices pressing New at once leave two rows, R4: each can be removed) |
| a restore by code | a **new device row** (the restored browser's name, its fingerprint, "Online"), and the Recovery code row reads **"Used 16 Dec 2026 for Firefox"**: a code someone else used shows on every device, as a state that stays until the next use or code. No alert, no notice **(Proposal, 17.15 CLOUD-RECOVERY-USED)** |
| a restore by passkey | the backed-up browser's old row comes back "Online" (R6) |
| the code removed | the row leaves |
| Start over (b4b; another device of the old group, if one exists) | **nothing** until the old space is deleted (Frage bg64 A, architect §1.4): it keeps syncing and acting for the account, also on a cloud that requires a login; no state word, no line. **A signed-in browser of an old group reads as before** (UX fixes round 1, M1): its Account block keeps "Linked" and offers no **Link to my account**, because `GET /api/account` names the account's old device groups (`old.groups`, room ids the page never shows) and the browser's own group is one of them. If a Link is still pressed for it (a stale page) and the account has no current group, the refusal reads "Not linked: these devices are part of your old cloud space, which this account keeps." (`account_text::LINK_REFUSED_OLD_SPACE`), never "Ask your cloud admin." **A deleted group** (its alert stands) offers neither **Make a recovery code** nor **Back up with passkey**, browser and desktop, as the Link row is not offered (third pass, M2): no greyed button with "Not connected." while connected. Nor **Add device**, **Remove** of another device or **Remove** of the recovery code (fourth pass, minor 3; one rule, `groupActs`); Leave my devices stays and works at its second press: no recovery-code removal and no server step, it forgets the group and its keys here like OK does and says nothing (fifth pass, M2; `leaveRoute`); a group whose room answers `deleted` while the code is being removed leaves the same way. **Focus after OK on the deleted alert, after Leave and after the last Remove** (fourth pass, minor 4): Add device when it is drawn and enabled, else the first enabled control of My devices, else the block's heading "My devices" (`tabindex="-1"`); never a greyed Add device. The browser that **lost the founding race** (its new group's `Link` refused `linked-account`) reads "Not linked: another browser of this account linked its new devices first." (`LINK_REFUSED_FOUNDING_LOST`), no word of an old cloud space or the admin (minor 2); no Link button, focus on Leave my devices (17.7, fourth pass). |
| Delete old cloud space (b4b; a device of an old group, at once or when it turns up) | the **group alert** (desktop: both sentences of U5; browser: the first sentence only) in My devices, the 15.4 `deleted` shape (`AlertLine` with OK, state word "Deleted on the server"), text **changed** (U5, below); every old workspace room shows 7.5's per-room alert ("Box job was deleted on the server. Your copy stays here as local files."); after OK the device is in no group: a desktop's Add device starts a new group, a **browser's Add device stays greyed** ("Pair this device from a desktop device first.") and, signed in, it is offered Restore my devices and Start over in the Account block like any browser in no group. On a cloud that requires a login its connections now have no owner: in rooms of other accounts it still uses, 15.4's `login-required` rows apply until it signs in |
| Delete old cloud space (b4b; another maker's device in a shared old room) | 7.5's per-room alert, as for an account deletion |

**The group alert after a deletion (U5, b4b, Proposal).** The device cannot tell an account deletion
from the deletion of an old space (both are one `Refused{deleted}` on its group room), so the one text
must be true for both; "The account your devices belong to was deleted on this cloud." is false after
Delete old cloud space. It becomes, for both causes:

> **The cloud space of your devices was deleted. Every device keeps its work as local files.**

**Platform (UX fixes round 1, M4).** The second sentence is true on the desktop only: a browser keeps no
work as files the person can reach. A **desktop** shows both sentences; a **browser** shows only **"The
cloud space of your devices was deleted."** (`GROUP_DELETED_BROWSER_ALERT`; `group_deleted_alert(desktop)`
picks, wasm `group_deleted_alert`). That a browser's old workspace files stay in its storage after OK and
cannot be reached is older than b4b (b2b) and is a debt entry, not built here.

**Per-room alert in a browser (UX fixes round 2, N1).** The same holds for 7.5's per-room alert: a
**desktop** reads "Box job was deleted on the server. Your copy stays here as local files.", a **browser**
only **"Box job was deleted on the server."** (`cloud_storage_text::deleted_alert_for(name, desktop)`; wasm
`sync_text_for_host(text, desktop)` maps the session's text for the Share tab alert, the canvas notice and
the background rooms' notices). Other sentences that promise local files and can show in a browser are
debt entries (no change here): the Delete from server confirm, the account deletion's state line and
confirm.

**Round 2 rules.** (a) A link refused after Start with an empty cloud space shows the Link row with its
refusal line and the focus on **Link to my account** (17.7). (b) A browser whose group alert `deleted`
stands is offered no Link to my account. (c) A browser in no group reads "Pair this device from a desktop
device first." under Add device in every case, a typed name included. (d) The typed-name confirm's group
is named by its first sentence, which the paragraph leaves out of the accessibility tree: it is read once.
(e) At the end of the "Starting..." hold the focus goes straight to Make a recovery code (or Start with an
empty cloud space after a failure, Link to my account after a refusal); nothing in My devices takes focus
while it is hidden.

**F2 (state S, Restore with the old code; architect F2, UX review b4b M1).** The browser joins the old group:
it shows "Linked", no Link row, no Start over (it is in a group) and no continuation (the group it holds is
not new). The way to an empty start is **Leave my devices** (My devices, existing control and confirm): the
browser is then in no group and state S shows **Start with an empty cloud space** again. The screen gives no
extra hint for it (customer rule: no hint labels); the Account block's Old cloud space row stays, so the
old space is never hidden. A device of an old group that leaves while it is the last one removes that group's
recovery code first, as for any last device.

Name: **`curvyo-ui-core::cloud_access_text::GROUP_DELETED_ALERT`**, the same name with the new text
(the wasm key `group-deleted` is unchanged). It stays in `cloud_access_text`, not `start_over_text`:
it is a refusal word any device shows for either cause, and that module's one responsibility is the
words of a cloud refusing a device (17.11). "Cloud space" is the term of the Old cloud space row, so
the person who deleted it meets the same word on an old device. 15.4's row reads the new text.

**Other makers** of a shared workspace cannot tell the recovery member from a device (its entry is
sealed in the maker's group, R8): they see one more participant without a name, as any device of the
maker that wrote none; the admin room table counts it. Nothing is hidden in code.

### 17.10 The desktop (b4a)

Make a recovery code, the row, Remove and New recovery code: as the browser (the desktop is often the
device where the maker keeps everything); the text file through the system save dialog. **No restore
on the desktop in b4** (lead): no Restore my devices in My devices or in the b3 Account block, no
honest text, no Start over, no Old cloud space. A desktop in no group gets keys by pairing (Join… with a
device code), as today. **b4b**: the routes take only a browser session (architect §3.1; an app
session's bearer gets a 404), so the desktop shows no Start over, no Start with an empty cloud space and
no Old cloud space row, also when its account has an old space or is in state S; a desktop of an old
group keeps syncing until the old space is deleted, then shows 17.9's group alert.

### 17.11 Text names

`curvyo-ui-core::recovery_code_text` (new; days and names passed in). All **b4a**:

| Name | Text | Where |
|---|---|---|
| `MAKE`, `NEW` | Make a recovery code / New recovery code | My devices button |
| `ROW_LABEL` | Recovery code | row line 1, step 1 label |
| `made_line(day)`, `used_line(day, device)` | Made 15 Dec 2026 / Used 16 Dec 2026 for Firefox | row line 2 |
| `row_name(...)`, `REMOVE_NAME` | Recovery code, made 15 Dec 2026 / Remove recovery code | accessible names |
| `grouped(code)`, `spelled_group(group)` | 7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE / 7 K Q D 2 | display, copy, file, accessible names |
| `SIGN_IN_TO_MAKE`, `FROZEN_REASON` | Sign in to make a recovery code. / Your devices removed each other earlier. A recovery code would apply that removal. | greyed reasons |
| `SAVE_FILE`, `file_name(cloud)`, `recovery_file_text(cloud, code, day)` | Save as text file / curvyo-recovery-code-cloud.lan.txt / the file of 17.3 | step 1 |
| `HOLDER_SENTENCE`, `OLD_STOPS` | Whoever has this code can open your documents and add devices to them. It is shown only now. / Your old recovery code stops working when you save this one. | step 1 |
| `NEXT`, `BACK`, `SAVE_CODE`, `SAVING` | Next / Back / Save code / Saving... | steps |
| `TYPE_FIELD`, `NO_MATCH` | Type your recovery code / This does not match the code. Check what you wrote, or go back to see it. | step 2 |
| `not_saved(reason)` | Not saved: not connected. This code does not work until it is saved. (/ the server did not answer in time.) | step 2 |
| `REMOVE_BEFORE_LEAVE_FAILED` | Could not remove the recovery code: not connected. This device did not leave. | Leave on the last device |
| `RESTORE_MY_DEVICES`, `RESTORE_TOOLTIP` | Restore my devices / Your documents are encrypted. This browser opens them with a passkey, your recovery code or one of your devices. | Account block, My devices |
| `CODE_FIELD`, `RESTORE` | Recovery code / Restore | form |
| `USE_DEVICE_CODE`, `DEVICE_CODE_TOOLTIP` | Use a device code / On one of your devices, choose Add device and type the code shown there. | form |
| `NONE_OF_THESE`, `HONEST_TEXT` | I have none of these / Your documents are encrypted. Without a passkey, your recovery code or one of your devices, they cannot be opened: not by signing in, not by the cloud admin. | form |
| `ENTER_ALL`, `TOO_LONG`, `NOT_A_CODE`, `not_code_character(c)` | Enter all 26 characters. / A recovery code has 26 characters. / This is not a recovery code. / Not a recovery code character: U | field |
| `READING`, `ADDING` | Reading the backup... / Adding this browser to your devices... | progress |
| `JOINED_STATUS` | This browser joined your devices. | hidden status |
| `PARTLY_ARRIVED`, `USE_CODE_AGAIN` | Some workspaces have not arrived on this browser. / Use the recovery code | My devices, after a cut-off restore |
| `NO_BACKUP_FOR_CODE` | This code does not work on this server. Check it, or use your newest code, a passkey or one of your devices. | form (every code that does not work) |
| `CODE_DAMAGED`, `RESTORE_TIMEOUT`, `LOGIN_FIRST` | The backup on the server does not open with this code. / Could not restore: the server did not answer in time. Nothing changed. / This cloud requires a login. Sign in, then restore again. | form |
| `normalise(text)` | (no text: regroups for display and names the first foreign character; parsing is `RecoveryCode::parse`; tests with lower case, spaces, hyphens, dots, underscores, O/0, I/L/1, U, a first character above 7, a pasted file) | field |

**Dropped** (reconciliation): `CODE_REMOVED` (one text, R4), `throttled(wait)` (no throttle, R5).

`key_backup_text` (b4a): new `USE_PASSKEY` "Use a passkey"; **`RESTORE_LABEL` "Restore with passkey"
goes** (Frage zjm7 A: the button leaves My devices); the other texts unchanged. Reused (b4a):
`devices_text::NOT_CONNECTED`, `BROWSER_CANNOT_START`, `IN_GROUP`, `cloud_text::COPIED`, 15.4's group
lines, 3.6's texts, `day_text` in the local-zone form of 16.9 item 9.

`curvyo-ui-core::start_over_text` (new, **b4b**; one responsibility: the words of Start over and of
the old cloud space; not `account_text`, which is 631 lines, U7; numbers, days and the provider passed
in, sizes from `cloud_storage_text::size_text`, rooms counted as `account_text`'s "1 room" / "4 rooms"):

| Name | Text | Where |
|---|---|---|
| `START_OVER` | Start over with an empty cloud space | the honest text's button |
| `START_OVER_CONFIRM` | Start over with an empty cloud space? Your old documents stay stored on this cloud, encrypted. This browser cannot open them, and nobody can, not the cloud admin either, unless a passkey, your recovery code or one of your old devices turns up. They count to your account's storage until you delete them: in Account, under Old cloud space, press Delete old cloud space (with a new sign-in). This browser becomes the first of your new devices. | confirm |
| `SIGN_IN_AND_START_OVER` | Sign in and start over | confirm |
| `START_OVER_OTHER_ACCOUNT`, `START_OVER_INCOMPLETE`, `START_OVER_FAILED` | You signed in as another account. Nothing changed. / Sign-in did not complete. Nothing changed. / Could not start over. Nothing changed. | outcomes |
| `start_over_not_fresh(provider)`, `start_over_unreachable(provider)`, `start_over_throttled(seconds)` | Keycloak did not ask for your sign-in again. Nothing changed. / Cannot reach Keycloak. Nothing changed. / Too many sign-in attempts from this network. Try again in 4 minutes. Nothing changed. (built on `account_text::throttled_text_for_wait`) | outcomes |
| `start_over_full(has_old)` | Your account's storage on this cloud is full: press Delete old cloud space in Account or ask your cloud admin for more. Nothing changed. / (no old space) Your account's storage on this cloud is full: ask your cloud admin for more. Nothing changed. | outcome `full` |
| `START_EMPTY`, `START_EMPTY_TOOLTIP` | Start with an empty cloud space / Makes this browser the first of your new devices. Your old cloud space stays as it is. | state S, Account block |
| `STARTING` | Starting... | the continuation, busy |
| `not_started(reason)` | This browser could not start your new devices: not connected. Your old cloud space stays as it is. (reasons: not connected / the server did not answer in time / the cloud could not save it); **`KeysNotStored`** (UX fixes round 1, M3): This browser could not store the keys of your new devices, so nothing was linked. Your old cloud space stays as it is. | the continuation, refused |
| `OLD_SPACE` | Old cloud space | row line 1 |
| `old_space_tooltip_with_lists(rooms, lists, bytes, last_write)` (and `delete_old_space_confirm_with_lists`) | 2 workspaces and your device list, 1.2 GB, last changed 3 Dec 2026. Stored until you delete them. (the forms of the two functions below when `lists` is 0) | row tooltip, confirm |
| `old_space_tooltip(rooms, bytes, last_write)` | 4 rooms, 1.2 GB, last changed 3 Dec 2026. Stored until you delete them. (no day when 0; no rooms: Key backups only. Stored until you delete them.) | row tooltip, button `aria-description` |
| `DELETE_OLD_SPACE` | Delete old cloud space | row action |
| `delete_old_space_confirm(rooms, bytes, backups)` | 17.8's sentence (1 room, no backups and no rooms forms) | confirm |
| `DELETE_OLD_FAILED` | Could not delete all of your old cloud space. Try again to delete what is left. | outcome `failed`, interrupted |

Reused in b4b: `account_text::type_to_confirm(name)`, `type_to_confirm_reason(name)`,
`SIGN_IN_AND_DELETE`, `CANCEL`, `opening_text(provider)`, `SESSION_ENDED`, and for Delete old cloud
space 15.6's `DELETE_OTHER_ACCOUNT`, `delete_not_fresh`, `delete_unreachable`, `DELETE_INCOMPLETE`,
`delete_throttled` unchanged; `devices_text::NOT_CONNECTED`, `BROWSER_CANNOT_START` (Add device,
unchanged); the 15.2 Link texts. **Changed text, same name:** `cloud_access_text::GROUP_DELETED_ALERT`
"The cloud space of your devices was deleted. Every device keeps its work as local files." (17.9, U5), now for the desktop only; `GROUP_DELETED_BROWSER_ALERT` "The cloud space of your devices was deleted." and `group_deleted_alert(desktop)` pick (M4). New in `account_text`: `LINK_REFUSED_OLD_SPACE` (17.9).
Exports in `curvyo-editor-wasm/src/wasm_account.rs` (architect B4b.5). **Dropped** from the b4a draft:
the `account_text` names `start_over_confirm`, `start_over_outcome(outcome)`, `old_space_tooltip(rooms,
bytes)`, `delete_old_space_confirm(rooms, bytes)` (now in `start_over_text`, with the day and backups).

**One-line meaning of each new operation:**
- **Make a recovery code** (b4a): adds to your devices a member that only a 26-character code can act
  as, and stores its sealed backup on the server, so that a new browser with the code can join your
  devices with no other device online.
- **New recovery code** (b4a): makes a new code and removes the old one.
- **Remove** (Recovery code row; b4a): removes that member and its backup; the code then restores
  nothing.
- **Restore my devices** (b4a): makes this browser one of your devices, with its own keys, using a
  recovery code (a new device), a passkey (the backed-up browser comes back) or a device code; your
  workspaces then arrive as after a pairing.
- **Use the recovery code** (b4a): enters the code again on a browser already restored with it, so the
  workspaces that did not arrive are added.
- **Start over with an empty cloud space** (b4b): sets everything your account has on this cloud aside
  as its old cloud space and makes this browser the first device of a new, empty set of your devices,
  linked to the account; the old documents stay stored, counted and unreadable to it.
- **Start with an empty cloud space** (b4b): finishes a Start over that set the old space aside but
  made no new devices yet; touches nothing old.
- **Delete old cloud space** (b4b): deletes from the server every room and key backup of your old cloud
  space, shared rooms for every member; devices keep their copies.

### 17.12 Cannot be designed as written: answered (architect, reconciliation 2026-12-15)

1. **The recovery member in My devices. Decided (R4):** `recovery: true` is not a device; drawn under
   the list, not counted, no sync state, no rename, Remove only; an app before b4 shows a device named
   "Recovery code". 17.2.
2. **"Made" and "Used" days. Decided (R4):** from the sealed devices list entry (`made`, `used`,
   `used_for`); keyring entries carry no time; the server learns nothing. 17.2.
3. **Grouping. Decided (R2):** 5-5-5-5-6, no check characters (26 is fixed by ADR zway; the relay's
   answer is the check); parsing accepts any grouping. 17.3, 17.5.
4. **New and Remove order; frozen group. Decided (R4):** New saves first, then removes the members that
   existed when the form opened, one `NewEpoch`, deletes their records; Remove deletes the record (ADR
   zway decision 4 stands). Make and New greyed in a frozen group (a recovery member and a frozen group
   cannot coexist). Residual: a removed device that synced the list knows `backup_write` and can delete
   or replace the current record (debt entry, security document §8). 17.3.
5. **Linking the code's record. Decided (R1):** `BackupLink` with the write key kept in the sealed
   devices list; a desktop without a session leaves the code unlinked, the next signed-in device links
   it. 17.6.
6. **Leave on the last device. Decided (R4):** Leave first runs Remove, then leaves; the check counts
   devices. 17.3 says what the person reads.
7. **Throttling. Decided (R5):** none on backup reads (2^128; criterion 31d: 100 wrong codes do not
   lock the real code); an a1 per-source refusal shows the not-connected line. 17.5.
8. **A restore cut off during `reconcile`. Decided (R5):** the recovery keys stay in memory and the
   browser retries while the tab is open; afterwards other online devices add it, or the code is entered
   again in the same group (idempotent). 17.5's "Use the recovery code".
9. **Criterion 33 without a passkey prompt. Decided (R1):** the browser keeps the passkey record's
   write key in a sealed `backup-keys` record (it allows link, replace, delete, never reading); no
   dialog. 17.6.
10. **Passkey restore. Decided (R6):** the same device (old row, 0096 criterion 36); a code restore is a
    new device. Synced passkeys giving two live copies: an existing residual, debt entry. 17.6.
11. **Start over. Decided (architect b4b pass, 2026-12-16; Frage bg64 A):** the account's link moves
    to the new group; everything linked to the account before (its group, room and backup links) is
    marked old and is the account's **old cloud space**, one per account (a repeated Start over adds to
    it), until Delete old cloud space. The new group therefore syncs where a login is required, and
    Start over is offered wherever the Account block's form shows the honest text with an account that
    has a current group (PO 32d's "until then not offered" falls away); with an old space and no
    current group (state S) the continuation Start with an empty cloud space takes its place. 17.7,
    17.8.
12. **The recovery member in shared workspaces. Decided (R8):** other makers cannot tell it from a
    device; one more participant without a name; nothing hidden in code. 17.9.
13. **Criterion 31's "signs in and chooses". Decided (R5):** the signed-out entry in My devices stays;
    PO wording only (31b).

Wording the architect hands to the product owner (R7, R9): 31d (i) and (iii), 32a (the reason in the
Restore row's tooltip, the full text after "I have none of these"), 33a ("without asking the passkey;
a backup made before this slice is listed after its next use").

### 17.13 Keyboard, focus, screen reader; components

| Control | Keys | Name, role, announcement | PR |
|---|---|---|---|
| Make / New recovery code | Enter or Space opens step 1; focus on the code display | button; greyed with its reason as `aria-description` | b4a |
| Code display | not a Tab stop after the first focus; the screen reader's reading cursor moves group by group | `ul` named "Recovery code" with one `li` per group named by its characters spelled ("7 K Q D 2"); digits 0 and 1 cannot be confused with letters (no O, I, L) | b4a |
| Copy, Save as text file | Enter or Space | "Copy recovery code" (hidden "Copied" for 2 s) / "Save as text file" | b4a |
| Step 1 | Tab: Copy, Save as text file, Cancel, Next; Escape = Cancel | the form `role="group"` named "Make a recovery code"; the sentence read after the code | b4a |
| Step 2 | field autofocus; Enter = Save code when enabled; Escape = Back | field "Type your recovery code"; the mismatch `AlertLine` assertive once, `aria-invalid` | b4a |
| Saving | the form read only | "Saving..." polite once; done: focus on New recovery code, no announcement | b4a |
| Recovery code row | Remove is one Tab stop (the armed action of amendment 14) | row named by `row_name`; "Removing" `aria-busy` | b4a |
| Restore my devices | Enter or Space opens the form; focus in the code field | button with its tooltip as `aria-description` | b4a |
| Restore form | Tab: field, Use a passkey, Use a device code, I have none of these, Cancel, Restore; Escape (not busy) = Cancel | `role="group"` "Restore my devices"; progress polite once per step; outcomes assertive once | b4a |
| Use a device code | Enter or Space; the focus goes to Join…'s field | button, tooltip as `aria-description` | b4a |
| I have none of these | Enter; focus on the honest text (`tabindex="-1"`) | the text is the group's name, read once | b4a |
| Use the recovery code | Enter or Space opens the code field, focus in it | the status line polite once; the button | b4a |
| Start over with an empty cloud space | Enter or Space opens the typed-name confirm in place; Tab: field, Cancel, Sign in and start over | button; confirm `role="group"` named by its first sentence | b4b |
| Start over and Delete old cloud space confirms | the typed-name variant's keys (field autofocus, Enter acts only when it matches, Escape and Cancel close with nothing changed, focus back on the opening button) | as 15.13; the greyed action's reason as `aria-description`; a start-time refusal assertive once under the action, focus stays on it | b4b |
| Return of either act | none: the focus lands on the Account heading (Start over `done`: on Make a recovery code once started) | the outcome `AlertLine` assertive once (17.7, 17.8); `done` and `deleted` announce nothing | b4b |
| Start with an empty cloud space | one Tab stop above Restore my devices; Enter or Space starts it, no confirm | button with its tooltip as `aria-description`; busy "Starting..." polite once, `aria-busy`; refused: `AlertLine` assertive once, focus stays on the button (the retry) | b4b |
| Old cloud space row | the label is not a stop; Delete old cloud space is one Tab stop | `role="group"` named "Old cloud space"; the button carries the tooltip (rooms, size, day) as `aria-description` | b4b |

Hit targets 28px (36 coarse). Nothing colour-only. `LoaderCircle` static under reduced motion. **244px
panel**: the code display and the field take 17 then 12 characters per line at 14px mono (about 160px
plus padding), buttons full width or sized to their labels, rows wrap; the Recovery code row is a 40px
row. **Both themes**: the code display uses the field surface and `--toolbar-icon` of 0096 §3, the
honest text `--toolbar-icon`, the destructive buttons `--destructive`; no new token.

Reused: Inline form box (§17), the 0096 code display, text field §11 (two-line form), icon button with
Copy (5.1), outline and destructive `Button`, the armed action, `AlertLine`, the typed-name variant
(`TypedNameConfirm`, b4b), the fresh sign-in of 15.6 (b4b), Join… and its pairing, the device row look,
`AccountStatus`. New components: **`RecoveryCodeForm`** (steps 1 and 2), **`RecoveryCodeRow`**,
**`RestoreForm`** (the ways and the honest text; b4b adds Start over in the Account block's instance
only), **`OldSpaceRow`** (b4b). Start with an empty cloud space is the existing outline `Button` in
`AccountBlock`, not a new component **(Proposal)**. No new element in `docs/ui-elements.md`. Into `docs/design-system.md` when built: a row "Recovery code and
Restore my devices (`yccg` b4)" beside "My devices and the sync switch".

### 17.14 Review checklist

**b4a.** Make a recovery code on a browser and on a desktop: greyed reasons (plain address, "Sign in to
make a recovery code." on a required cloud after the grace without a session, a refusal state, a frozen
group, not connected); step 1 display 5-5-5-5-6 on two lines in 244px and one line where wider, both
themes, Copy, the text file (name, content, desktop save dialog), the sentence (and the second one for
New); step 2 with the screen's code hidden, a mismatch, paste, Back shows the same code; Save and the
row on every device of the group; Save failing (the same code retried, the code not working before
Save); closed early at each step and by reload (no member, no record, the old code still works). New
recovery code (the old code then gets the one "does not work" text; two devices at once leave two
rows), Remove (armed, the code restores nothing), Leave on the last device with a code (the row goes
first; refused: the device stays). Fresh signed-in browser: the Account block row and its tooltip, the
form, restore by code with lower case, spaces, hyphens, dots, underscores, O/0, I/L/1, U, a first
character above 7, too few, too many, a pasted file; a wrong, removed and replaced code (one text); 100
wrong codes then the right one works; server gone, plain address in the record, another tab restored
first; progress, new row, "Used ... for ...", workspaces arriving, focus on the own row, the Restore
row gone; a restore cut off (the line, Use the recovery code, the line leaving when another device adds
it). Signed out and login off: the My devices entry where Restore with passkey stood, one Restore my devices
at a time. Passkey: no dialog and no line when linking, at a new backup, at a session start; restore by
Use a passkey in the form (the old row returns; no passkey way without WebAuthn PRF). I have none of these: the text, the three
ways still there, nothing else. Desktop: no Restore my devices anywhere. Keyboard-only run; the code
read group by group by a screen reader; coarse targets; both themes.

**b4b.** Start over only in the Account block's form (signed in with a browser session, no group in
this browser, the account with a current group); none in the My devices restore entry, none on the
desktop, none with an app session. The confirm's sentence (unreadable, still stored, counted, how to
delete), typed name (trimmed ends, exact otherwise), Cancel and Escape change nothing. Every outcome
of 17.7's table at the start and on the return: cancelled sign-in, another account, not fresh,
throttled (minutes), provider unreachable, not connected, `full` with and without an old space,
failed, signed out (14.3's state, no extra sentence; the focus goes to the first provider button, as after Sign out, 14.9). While Start over's confirm is open, the Restore form's own Cancel and Restore row is hidden (one Cancel on screen); the Start over button wraps at 244px; the confirm group is named by its first sentence only and the sentence is read once. `done`: "Starting..." then the new group (own row,
Add device enabled, Make a recovery code focused), "Keycloak · Linked", the Old cloud space row. State
S (kill the tab after `done` before the founding; refuse the genesis): the continuation above Restore
my devices, no confirm, no sign-in, its refusal lines and retry; Add device greyed with "Pair this
device from a desktop device first." before it in every case. Keys stored but no link: b2a's Link row.
Old cloud space row in a second browser of the account and in a browser of the old group; its tooltip
(rooms, size, day; day absent; backups only); no line on the surface. Delete old cloud space: the
sentence (1 room, no backups, no rooms forms), every outcome of 17.8's table, an interrupted deletion
(the row stays with smaller numbers, another press with typed name and sign-in deletes the rest),
done (row gone, focus on the Account heading). Old devices: nothing after Start over (also on a
required cloud), after the deletion the group alert "The cloud space of your devices was deleted. ..."
(never "the account ... was deleted"), 7.5's per-room alerts, a browser's Add device greyed after OK.
Keyboard-only run; screen reader for the confirms, the busy state and the outcomes; 244px; coarse
targets; both themes.

### 17.15 Open UX questions (each with a default)

- **CLOUD-RESTORE-ORDER:** code, passkey, device code (17.4) / passkey first. Default: code first. (b4a)
- **CLOUD-RECOVERY-CHECK:** retype the whole code (17.3) / retype one group / a checkbox "I wrote it
  down". Default: the whole code. (b4a)
- **CLOUD-RECOVERY-PRINT:** Copy and Save as text file, no Print (17.3) / also Print with a print-only
  layout. Default: no Print. (b4a)
- **CLOUD-RECOVERY-USED:** a used code shows as "Used <day> for <device>" on the row (17.9) / an
  `AlertLine` with OK on every other device. Default: the row; the customer dislikes notices, and the
  row stays visible where the code is managed. (b4a)
- **CLOUD-START-OVER-CONFIRM:** the typed-name variant with the display name and a fresh sign-in (17.7)
  / the destructive Inline confirm without typing. Default: typed name and fresh sign-in (the act cuts
  this browser off from all old documents). (b4b)

CLOUD-RESTORE-ONE-ENTRY was the customer question Frage zjm7, answered A (17.16).

### 17.16 Customer questions (answered)

- **Frage bg64 (CLOUD-START-OVER): A** (2026-12-15; defined in `specification.md`): the old data stays the account's; 17.7 and 17.8 (b4b).
- **Frage zjm7 (CLOUD-RESTORE-ONE-ENTRY): A** (2026-12-15; defined in `specification.md`): Restore with passkey moves into Restore my devices; 17.1, 17.4, 17.6, 17.11 (b4a).

## 18. c1: workspaces in the cloud list

Authority: `specification.md` criteria 44, 45 (without Recent and thumbnails, which are c3 and c2), 51,
56, 57, 58, 60, 61 (the list), 62, 63 (the list), 66; the architect's c1 pass of 2026-12-17 (sections 2
and 3: a browser in a device group starts a workspace room with no group founding; workspace rows read
only the group's `summaries` map, document rows only the workspace's list replica; sections keyed by
the workspace's own server; "on this device only" is a desktop local workspace or a browser workspace
whose share ended; "Save to cloud" copies the file in as a new document); ADR 0040 decision 6 (the
switch-on path that a browser-made workspace runs) and its note of 2026-12-17 (a browser-started
workspace has no plaintext file anywhere until a desktop syncs it); `specs/0095-workspace` ux-notes 2
and 3 (Workspace section, recent workspace rows, the tree), `specs/0096-own-devices-sync` ux-notes 5.1
and amendment 15 (state words; the one-device warning and the loss sentences are gone as hints),
`specs/39n4-recent-documents` (the desktop's Recent, untouched). Sections 7.2 (full lines), 15.4 (state
words), 17.3 (Make a recovery code) of these notes. House rules of the head of these notes. Texts: new
module `curvyo-ui-core::cloud_list_text` (one responsibility: the words of the File tab's cloud
sections), every name in 18.9. **(Proposal)** marks a reversible choice of these notes. The customer's
answers of 2026-12-21 rework two parts that c1 built under the earlier answers A: criterion 44e (Frage
dfq7 **B**, the keys step has no line: 18.5) and criterion 51 f to j (Frage ft2d **C**, a cloud document
asks no unsaved-changes question while the room has its edits: 18.14); the reviewer's list for both is
18.15.

**What c1 does not show** (each is c2 or c3, or not in the spec): no Recent of the cloud (c3; the
desktop's Recent of 39n4 stays exactly as it is, above the Export SVG row), no thumbnail on a workspace
row and none new on a document row (c2; the browser's tree keeps its placeholder), no "Keep on this
device", no "not available offline", no cancellable open progress (c2: the browser still holds every
workspace in full), no count of workspaces, no empty-list text, no server usage below 90 percent in the
File tab (it stays the Share tab's tooltip, 7.1), no sign-in or restore in the File tab (they stay in
the Share tab), no row actions on a workspace row (rename, delete, leave and switch-off stay where they
are), no notice after New workspace, Save or Save to cloud (the visible result is the feedback).

### 18.1 Where things live

| Surface | c1 shows | Build |
|---|---|---|
| File tab, project block, the six buttons, Recovery block | unchanged; in the browser the empty slot beside **Save** holds **Download a copy** while a cloud document is open (18.6) | both |
| File tab, Recent (39n4) | unchanged, desktop only | desktop |
| File tab, Workspace section (0095) | desktop unchanged. Browser: shown only while a workspace is open (its tree, as today); no empty state (its Open workspace... opened nothing in a browser), no **Recent workspaces** toggle (the cloud section is the browser's list) **(Proposal)** | both |
| File tab, **cloud section**, one per cloud, directly below the Workspace section and above the divider and Quit (0095's "append, never move") | heading, state line, the 7.2 lines, **New workspace** (browser), **Save to cloud...**, the workspace rows (18.2 to 18.7) | both |
| Share tab, My devices | **Make a recovery code** of 17.3, opened by the keys step (18.5); nothing new | browser |
| Canvas notice slot, collaboration pill, window title | nothing new; a cloud document's title is 0095's "Box job / Lid — Curvyo" | both |

**Which clouds get a section.** A cloud is a server address in the shown form of 2.1 (`server_shown`),
taken from the workspace's own `share.json` server, normalised (architect 3, criterion 66), and from the
device group's server. **Browser:** one section, the cloud of its device group or, outside a group, the
cloud of its origin (or of the Pages demo's Server field), so New workspace has a place to say why it
is greyed; no section at all when no cloud is configured (criterion 62). **Desktop:** one section per
cloud that has at least one row or one line to show (18.3) **(Proposal)**: a desktop has no New
workspace in c1, so an empty section would be a heading over nothing. Order: the device group's cloud
first, then the others by shown address, natural order. **No cloud configured** (both builds, criterion
62): no section, no heading, no greyed control; the File tab is as before c1.

### 18.2 The cloud section

In order, 12px above the section, inside `section` named by `section_name(cloud)` "Workspaces on
cloud.lan":

1. **Heading row** (28px): the shown address "cloud.lan" (14px semibold `--toolbar-icon`, ellipsis,
   the full address as tooltip; the 0095 "Workspace" label's look). Right end, browser only: the 28px
   icon button **New workspace** (`FolderPlus`, tooltip = accessible name, 36px coarse; 0095's header
   button). No count, no menu.
2. **State line** (12px `--panel-muted-fg`, `role="status"`, polite, throttled to once a second; absent
   when all is well): the worst state of the device group room on this cloud, with the existing words
   only: "Offline" (0096 5.1), "Login required", "Sign in again", "Account disabled", "Needs a newer
   Curvyo" (15.4), "Address must change" (3.2), "Deleted on the server" (15.4). On a cloud this device
   reaches only through joined workspaces (desktop), the worst state of those rooms. The `AlertLine`
   with the way out stays in My devices (15.4), not here.
3. **Full lines** of 7.2, the same texts and look, one per workspace room at 90 percent or more of its
   quota, under the state line: "Box job is almost full on the server: 1.8 GB of 2 GB." (status) and
   "Box job is full on the server (2 GB). New changes stay on this device until the cloud's operator
   raises the limit." (`AlertLine`). This is criterion 58's "used and total size and the message of
   criterion 11" in the File tab; below 90 percent nothing (7.1).
4. **Save to cloud...** (18.6), only while the open project is not a document of a workspace.
5. The inline form of New workspace (18.4) or of Save to cloud (18.6) while one is open; one form at a
   time in the whole File tab (opening one closes the other with nothing written).
6. The **workspace list** (18.3); absent with no row (no caption, no empty text).

### 18.3 Workspace rows

A `role="listbox"` named "Workspaces on cloud.lan", one Tab stop, roving focus (`useRowsFocus`, as the
tree), `role="option"` rows of **44px** (48 coarse), the 0095 document row's height so the two lists
share one rhythm. **Order: by name**, natural and case insensitive (Rust), stable while summaries
change **(Proposal)**: a list by modified time would move rows under the pointer on every save, and
recency is what c3's Recent is for.

| Part | Look | Source (architect 3) |
|---|---|---|
| Glyph slot | `Folder` 16px (`FolderOpen` for the open workspace), in a 16px slot: a workspace row has no thumbnail, so it never reads as a document row | |
| Line 1 | the name, 14px `--toolbar-icon`, ellipsis; at the right the number of documents, 12px muted, bare ("6"), the 0095 folder row's count | name from `workspaces.<id>`; count from `summaries.<id>.documents` |
| Line 2 | 12px muted: modified time and size, "12:03 · 4.2 MB" / "2 Nov 12:03 · 4.2 MB" / "29 Sep 2025 12:03 · 1.2 GB" (`change_time_text` of `workspace_text`, `size_text` of `cloud_storage_text`), or a state that replaces it (below) | `summaries.<id>.modified`, `.bytes` |
| Tooltip (`side="left"`) | "6 documents · 4.2 MB · Changed 2 Nov 12:03 · In the cloud", for a joined shared workspace with " · Shared with 2 people" | as above, people from the keyring |
| Open workspace | the Layers look of a selected row (0095's open row): `--editor-accent` at 14%, 3px accent bar, semibold name, `aria-selected="true"` | |

**Where it is (criterion 45).** Every row in a cloud's section is in that cloud: the heading says
which, the tooltip and the accessible name say "in the cloud". Only the exception is written on the
surface, as a state of the row **(Proposal; 18.10 item P2)**:

| Row state (line 2 replaced, 0095's rule "a second line replacing the time, always text") | When | A press |
|---|---|---|
| **On this device only** | browser: a workspace held here whose share ended (`share.ended.json`, 0097); it stays in the section of the cloud it was in | opens it from this browser's storage; it syncs nothing |
| **Receiving 7 of 20** (0096) | the workspace is arriving on this device (a browser after a restore or pairing, a joined workspace on its way) | nothing opens; focus stays on the row |
| **Not on this computer** | desktop: the group has it switched on, this desktop does not hold it (not chosen when it was paired) | starts the 0096 arrival of that workspace (line 2 then "Receiving 1 of 6"); it opens by a later press, never by itself (0096) **(Proposal; 18.10 item A6)** |
| the room's sync state when it is a problem: "Server full, 3 changes waiting", "Server cannot store", "Address must change", "Deleted on the server", "Account disabled" | 7.2, 7.3, 3.2, 7.5, 15.4 | opens as usual |

Normal syncing ("Syncing 3 of 14", "In sync") is not on a row: it stays the open workspace's header
line (0096 5.3), so the list stays calm. A row with no summary yet (written by a build before c1)
shows the name and the place only: no count, an empty line 2, the row keeps its height (18.10 item A1).

**Desktop local workspaces** are not rows of a cloud section: they stay in the Workspace section's
**Recent workspaces** (0095 2.3), unchanged, and that list is the desktop's "on this device only"
(criterion 61's "next to the desktop's local workspaces"). A synced workspace opened once by its folder
can be in both lists, as a document can be in both Recents (architect 1); c1 does not change 0095's
list **(Proposal)**.

**Opening.** Click, Enter or Space on a row opens the workspace in the Workspace section, from the
local copy (desktop: the synced folder; browser: its storage), with no download (criterion 61); while
another workspace is open, through 0095's unsaved-changes check ("... before you open another
workspace?"), which a cloud document raises only for unsent edits (18.14). The workspace opens with its most recently changed document open (the first by path
among equals), never an empty project under its header; one without documents opens with none, and
Save of a project no file holds while it is open stores the project in it as a new document
("Untitled", the first free name), never a download **(Proposal, c1 UX pass 5 N19)**. A press on the
open workspace's row moves the focus into its tree; while none of its documents is open (after Close)
it opens the most recently changed one, as any row press does (c1 UX pass 10 N48). After the open: the
keyboard goes to the tree's first row (0095 section 11), a mouse press to the canvas. Up, Down, Home,
End, PageUp, PageDown move; typing letters jumps to the next row starting with them (listbox
type-ahead); Escape leaves to the canvas (panel rule).

**Live changes** (criterion 56). Another device's save changes line 2 and the count in place (no
announcement, no reorder, the focused row keeps the focus); a new workspace of the group is inserted in
name order; a deleted one leaves within 30 s (its open copy keeps 7.5's block); a rename re-sorts once,
the focus following the row. This device's own save shows on its row at once, not after the 30 s
coalescing of the summary write (18.10 item A2).

### 18.4 New workspace (browser; criterion 44)

**Where:** the cloud section's heading row, right end (18.2 item 1). Only in the browser; the desktop
makes workspaces as folders and switches them on in the Share tab, as today **(Proposal)**.

**Greyed** (`aria-disabled`, Tab stop kept, the reason as tooltip and `aria-description`; a press does
nothing; existing words only, no new hint text):

| Cause | Reason |
|---|---|
| this browser is in no device group (never paired, removed, not yet restored) | "Pair this device from a desktop device first." (`devices_text::BROWSER_CANNOT_START`, as Add device says today) |
| another tab of this browser is the device (criterion 39) | "This device is open in another tab." (`BROWSER_OTHER_TAB`) |
| the group's address is plain | "A browser needs a server address that starts with wss://." (`BROWSER_NEEDS_TLS`) |
| the group room is refused (15.4) | the state's own words: "This cloud requires a login.", "Sign in again", "Account disabled", "This cloud requires a newer Curvyo." |
| not connected | "Not connected. Try again when connected." (`NOT_CONNECTED`): a room needs its genesis on the server, so New workspace is not offered offline **(Proposal)** |

**The form.** A press opens an **Inline form box** (`docs/ui-elements.md` §17) under the heading,
`role="group"` named "New workspace": the 0095 inline name field look with the `FolderPlus` glyph, label
"Name of the new workspace", prefilled with the first free name among this cloud's workspaces
("Untitled", then "Untitled 2", the browser's free-name rule) and selected; **Cancel** (left, outline)
and **Create** (right, Apply look). Enter in the field = Create; Escape = Cancel. A form with buttons,
not 0095's commit-on-Tab field, because this one writes to the server **(Proposal)**. Field refusals
(`aria-invalid`, 12px `--field-invalid` under the field, nothing made): "Enter a name.", "A name cannot
contain / or \." and the other names a desktop folder cannot take (0095's `NameRefusal` texts, because
the workspace becomes a folder on every desktop of the group), "A workspace with this name exists."

**Unsaved work.** Create opens the new workspace and its document, so with unsaved changes in the open
project (for a cloud document: unsent edits only, 18.14; a cloud document whose room has every edit
goes on without a question) the File tab's three-button check comes first, the sentence of opening another workspace
("Poster.curvyo has unsaved changes. Save them before you open another workspace?"). Cancel there:
nothing is made, the form stays, focus back on Create. Save or Discard: the making starts. The project
is never carried into the new workspace by New workspace (that is Save to cloud, 18.6).

**Making.** The form is read only, `aria-busy`; Create shows `LoaderCircle` (static under reduced
motion) and the hidden status "Making workspace..." is read once. In one step for the person: the
workspace record and its id, one empty document "Untitled" saved in it, then the switch-on of ADR 0040
decision 6 (genesis with this browser as admin, the group's devices added by `reconcile`, the devices
list entry), architect 2. **Done:** the form closes; the row appears in its place in the list, open and
selected; the Workspace section shows the tree with "Untitled" open; keyboard focus on that tree row, a
mouse press's focus on the canvas; no notice. W2 and the desktops show the row within the sync time
(criterion 44).

**Not made** (`AlertLine` under the buttons, assertive once; the form keeps its name; **Create** is the
retry, with the same workspace id, 18.10 item A4; Cancel removes everything this attempt wrote on this
browser):

| Cause | Text (`not_made`) |
|---|---|
| no answer in 30 s, or the connection dropped | "Box job was not made: the server did not answer in time." |
| the cloud refused the room as full (`full` on the genesis: total or account quota) | "Box job was not made: this cloud is full. Ask the cloud's operator." (18.10 item A3) |
| `login-required` or `account-disabled` arrived meanwhile | "Box job was not made: this cloud requires a login. Sign in, then try again." / "Box job was not made: the account your devices belong to is disabled." |
| this browser's storage refused the write (0096 criterion 37) | "Box job was not made: this browser's storage is full." |
| any other refusal | "Box job was not made: the server refused it." |

### 18.5 After the first workspace a browser makes alone: the keys step

**When:** New workspace has finished (18.4 Done) on a browser whose device group has **no other key
holder**: no other device in the group (desktop or browser), no recovery code (17.2) and no passkey
backup (0096 9.1, ADR 0040 decision 13), and this browser has not shown the step for this group before
(a flag beside its group record, never synced) **(Proposal)**. A desktop never shows it (a desktop holds
plaintext files; ADR 0010 §13). Why here and nowhere else: it is the moment the browser's keys become
the only way to the documents (architect 2), and it is tied to the act the person just did, so it is
neither a standing hint nor a warning that waits on the surface (0096 amendment 15 removed those).

**What** (criterion 44e, Frage dfq7 **B**, answered 2026-12-21; replaces the line c1 built under A):
the New workspace form does not close; the same Inline form box, now `role="group"` named by the new
workspace's name ("Box job"), holds **exactly two buttons and no other text**: **Make a recovery code**
(Apply look, `KeySquare`, `recovery_code_text::MAKE`) and under it **Not now** (outline, `X`,
`cloud_list_text::NOT_NOW`), each the box's full width, 28px (36 coarse), 8px apart, as built. No line, no
heading, no caption, no count, no visible or hidden status: the only text nodes in the box are the two
labels (customer rule, no hint labels on the surface). The group has no `aria-describedby` any more.

**The reason** is Make's tooltip (`side="left"`, the panel's 400 ms) and the same words are its
`aria-description`: one constant, `cloud_list_text::KEYS_REASON`, **"Only this browser holds the keys to
your documents."** (the former line, the product owner's Proposal, kept unshortened: it is already the
shortest true sentence that says why now, and fits the tooltip's width in two lines) **(Proposal)**.
`KEYS_STATE` and `KEYS_TOOLTIP` go; their frontend keys `keys-state` and `keys-tooltip` become
`keys-reason` **(Proposal: one constant, one name that says what it is now)**.

**Focus and keys.** When the step appears the focus moves to **Make a recovery code** (the act the step
exists for; a press opens 17.3's form, which has its own Cancel, so nothing is made by one key)
**(Proposal, unchanged)**. Tab: Make a recovery code, Not now, then out of the box to the section's next
stop (the workspace list); Shift+Tab back. Enter or Space on a button presses it. **Escape** anywhere in
the box is Not now. The tooltip follows the app's one rule (`ui/tooltip.tsx`): it opens on a keyboard
focus (`:focus-visible`) and on hover, so after Create pressed by Enter it shows after 400 ms, after
Create pressed by the mouse (the focus moved by script) it does not; no special case **(Proposal)**.

**Screen reader** when the step appears: nothing from a live region (no new status; "Making
workspace..." was read once in 18.4); the focus move reads the group and the button: "Box job, group.
Make a recovery code, button. Only this browser holds the keys to your documents." (the description
after the role, as the screen readers order it).

- **Make a recovery code**: the panel shows the Share tab, My devices scrolls into view and 17.3's form
  opens at step 1 with the focus on the code display; from there 17.3 runs unchanged (its Cancel returns
  the focus to My devices' button, 17.3's rule). If 17.3's button is greyed at that moment (17.3 table),
  this button is greyed in place (`aria-disabled`, 40 percent, Tab stop kept): its tooltip has
  `KEYS_REASON` as first line and 17.3's cause as the muted second line (the design system's greyed
  look), its `aria-description` is the two sentences in that order, and the focus goes to Not now.
- **Not now** or Escape: the box closes, the focus goes where 18.4 Done puts it. The step never comes
  back for this group on this browser; **Make a recovery code** stays where it always is (17.3).
- The step leaves by itself, without a press, when another key holder appears meanwhile (a device
  pairs, a code is made elsewhere); the focus then goes where 18.4 Done puts it.

### 18.6 Save, offline save, Download a copy and Save to cloud (criteria 51, 58, 60)

**Save of a cloud document** (button and chord, unchanged): browser: into its storage and the
workspace's list in one step, with the document's `modified`, `bytes` and `pages` (architect 3); desktop:
the synced folder as today, plus the same list registers. Feedback: any unsaved mark clears, the
project block's status line reads as 18.14 says ("No changes since the last save" until the room has
every edit, then "In sync"); the workspace header line shows the sync state of 0096 5.3 ("Syncing 1 of
6", then "Synced, 2 devices"); the row's line 2 shows the new time and size. No notice. Save is never
needed to keep an edit in the room and never dimmed (18.14).

**Offline** (criterion 51's last sentence): the same Save, nothing different to press. The store write
succeeds; the header line reads "Offline, 1 change waiting" (0096), the section's state line "Offline";
on reconnect it syncs and the lines go in the same frame. No notice, no dialog. A full browser store
keeps 0096 criterion 37's alert ("Lid could not be stored: this device holds ... Nothing was cut; ...").
A room at its quota: 7.2's lines (18.2 item 3), the save itself stays on this device.

**Download a copy** (browser, criterion 51 "stays available"): an outline button (`Download`) in the
slot beside Save that the desktop's Save as... takes, as wide as Save (the slot's flex width, about
118 x 28), shown only while a cloud document is open. Visible label **"Download"**, accessible name and
tooltip "Download a copy" (the label is the start of the name, so label-in-name holds) **(Proposal, UX
pass 2 of c1)**: "Download a copy" at 14px needs about 150px and was cut to "Download ..." in the slot;
a label that is cut never names the act, and the slot must not grow past Save's width. It downloads `Lid.curvyo` with the current content (unsaved changes
included); the open document stays the cloud document and its dirty state does not change. Never
dimmed. While a document from disk or a new one is open the slot stays empty, as today, because Save
downloads it **(Proposal; 18.10 item P1)**.

**Open... and a dropped file** (criterion 60): unchanged in both builds, also when signed in or in a
group; nothing cloud happens; Save of such a project downloads (browser) or writes the file (desktop)
as today.

**Save to cloud...** (criterion 60: a choice, never the default). **Where:** an outline `Button`
(`CloudUpload`, full width 244 x 28, 36px coarse) in each cloud section under its lines (18.2 item 4),
shown only while the open project is not a document of a workspace: a file opened from the computer, a
dropped file, or a project never saved **(Proposal: the browser's untitled drawing is the common case)**.
Its accessible description is the cloud ("cloud.lan"), so two sections' buttons are told apart; the
visible label stays "Save to cloud..." (label in name). **Greyed** (reason as tooltip and
`aria-description`): the New workspace causes of 18.4 except "in no device group" (then the button is
not shown, 18.7) and "not connected" (a save into a held workspace works offline and syncs later), and "Make a workspace with New workspace first." while the
cloud has no workspace this device holds (browser); a desktop section without a held workspace shows
no Save to cloud.

**The form** (Inline form box in place of the button, `role="group"` named "Save Poster to cloud.lan"):
1. Field **"Document name"**, prefilled with the project's name without extension ("Poster"; "Untitled"
   when never saved), selected.
2. Label **"Workspace"** over a `role="listbox"` of this cloud's workspaces, 32px rows (`Folder` 16px
   and the name), one Tab stop, Up and Down, type-ahead, at most five rows then an inner scroll; the
   most recently changed workspace is selected when the form opens, so Enter in the field saves at once
   **(Proposal)**. A workspace this device cannot write is `aria-disabled` with its reason as tooltip:
   "View only" (0097 roles), "Not on this computer", "Receiving 7 of 20".
3. **Cancel** (left) and **Save** (right, Apply look). Enter in the field or on a row = Save; Escape =
   Cancel, focus back on Save to cloud...

**Saving:** the form read only, "Saving..." read once. The project's content (unsaved changes included)
becomes a new document at the root of the chosen workspace, with a new document id (architect 3); the
file on the computer is not touched. **Done:** the form closes; the chosen workspace opens in the
Workspace section with the new document open and selected (no check: the project being saved is the
only thing open with changes); the title reads "Box job / Poster — Curvyo"; the dirty marks clear;
keyboard focus on that tree row, a mouse press's on the canvas; no notice. After it the project is the
cloud document, as after Save as the project is the new file.

**Refused:** field: "Enter a name.", 0095's name refusals, "A document with this name exists in Box
job." (`aria-invalid`, nothing written). At the act (`AlertLine` under the buttons, Save is the retry):
"Not saved to Box job: this browser's storage is full." (browser) / "Not saved to Box job: <the system's
reason>." (desktop write). Offline: allowed; it syncs later as any save.

### 18.7 The states of the File tab

| State | Browser | Desktop |
|---|---|---|
| **No cloud** (criterion 62) | as before c1: no section, no New workspace, no Save to cloud, no Download a copy (no cloud document can be open) | as before c1 |
| **A cloud, this browser in no group** | the section: heading "cloud.lan", New workspace greyed with "Pair this device from a desktop device first."; no list, no Save to cloud | no section unless a joined workspace gives one a row |
| **In a group, no workspace** | heading with New workspace; Save to cloud greyed "Make a workspace with New workspace first." while a non-workspace project is open; no list, no empty text | no section for that cloud |
| **In a group with workspaces** | heading, rows (18.3), Save to cloud while a non-workspace project is open | the same rows (no New workspace); local workspaces in the Workspace section's Recent workspaces |
| **Offline** | state line "Offline"; rows stay and open from this browser; New workspace greyed "Not connected. Try again when connected."; Save and Save to cloud work and sync later | state line "Offline"; rows open from the synced folders |
| **Quota at 90 / 100 percent** (58) | 7.2's line per room under the state line; the room's row "Server full, 3 changes waiting"; New workspace on a cloud whose account or total quota is reached: 18.4's "this cloud is full" at the act | the same lines and row state |
| **A workspace on this device only** | its row with "On this device only", opens from this browser | not a row (Recent workspaces of 0095) |
| **A joined shared workspace** (63) | its row appears after the join has finished and the browser holds it (until then "Receiving 7 of 20"); tooltip and name "Shared with 2 people"; it counts to its creator's quota, nothing shown of that | the same, in the section of its own server |
| **Two clouds** (66) | one section only: the browser on a cloud's origin reaches only that cloud (CSP, architect 3) | one section per cloud, the group's first; each with its own state line, full lines, rows and Save to cloud; no list ever merged |
| **Refused group room** (15.4) | state line with the state word; rows stay and open locally; New workspace greyed with the state's words | state line; rows open locally |
| **Device removed** (0096 7.2) | the removed block as today; then "in no group" above | the rows' workspaces become local workspaces; the section goes when it has no row |

### 18.8 Keyboard, focus, screen reader

| Control | Keys | Name, role, announcement |
|---|---|---|
| Cloud section | not a stop | `section` named "Workspaces on cloud.lan"; heading text the shown address |
| New workspace | Enter or Space opens the form, focus in the field (text selected) | button "New workspace"; greyed: reason as `aria-description` |
| New workspace form | Tab: field, Cancel, Create; Enter = Create; Escape = Cancel, focus back on New workspace | `role="group"` "New workspace"; field refusal assertive once with `aria-invalid`; "Making workspace..." polite once; not made: `AlertLine` assertive once, focus on Create |
| Keys step | focus on Make a recovery code (on Not now while Make is greyed); Tab: Make a recovery code, Not now; Escape = Not now | `role="group"` named "Box job", no description, no live region; Make's `aria-description` `KEYS_REASON` (18.5) |
| Unsaved-changes check of a cloud document | as the File tab's check (Cancel focused, Discard ignores presses for 400 ms, Escape = Cancel) | raised only for unsent edits (18.14); same sentence and buttons as for a file |
| State line, full lines | not stops | `role="status"` polite, throttled to once a second; the 100 percent `AlertLine` assertive once per session (7.2) |
| Save to cloud... | Enter or Space opens the form, focus in the name field | button, `aria-description` the cloud; greyed with reason |
| Save to cloud form | Tab: name field, workspace list (one stop), Cancel, Save; Enter = Save; Escape = Cancel | `role="group"` "Save Poster to cloud.lan"; list `role="listbox"` "Workspace", disabled options with reason as `aria-description` |
| Workspace list | one Tab stop; Up, Down, Home, End, PageUp, PageDown; type-ahead; Enter or Space opens; Escape to the canvas | `role="listbox"` "Workspaces on cloud.lan"; option name `row_name`: "Box job, 6 documents, 4.2 MB, changed 2 Nov 12:03, in the cloud" / "..., shared with 2 people" / "Poster, on this device only" / "Lid kit, receiving 7 of 20"; the open one `aria-selected="true"` |
| Download a copy | Enter or Space; focus stays (keyboard) or goes to the canvas (mouse), as the file buttons | button "Download a copy" (visible label "Download") |

Tab order of a section: New workspace, the state and full lines (not stops), Save to cloud... (or the
open form), the workspace list. Hit targets 28px (36 coarse), rows 44px (48 coarse). Nothing
colour-only: every state is a word. **244px panel:** line 2 fits "29 Sep 2025 12:03 · 1.2 GB" (about 160px
at 12px); names cut with an ellipsis; the count stays visible. **Both themes:** existing tokens only
(`--toolbar-icon`, `--panel-muted-fg`, `--editor-accent`, `--field-invalid`, `--destructive` for
`AlertLine`). **Large lists:** c1 draws every row; at 200 workspaces (criterion 48, c2) the listbox
becomes virtualised with the tree's rules (at most 60 row elements plus the focused one), which the
roving focus already allows.

Reused: the 0095 header icon button, name field look and open-row look, the tree, `useRowsFocus`, the
Inline form box (§17), `Button` (outline and Apply), `AlertLine`, the File tab's three-button check,
7.2's lines, 17.3's form. New components: **`CloudSection`** (heading, lines, list), **`NewWorkspaceForm`**
(with the keys step), **`SaveToCloudForm`**. No new token, no new element in `docs/ui-elements.md`. Into
`docs/design-system.md` when built: a row "File tab: cloud sections (`yccg` c1)" after "Properties
panel: File tab, Workspace section", and the File tab row's browser button list gains Download a copy.

### 18.9 Text names

`curvyo-ui-core::cloud_list_text` (new; names, sizes, times and clouds passed in; sizes from
`cloud_storage_text::size_text`, times from `workspace_text::change_time_text`):

| Name | Text | Where |
|---|---|---|
| `section_name(cloud)` | Workspaces on cloud.lan | section and list name |
| `NEW_WORKSPACE`, `NEW_NAME_FIELD`, `CREATE` | New workspace / Name of the new workspace / Create | heading button, form |
| `MAKING` | Making workspace... | hidden status |
| `WORKSPACE_EXISTS` | A workspace with this name exists. | field |
| `not_made(name, reason)` | Box job was not made: the server did not answer in time. (/ this cloud is full. Ask the cloud's operator. / this cloud requires a login. Sign in, then try again. / the account your devices belong to is disabled. / this browser's storage is full. / the server refused it.) | form |
| `KEYS_REASON`, `NOT_NOW` | Only this browser holds the keys to your documents. / Not now | keys step: Make's tooltip and `aria-description` / the second button (18.5; `KEYS_STATE` and `KEYS_TOOLTIP` are removed) |
| `row_line(modified, bytes, now, offset)` | 12:03 · 4.2 MB | row line 2 |
| `documents_count(n)` | 6 | row line 1, right |
| `row_tooltip(...)` | 6 documents · 4.2 MB · Changed 2 Nov 12:03 · In the cloud (· Shared with 2 people) | row |
| `row_name(...)` | Box job, 6 documents, 4.2 MB, changed 2 Nov 12:03, in the cloud | option name |
| `ON_THIS_DEVICE_ONLY`, `NOT_ON_THIS_COMPUTER` | On this device only / Not on this computer | row states |
| `SAVE_TO_CLOUD`, `save_to_cloud_name(project, cloud)` | Save to cloud... / Save Poster to cloud.lan | button, form name |
| `DOCUMENT_NAME_FIELD`, `WORKSPACE_PICK`, `SAVE`, `SAVING` | Document name / Workspace / Save / Saving... | form |
| `NO_WORKSPACE_YET` | Make a workspace with New workspace first. | greyed Save to cloud (browser) |
| `document_exists(workspace)` | A document with this name exists in Box job. | field |
| `not_saved_to(workspace, reason)` | Not saved to Box job: this browser's storage is full. (/ the system's reason) | form |
| `DOWNLOAD_COPY`, `DOWNLOAD_LABEL` | Download a copy / Download | browser button's name and tooltip / its visible label |

Reused: `devices_text::BROWSER_CANNOT_START`, `BROWSER_OTHER_TAB`, `BROWSER_NEEDS_TLS`, `NOT_CONNECTED`,
`browser_storage_full_text`, the 0096 state words ("Offline", "Receiving 7 of 20", "Offline, 1 change
waiting"), 15.4's state words, `cloud_storage_text::almost_full_line`, `full_alert`, `full_state`,
`cannot_store_state`, `DELETED_STATE`, `workspace_text::name_refusal_text` and its `NameRefusal` texts,
`share_text::server_shown`, `recovery_code_text::MAKE`, the File tab's check sentence of opening another
workspace. "View only" is 0097's word. 18.14 adds no text: it reuses
`devices_text::sync_state_text(SyncState::InSync)` ("In sync") and the TypeScript words of `0051`
(`frontend/src/lib/projectText.ts`: `projectStatus`, `checkSentence`, the buttons Cancel, Discard, Save).

### 18.10 Cannot be designed as written (for the architect and the product owner)

- **A1 (architect).** A workspace whose summary was never written (only builds before c1 saved it)
  shows no count, time or size until the next save or list change anywhere. Proposal: a c1 device that
  holds the list replica and finds no `summaries.<id>` writes one, once, on open or arrival.
  Answer (architect, 2026-12-17): the Proposal, made exact. Any c1 device (desktop or browser) whose
  session of that workspace room is caught up (the open workspace or a background runner reaching "In
  sync"; on arrival when the arrival ends) and whose devices list has no `summaries.<id>` writes one,
  once per workspace per app run, through the same writer as A2 (so it goes out at once). Values come
  from its list replica only, never from files or the store: `documents` always (visible document
  nodes); `bytes` only when every visible document has its `bytes` register (a partial sum would show a
  value the row does not have, criterion 45c); `modified` the newest `modified` register, absent when no
  document has one. So the summary's three fields are each optional (ADR 17n3 note 2026-12-17, A1),
  and a workspace saved only by older builds shows its count and no time or size until a c1 build saves
  in it. Row rule: line 2 shows what is there ("4.2 MB" alone, or empty); the count shows whenever
  `documents` is there. Two devices writing the first summary at once write the same values.
- **A2 (architect).** The device that saved should not wait 30 s to see its own row change. Proposal:
  the summary is committed to the local devices-list replica at once and only the sending is coalesced;
  or the row takes the local value until the summary arrives.
  Answer (architect, 2026-12-17): the first: the saving device commits the summary to its own
  devices-list replica in the same step as the save, and every row reads that replica, so its own row
  changes in the same frame (desktop and browser alike; offline too, the commit is kept with the group's
  files and sent on reconnect). Only the export of the group-room record is held, and only while the
  unsent changes are summaries alone; any other devices-list change (a switch, a name) sends everything
  at once. **Leading edge:** the first summary change after a quiet period is sent at once; later ones
  within the window are held and the newest goes out when the window ends. **The window is 15 s, not
  30 s** (named constant, Proposal), so another device sees a save within 15 s plus transit and one
  tick, inside the 30 s of criteria 44c and 56; with a 30 s trailing window they would fail. The
  "30 s coalescing" in 18.3 reads as this 15 s window.
- **A3 (architect).** `Nack{full}` must tell a room's quota from an account's or the total quota: 7.2's
  "Box job is full on the server (2 GB)" is wrong when the account is full and the room is not, and the
  genesis of New workspace can only meet the account or total quota.
  Answer (architect, 2026-12-17): partly, with what the relay sends today, and no new frame. `Usage`
  carries the room's stored bytes and the room's own quota only (never cut by the account or the total,
  `frame/mod.rs`, `relay/usage.rs`); `Nack{full}` carries no cause. The client decides at the `Nack`:
  when the last `Usage` has `used + len > quota` (`len` the refused push's or snapshot's bytes) it is the
  **room's** quota and 7.2's texts stand; otherwise it is the **cloud** (the account's quota or the
  instance total, which the client cannot tell apart), and both get one text: "This cloud is full. New
  changes to Box job stay on this device until the cloud's operator raises the limit." (Proposal; the
  UX engineer owns the words), with the row state "Server full, 3 changes waiting" unchanged. The
  `Usage` can lag up to a minute, so near the room's quota the guess can be wrong either way; accepted.
  The 90 percent line stays room-only (the account's use is the Share tab's, `GET /api/account`). **A
  genesis is never refused as full**: the relay checks no quota on keyring entries (`relay/admission.rs`
  `genesis_or_claim`), so New workspace meets the full cloud at its first snapshot, `Nack{client_id 0,
  full}`, after the room exists; that is 18.4's "this cloud is full" (A4 says how Create waits for it and
  what Cancel does). The rule lives in the `curvyo-sync-core` client next to its `Nack` handling.
- **A4 (architect).** Create after "did not answer in time" retries with the **same** workspace id, so a
  genesis that did arrive is not doubled into an orphan room counted to the quota; confirm the genesis
  write is idempotent for the same id and keyring, or name the clean-up.
  Answer (architect, 2026-12-17): idempotent only for the **same session**, so the attempt keeps one.
  A second `share_workspace` for the same id would make a second genesis with another epoch key, which
  the existing room never accepts (the relay admits the browser by its proof as the first genesis's admin,
  then the keys do not match); so there is never a second one. Order: (1) at the first Create the form
  draws the workspace id and the document id and keeps them until Done or Cancel (a reload starts a new
  attempt); (2) the share is built in memory with that id (`prepareShare` takes the id from the caller
  instead of drawing it) and one session starts it: genesis and epoch key are made once, and the key is
  stored as `room:<id>` at the session's first tick, before the socket opens (`keys_changed` is set at
  link start); (3) the session is admitted and its first snapshot is decided: a `Ping` after the last
  snapshot part, its `Pong` closes the wait (one connection's frames are answered in order), a
  `Nack{0, full}` before it is "this cloud is full" (A3); (4) the local record `w|<id>`, the document and
  the marker files, as `commitShare` does after admission; (5) `reconcile_workspace` adds the group's
  devices, then `switch_workspace(id, name, true)` writes the devices-list entry last (ADR 0040
  decision 6), then the first summary (A2). **Retry** (Create after any "not made") drives the same
  session: it reconnects and sends the same genesis, which the relay drops once the room holds it
  (`relay/room.rs`), and asks for the snapshot again; no second room. **Cancel** stops the session and
  forgets `room:<id>`; when the room had admitted it (any refusal after step 3 began), it first sends
  `DeleteRoom` (the admin's right, ADR 17n3 decision 7), so nothing stays. **What a crash or a time-out
  leaves:** before the genesis arrived, nothing on the server; after it and before step 4, a room that
  holds only its keyring, linked to and counted to the account (its keyring bytes), listed nowhere,
  deleted with the account or the old space (a known debt, `docs/technical-debt.md`); after step 4 and
  before step 5, a held record that the devices list lacks, whose marker lists this browser as admin:
  the browser finishes step 5 at its next start (absent from the list is not "switched off", which is
  `on: false`). A lost first summary is written by A1.
- **A5 (architect).** A frozen group (ADR 0040 decision 8): may New workspace run, given `reconcile`
  adds the group's devices to the new room? Default in these notes: it runs (no admin change in the
  group room); if not, a greyed reason like 17.3's frozen one.
  Answer (architect, 2026-12-17): **no, greyed**, against the default in these notes. In a frozen group
  the two devices that removed each other are its only admins and neither can be removed (ADR 0040
  decision 8), so `reconcile` would make the other one (possibly a thief) admin of the new room with its
  key. Test: the group keyring's `admin_set_restored()`, the same check as `may_make_recovery_code`
  (`curvyo-sync-core/src/recovery_code.rs`). Reason text: the first sentence of 17.3's
  `FROZEN_REASON`, "Your devices removed each other earlier." (Proposal; words the UX engineer's). The
  15.4 states: greyed as 18.4's table says, with one addition: a group room that got `Grace{end}` (no
  owner on a cloud that requires a login) is greyed "This cloud requires a login." unless this browser
  is signed in, because the relay creates no room without an owner **also during the grace**
  (`relay/gate.rs` `link_genesis`); a signed-in browser's ticket makes the account the owner.
- **A6 (architect).** Desktop rows "Not on this computer": confirm the devices list names workspaces a
  device does not hold and that one 0096 arrival can be started for a single workspace. Also: a joined
  workspace in which the group's devices are only members cannot be added to the browser; Proposal: it
  is not a row there (it is not in the browser's reach), instead of a greyed row.
  Answer (architect, 2026-12-17): the devices list names every switched-on workspace for the whole
  group, held or not (`workspaces.<id> = {name, on}`), and one arrival is started per workspace
  (`useSyncedWorkspaces.ts` `arrive`). But nothing is "not chosen" today: a desktop receives every
  switched-on workspace by itself (`0096` criterion 10, "no input on B"; the slow tick arrives each one
  it lacks). So "Not on this computer" is **not a lasting state and has no press in c1**: during the
  arrival the row reads "Receiving 1 of 6"; while the arrival cannot start (no Synced workspaces folder,
  a "Connect this folder" decision of `0096` criterion 14 waiting in My devices, a retry wait) the row
  reads "Not on this computer" and a press does nothing (focus stays). No new "receive this one" action.
  The browser's list: every workspace switched on in its group (its own, other devices', and a joined
  one a group device switched on, which needs that device to be admin there), browser-made ones, and
  held ones whose share ended. A browser cannot join by invitation (`pick_join_folder` answers
  cancelled in `platform/host.ts`), and a joined workspace where the group's devices are only members
  cannot be switched on (`member-only`), so the Proposal holds: no row in the browser. On the desktop
  that joined it, it is a row in its server's section, its numbers from that desktop's own list replica
  (it holds and syncs the room), since no group device writes `summaries` for a workspace that is not
  switched on.
- **A7 (architect).** The keys step needs to know "no passkey backup" for the group, also one made by
  another browser of the account: is `GET /api/account` (or the sealed devices list) the source?
  Answer (architect, 2026-12-17): neither; the group keyring and this browser's own mark. **Another
  device:** any current member of the group keyring other than this browser (the replayed keyring the
  group session holds), named in the devices list or not yet. **Recovery code:** its recovery identity
  is a current admin of the group keyring (`recovery_code_admission`), so the same count covers it; the
  devices list's `recovery: true` names it but is not needed. **Passkey backup:** a backup restores the
  identity of the browser that made it; another browser's backup is that browser, already a keyring
  member. Only this browser's own backup is extra, and it knows it from its mark (`useKeyBackup.ts`
  `readMark`, `backedUp`). So "no other key holder" = the keyring lists only this browser and it has no
  mark. `GET /api/account` is not the source: it needs a session, lists backup ids without telling a
  passkey record from a recovery record, and has nothing for an unlinked group. **When it cannot know**
  (the group room has not caught up since the page started; rare, because New workspace needs the
  group room connected): the step is not shown and the flag stays unset, so a later New workspace can
  show it. The step leaves by itself on the group keyring's next change that adds a member.
- **P1 (product owner).** Criterion 51 says "Download a copy stays available as today"; today a
  browser workspace document has no download at all (`0096` excluded it). Proposal: the button of 18.6
  is added in c1 (inside the criterion); the alternative is to drop the clause.
- **P2 (product owner).** Criterion 45's "where it is: 'in the cloud' or 'on this device only'" is read
  as: the section heading names the cloud, "in the cloud" is in the tooltip and the accessible name,
  and only "On this device only" is a visible word (a state). Criterion 60's "Open from my computer" is
  the existing **Open...** button, not renamed.
- **P3 (product owner).** Criterion 61 "next to the desktop's local workspaces": the local ones stay
  0095's Recent workspaces in the Workspace section; the cloud sections follow it.

### 18.11 Review checklist (c1)

Browser at cloud.lan: no group (section with New workspace greyed and the pairing words; no list, no
Save to cloud); another tab is the device; a plain group address; each refused group state of 15.4
(state line, greyed New workspace with the state's words). In a group: New workspace form (prefilled
free name, Enter, Escape, Cancel; empty name, a slash, a name taken), with unsaved changes (the check:
Cancel keeps the form, Save and Discard go on), making ("Making workspace..." read once, `aria-busy`),
done (row selected, tree with Untitled open, keyboard focus on its row, mouse focus on the canvas, no
notice), W2 and the desktop showing the row; every "not made" cause (time-out with the same-id retry,
cloud full, login required meanwhile, storage full, other) and Cancel after a failure leaving nothing in
the store. Keys step (and 18.15): a group with only this browser and no code and no passkey (the two
buttons and no line, Make a recovery code focused, Share tab with 17.3 at step 1 and the focus on the code; Not now and Escape; never twice
for the group; not shown when another device, a code or a passkey backup exists; leaves by itself when
one appears; greyed with 17.3's reason). Rows: order by name, count, line 2 in the three time forms,
tooltip, accessible name, open row look, open from storage, open with another open workspace (check),
press on the open row; live: another device's save, a new workspace, a deletion within 30 s, a rename;
this device's save shown at once. Save of a cloud document (marks, status line, header line, row; the
unsaved-changes rule of 18.14 with 18.15's points); offline save
(header "Offline, 1 change waiting", state line, sync on reconnect, no notice); storage full; 90 and 100
percent lines and the row state. Download a copy (name, content with unsaved changes, dirty unchanged;
absent for a disk file). Open... and a dropped file while signed in and in a group: nothing cloud.
Save to cloud...: shown for a disk file, a dropped file, an untitled drawing, never for a workspace
document; greyed with no workspace; the form (name, list preselection, disabled options with reasons,
Enter, Escape); done (workspace opened, document selected, title, disk file unchanged); refusals; offline.
A browser workspace whose share ended ("On this device only"); a restore or pairing in progress
("Receiving 7 of 20"). Desktop: Recent (39n4) and Recent workspaces unchanged; one section per cloud
with two clouds (group's first, separate lines, nothing merged); a joined workspace on a friend's cloud
in that cloud's section; "Not on this computer" and its arrival; no New workspace; Save to cloud into a
synced folder. No cloud in either build: the File tab exactly as before c1. Keyboard-only run of every
flow; screen reader names of rows and forms; 244px with long names; coarse targets; both themes; 800 x
600 (the body scrolls as a whole, the tree keeps its 176px).

### 18.12 For the customer, through the lead (options, recommendation, default)

1. **The keys step after the first workspace a browser makes alone** (18.5; the customer removed the
   one-device warning and the loss sentences as hints in `0096` amendment 15).
   - A: the one-time step with the state line "Only this browser holds the keys to your documents." and
     Make a recovery code (focused) / Not now.
   - B: the same step without the line (the reason only in Make's tooltip).
   - C: no step; nothing in the File tab, Make a recovery code stays in My devices only.
   - Recommendation A: it is shown once, at the act, and is the only moment the browser becomes the sole
     key to the documents; without the line the button has no visible reason. Default if unanswered: A.
   - **Answered B** by the customer on 2026-12-21 (Frage dfq7): no line; 18.5 is written for it.
2. The unsaved-changes question of a cloud document (Frage ft2d) was the product owner's question;
   **answered C** on 2026-12-21: no question while the room has every edit; 18.14 is written for it.

### 18.13 Open UX questions (each with a default)

- **CLOUD-LIST-ORDER:** rows by name (18.3) / by modified time. Default: by name.
- **CLOUD-SAVE-TO-PLACE:** Save to cloud... in each cloud section (18.6) / in the File tab's button
  block. Default: the section (it names the cloud and fits two clouds; the desktop's button block is
  full).
- **CLOUD-NEW-OFFLINE:** New workspace greyed offline (18.4) / made locally and switched on when
  connected. Default: greyed (a room needs the server's admission and quota).
- **CLOUD-DESKTOP-NEW:** no New workspace on the desktop in c1 (18.4) / a New workspace that makes a
  folder in the Synced workspaces folder and switches it on. Default: none in c1.

### 18.14 Unsaved changes of a cloud document (criterion 51 f to j, Frage ft2d C)

Authority: criterion 51 f to j and the row of 2026-12-21 in "Changes to accepted decisions" (Frage ft2d
**C**); it replaces, for cloud documents only, the reading c1 built under A (row of 2026-12-18: the
question appeared for every edit since the last Save). Both builds; no new text (18.9).

**Which documents.** A **cloud document** (criterion 51): a document of a workspace switched on in the
cloud, a joined shared one included, open in the browser or on a desktop. **Unchanged in every word,
button, cue and timing** (criterion 51 i): a file from Open... or a drop, a file handed over by the
system, a project never saved (also while a cloud workspace is open: it becomes a cloud document by its
Save, N19), a desktop local workspace, a browser workspace "On this device only". For these "unsaved"
stays "any edit since the last Save" and Discard drops all of them. A project becomes a cloud document
at Save to cloud's Done and stops being one when its workspace's share ends; from that moment its edits
the room has not acknowledged count as unsaved changes under the old rule, which they are.

**One fact: unsent.** An edit of a cloud document is **unsent** while the room has not acknowledged it
(`adrs.md` note 2026-12-17 "stored means acknowledged") **and** no Save has written it to this device's
file (desktop) or stored copy (browser). Every reader of the project's unsaved state takes "some edit is
unsent" for a cloud document: the four dirty cues, the File tab's check, the page's `beforeunload`, and
`0136`'s recovery copy **(Proposal: the room or the device's file already holds the rest)**. That this
device's file is behind the room (acknowledged edits not yet written) is a second fact that nothing
shows: closing the document writes it, as fix round 5 built it, without a question (51 f).

**Grace while connected (Proposal).** With the room's link connected every edit is in flight for a
round trip; marks that follow that would flash at each stroke. So, while connected, an edit becomes
unsent for the cues only after it has waited **1 s** unacknowledged (one named constant,
`UNSENT_GRACE`); while the link is not connected (any state word of 15.4, 7.2, 7.3, 7.5 or "Offline")
at once. A trigger below pressed while edits made before the press are in flight waits for their
acknowledgement, at most until their grace ends, with nothing shown: acknowledged, it goes on without a
question; not, the check appears. `beforeunload` cannot wait: it is registered while any edit is unsent,
grace included; that is the one case where a reload right after a stroke shows the browser's dialog,
and the edit would really be lost then.

**Where the mark sits and when it clears.** Only the existing four cues of the design system's "Dirty
cues": the leading "*" of the window title (desktop) and page title (browser), the File tab's dot with
its name "File, unsaved changes", the subject line, and the project block's status line. No mark on the
tree row, the workspace row or the header line **(Proposal: the header line already says "n changes
waiting")**. They appear when an edit becomes unsent and clear in the frame the last unsent edit stops
being unsent: the room's acknowledgement, a Save, or Discard.

**The project block's status line of a cloud document** (one line, existing words, the first that
holds) **(Proposal)**:

| Status line | When |
|---|---|
| "Unsaved changes" (`projectStatus`) | an edit is unsent (after the grace while connected) |
| "In sync" (`devices_text::sync_state_text(SyncState::InSync)`) | the room has acknowledged every edit of this document and the link is caught up (the settled fact that lets the header say "Synced", `adrs.md` S7); this is criterion 51 f's "the document's state shows In sync" |
| "No changes since the last save" (`projectStatus`) | otherwise: a Save wrote edits that still wait to be sent (an offline Save), or nothing waits but the link is not caught up (offline); never "In sync" while offline |

"Not saved yet" never shows for a cloud document (it always has a file or a stored copy).

**Next to the state words** (header line of 0096 5.3, `cloudHeaderWords`, unchanged; "n changes
waiting" counts documents, row of 2026-12-18 reading 1):

| Situation | Header line | Status line | Cues | A trigger |
|---|---|---|---|---|
| online, every edit acknowledged | "Synced, 2 devices" (or "Shared, 3 people") | In sync | none | goes on |
| online, a stroke in flight (under 1 s) | as before the stroke ("Syncing 1 of 6 documents" may show briefly, reading 2) | the previous line stays | none | waits, then goes on |
| online, no acknowledgement after 1 s | as `cloudHeaderWords` gives it, never "Synced" | Unsaved changes | all four | asks |
| offline or refused, edits not saved | "Offline, 1 change waiting" / "Server full, 1 change waiting" / 15.4's word | Unsaved changes | all four | asks |
| offline, after Save | "Offline, 1 change waiting" | No changes since the last save | none | goes on; the edits are sent on reconnect |
| back online, acknowledged | "Synced, 2 devices" | In sync | none | goes on |

The header's "changes waiting" is the open document's own unsent or saved-unsent edits (51 j); the
status line tells which of the two they are.

**Save** keeps its label, glyph, tooltip, chord and place in both builds and is **never dimmed**, also
with nothing unsent **(Proposal: a dimmed Save reads "cannot be saved", and a clean file's Save is not
dimmed today either)**. A press writes this device's file or stored copy now (51 g): the row's line 2
shows the new time and size, the status line reads "No changes since the last save" and "In sync" once
the room has everything. No notice.

**The triggers** (each through the File tab's check as today, `ReplacingKind` of `projectText.ts`;
sentence from `checkSentence`, "<name> has unsaved changes. Save them before you <end>? Discarded changes
cannot be brought back."):

| Trigger | Kind, sentence end | Nothing unsent | Unsent edits |
|---|---|---|---|
| Close (button, Ctrl+W) | `close`, "close it" | closes; the file is brought up to date | the check |
| another document in the tree; Delete of the open document | `switch`, "open another document"; `delete-open`, "delete it" | goes on (Delete keeps its own confirm) | the check |
| a workspace row press (18.3); Open workspace; a recent workspace | `open-workspace`, "open another workspace" | opens | the check |
| New workspace, Create (18.4) | `open-workspace`, "open another workspace" | the making starts | the check; Cancel keeps the form |
| Close workspace | `close-workspace`, "close the workspace" | closes | the check |
| Open..., a dropped file, a file handed over by the system; New | `open` / `handover`, "open another project"; `new`, "start a new project" | goes on | the check |
| Sign in, Restore, Join | `sign-in`, `restore`, `join` as today | goes on | the check |
| window close on the desktop (window button, Ctrl+Q, Cmd+Q, Alt+F4, macOS Quit) | `quit`, "quit" | closes (then `0169`'s job check, unchanged) | the check, Cancel focused, the body and File tab shown as today |
| browser tab close or reload; a WebView reload on the desktop | the page's `beforeunload` | nothing | the browser's own dialog, its own words (the page cannot set them) |

The check for a cloud document is the same Inline confirm (three-button variant, Cancel focused,
Discard `--destructive` ignoring presses for 400 ms, Save Apply look, Escape = Cancel, the same sentence).
Only what the answers act on differs (51 h): **Save** writes this device's file and keeps the edits
waiting to be sent, then the action goes on; **Discard** drops only the unsent edits (back to this
device's last saved or synced content; what the room has is never taken back), then the action goes
on; **Cancel** keeps everything. "Discarded changes cannot be brought back." stays true. If the room
acknowledges every edit while the check shows (the connection came back), the check stays until it is
answered **(Proposal: nothing moves under the pointer that is about to press; Discard then drops
nothing)**.

### 18.15 What the reviewer checks in the app (Frage dfq7 B and Frage ft2d C)

1. Keys step: the box holds exactly two text nodes, "Make a recovery code" and "Not now"; no line,
   no hidden status; the File tab shows no standing text after it.
2. Make's tooltip and `aria-description` are `KEYS_REASON` word for word; a keyboard Create shows the
   tooltip on Make after 400 ms, a mouse Create does not; hover shows it.
3. Keys step focus: Make focused on appear, Tab to Not now and out of the box, Escape = Not now, never
   again for the group; a screen reader reads "Box job, group, Make a recovery code, button, Only this
   browser holds the keys to your documents."; greyed Make: the two-line tooltip, focus on Not now.
4. Online cloud document, edits, "In sync" in the status line: Close, another document, a row press,
   New workspace, Open..., New, Close workspace, the desktop window close and a browser reload each go
   on with no check, no browser dialog, no "*", and `W2` and a reopen show every edit.
5. Online, a run of strokes: no "*", dot or "Unsaved changes" flashes; a press right after a stroke
   goes on without a check.
6. Offline (connection cut, also a full room): an edit shows the four cues at once, the header
   "Offline, 1 change waiting"; every trigger raises the check with the sentence of a file; a reload
   gets the browser's dialog.
7. Offline Save: cues clear, status "No changes since the last save", header still waiting; closing
   asks nothing; on reconnect "In sync" and `W2` shows the edits.
8. Offline Discard: on reconnect `W2` has none of the discarded edits and every edit acknowledged
   before the cut; the check left open while the connection returns stays until answered.
9. Save is never dimmed; a press with nothing unsent changes the row's time and size.
10. A file from Open..., a dropped file, an untitled drawing, a desktop local workspace and an "On this
    device only" workspace: sentence, buttons, cues and status line identical to the build before c1.

## 19. c1b: Start in this browser

Authority: `specification.md` criterion 133 a to f (Frage r6cn A), 31a, 32 d1, d6, d7, 44a, 44e; `adrs.md`
note "2026-12-21, c1b"; ADR 0040 and ADR k68q notes of 2026-12-21. Built from Start over (17.7) and Make a
recovery code (17.3); this section says only what differs. New texts: module
`curvyo-ui-core::start_here_text` (one responsibility: the words of Start in this browser), 19.7.
**(Proposal)** marks a reversible choice of these notes.

**One-line meaning:** Start in this browser makes this browser the first of your devices, linked to your
account, and then offers a recovery code.

**It replaces three earlier sentences.** 17.7's "the only ways a browser founds a group" and 18.4's first
greyed reason now have the exception of 19.1. 17.7's "Lost the founding race" (Link row, Leave my devices)
stays for Start over; here the loser keeps no group (19.6).

### 19.1 Where it sits and when it shows

Account block, browser, at the **Link row's slot** (under the provider line, above Sign out): outline
`Button` **Start in this browser** (`Globe`, the glyph of a browser's device row, full width)
**(Proposal)**. Tooltip and `aria-description`: "Makes this browser the first of your devices." It is the
first Tab stop after the Account heading, which has the focus after a sign-in (14.2).

**Not beside Restore my devices in the same block:** without a group on the account there is nothing to
restore from it, so the Restore entry stays under Add device in My devices (17.1). The slot holds exactly
one of these:

| Account (`GET /api/account`) | This browser in no group | Slot shows |
|---|---|---|
| no group, no old space | yes | **Start in this browser** |
| no group, an old space (state S) | yes | Start with an empty cloud space, Restore my devices (17.7) |
| a group | yes | Restore my devices (17.4) |
| any | no | the Link row or nothing (15.2) |

| State | Start in this browser |
|---|---|
| signed out, login off, desktop, Pages demo, the page's cloud line of 5.2 or 5.3 stands | absent |
| the browser holds a group (criterion 133a; a removed one is none), or its own group is not read yet (`groupKnown`) | absent |
| the browser holds no group but a workspace left from an earlier one | shown as usual **(Proposal)** |
| the account has not answered yet, or its last answer could not be read | absent; it appears with the answer, without focus or announcement. An **open confirm stays**: only an answer that names a group or an old space closes it. So does the button with its line while a not-started line or the other-tab line with its retry stands (19.5) |
| a restore or a Join runs in this tab | absent, as the Restore entry (`restoreOpenerHidden`) |
| another tab of this browser is the device | **greyed** (`aria-disabled`, Tab stop kept), "This device is open in another tab." (`BROWSER_OTHER_TAB`) as tooltip and `aria-description`; the acting function refuses too (17.1). Free, with its own tooltip, as soon as this tab gets the lock |
| offline | not greyed, as Start over: the press says "Not connected. Try again when connected." (19.5) **(Proposal)** |
| a group appears on the account, confirm closed | the row becomes Restore my devices, silently |
| the same, **confirm open** | the confirm closes, Restore my devices takes the slot with `ALREADY_STARTED` under it (19.5), focus on Restore my devices |

**One form at a time (Proposal):** opening this confirm closes an idle Restore form in My devices, and the
other way round; nothing is written by either.

**The greyed reason elsewhere (Proposal; ADR 0040, 19.9 item 1).** While Start in this browser is offered (greyed or
not), **New workspace** (18.4) and **Add device** say in their existing tooltip and description
**"Press Start in this browser in the Share tab first."** (`START_HERE_FIRST`) instead of "Pair this device
from a desktop device first.", which would send the maker to a computer he does not need. **While Restore
my devices holds the slot**, beside Start with an empty cloud space in state S too, they say
**"Press Restore my devices in the Share tab first."** (`RESTORE_FIRST`) **(Proposal, lead, 2026-12-22)**: the
account's devices can all be browsers. In every other case today's words stay (criterion 44a). These two
replace the desktop sentence where 17.1, 17.7, 17.10 and 18.4 give it for a browser in no group. In My
devices the reason stands **directly under Add device**, above Restore my devices, so that it does not read
as a condition of Restore.

### 19.2 The confirm

The press opens the **Inline confirm, start variant** in place of the button (15.2's `LinkConfirm`, with
sentence, label and glyph passed in), no typed name (criterion 133c):

> **Start in this browser? Keycloak asks you to sign in once more. This browser then becomes the first of
> your devices, and only it holds the keys to your documents until you make a recovery code, back up with a
> passkey or add another device.**

**Cancel** (left, `X`, 76px, **focused**) and **Start in this browser** (accent, `Globe`, sized to its
label; the row wraps in 244px as in Start over's confirm). The action ignores presses for 400 ms and a held
key. **Escape** and Cancel close it with nothing sent, focus back on the button.

The press runs the unsaved-changes check (`replaceThen("sign-in")`; its Cancel puts the focus back on the
action, not on the Cancel of the confirm, which is mounted anew when the Share tab returns), then `POST /api/account/found`, then the provider. Meanwhile the action is Busy, the hidden status
says "Opening Keycloak...", and Cancel is `aria-disabled`.

### 19.3 Through the provider and back

1. **Return** `#found=<outcome>&provider=<id>[&wait=<s>]`: read once, then removed; the Share tab opens
   (17.7's way). Every outcome but `done` is a line under the button (19.5), focus on the Account heading.
2. **`done`** founds by itself, without a press: it is the second half of the confirmed act. It does so only
   when the account still has no group and no old space, this browser holds no group, this tab is the
   device, and **the cloud confirms the act** (`POST /api/account/confirmed`, 19.9 item 2), asked last and
   once. The slot shows the button Busy as **"Starting..."**, with **17.7's hold** unchanged: from
   the first render, My devices hidden, until the link is confirmed and the account's answer names the group
   (at most 5 s more).
3. **The code step follows in the same slot** (19.4). The provider line reads "Keycloak · Linked" and My
   devices is back with the own row. No success notice.

**Interrupted.** Nothing resumes by itself on a later visit **(Proposal)**:

| Cut | What exists | The next visit shows |
|---|---|---|
| at the provider, or signed in there but the page never came back | nothing (the route writes nothing) | Start in this browser, from the confirm |
| during "Starting...", before the keys are stored | nothing in this browser or on the account's link; at most an empty group room on the server (19.9 item 4) | the same |
| keys stored, before the link was confirmed | the browser's own group, not linked | b2a's **Link to my account** row (15.2, as 17.7) and My devices with Make a recovery code |
| group linked, during the code step | the group; no code, the shown one is dropped (17.3 "Closed early") | the linked state, Make a recovery code in My devices; the keys step of 18.5 later |

**Retry in the page.** After a founding that failed (19.5, "Not started") the button is the retry. Within
5 minutes of the cloud's confirmation it founds at once, without confirm or sign-in; later it opens the confirm again
**(Proposal; it keeps criterion 133b's 5 minutes)**. Until the keys are stored My devices draws **no group**
(17.5's `groupDrawn`: placeholder row, Add device greyed, Restore my devices offered), so the b4b debt "After
a failed founding the browser shows itself as a device of an unlinked group" is not repeated here; opening
Restore or Join drops the failed attempt **(Proposal)**.

### 19.4 The recovery code step

After `LinkDone{done}` the slot shows **17.3's form at step 1** (`RecoveryCodeForm`, the same hook state with
a place, `where: "account" | "devices"`, as the Restore form has). Same code display, Copy, Save as text
file, sentence, steps, save and refusals; no heading, no line about why. The differences:

- **Step 1's left button is Not now** (`X`, `cloud_list_text::NOT_NOW`) in place of Cancel. Step 2 keeps
  Back and Save code.
- **Escape** is Not now in step 1 and Back in step 2, as Cancel is in 17.3; nothing while saving.
- **Focus** on the code display when the step appears; it is the one focus move of the whole return.
- While it is open, My devices shows **no** Make a recovery code button (one code form in the page); Back up
  with passkey, Add device and the own row are there as usual.
- **Saved:** the form leaves, the slot is empty, the Recovery code row is in My devices, focus on New
  recovery code (17.3). **Not now:** the form leaves, focus on **Make a recovery code** in My devices
  (`recoveryFocusStep`, unchanged): the place the maker finds it later. Nothing is undone, nothing is said.
- **Cannot open** (Make is greyed by a cause of 17.3's table and stays so for 5 s after the link, for example
  the connection dropped): no step; focus on Make a recovery code in My devices, which carries its reason.

**Relation to the keys step (18.5, criterion 44e).** They are two separate offers. Not now here does **not**
set 18.5's per-group flag, so after the first workspace the keys step still appears once. A saved code, a
passkey backup or a second device makes it not appear, by 18.5's own rule. Start over and state S keep their
end state of 17.7 (focus on Make a recovery code, no form).

### 19.5 Refusals

`AlertLine`, assertive once, until the next press. **At the start** under the confirm's action, the confirm
stays, focus stays on the action (the retry). **On the return** under Start in this browser, focus on the
Account heading. Each says what happened, whether anything changed and what to do.

| Case | At the start | On the return | Text |
|---|---|---|---|
| sign-in left | | `incomplete`; `done` the cloud does not confirm (409: a link, a reload, too late) | "Sign-in did not complete. Nothing changed. Try again." |
| sign-in run out (10 minutes) | | `#signin=incomplete`: the cloud no longer knows the act | 14.3's "Sign-in did not complete. Try again.", as for Start over |
| the confirmation could not be asked (no answer, 503) | | `done` | "This browser could not start your devices: not connected. ..." (below); the button is the retry and asks again |
| **this tab is not the browser's device**: another open tab took over while this one was at the provider | | `done`, with no group and no old space on the account; nothing is asked | "This device is open in another tab. Nothing changed. Close the other tab, then try again." (`START_HERE_OTHER_TAB`); the button, greyed until this tab is the device, is the retry: it asks the cloud, without confirm or sign-in within the 5 minutes, and only for the person of the return |
| another person signed in | | `other-account` | "You signed in as another account. Nothing changed. Try again as marc." |
| sign-in not fresh | | `not-fresh` | "Keycloak did not ask for your sign-in again. Nothing changed. Sign out at Keycloak, then try again." |
| provider unreachable | 503 `unreachable` | `unreachable` | "Cannot reach Keycloak. Nothing changed. Try again later." |
| throttled | 429 | `throttled&wait=` | "Too many sign-in attempts from this network. Try again in 4 minutes. Nothing changed." (17.7's) |
| less than 1 MiB of quota left | 409 `full` | `full` | "Your account's storage on this cloud is full: ask your cloud admin for more. Nothing changed." (17.7's, no old space) |
| the cloud did not answer | no answer | | "Not connected. Try again when connected." (`NOT_CONNECTED`) |
| any other answer, a damaged fragment | other | `failed` | "Could not start in this browser. Nothing changed. Try again." |
| **the account has a group by now** | 409 `linked` | `linked`; `done` while the account names a group and this browser is in none (in one: no line, another tab did it) | `ALREADY_STARTED` (19.6) |
| 409 `linked` because of an old space only | 409 | `linked` | no sentence: the account is read again and the slot shows Start with an empty cloud space, focused |
| signed out | 401 | | no sentence: 14.3's signed-out state with "Your sign-in has ended.", as 17.7 |

**Start over** (17.7): when its `done` comes back to a tab that is not the device, "This device is open in
another tab. Close the other tab, then try again." (`START_OVER_OTHER_TAB`) stands under Start with an empty
cloud space; nothing is asked. That button is the way on, without a sign-in, as in state S. The line does not
say that nothing changed: the account's old space is set aside by then.

**Not started** (after `done`; under the button, focus on it, the retry of 19.3):

| Case | Text |
|---|---|
| no connection / no answer in 30 s / the genesis refused | "This browser could not start your devices: not connected. Nothing was linked to your account. Try again." (or "... the server did not answer in time. ..." / "... the cloud could not save it. ...") |
| the keys could not be stored here | "This browser could not store the keys of your devices, so nothing was linked to your account. Allow this site to store data, then try again." |

**Keys stored, link not confirmed:** the Link row (15.2) with its own line, "Could not link: the cloud could
not save it. Try again." or "Could not link: the server did not answer in time.", both with Try again, focus
on Link to my account. The code step does not follow; Make a recovery code is in My devices **(Proposal)**.

### 19.6 The lost race

Two browsers of one account press at once; the loser's `Link` is refused `linked-account`. "Starting..."
holds while this browser deletes its empty group room, drops the group and its keys, and reads the account
again. Then the slot shows **Restore my devices** (its form also has Use a device code, so both ways of
criterion 133e are there), under it `ALREADY_STARTED`, focus on **Restore my devices**:

> **Your account has devices already, so this browser did not start its own. Nothing changed here. Press
> Restore my devices to join them.**

The same sentence and focus serve 409 `linked`, a return that finds a group, and a group that appears while
the confirm is open: one situation, one text. It is true for a group a desktop linked meanwhile. My devices
draws no group at any moment of it, and 15.2's "Ask your cloud admin." is never shown. If the deletion does
not reach the server, the maker sees the same (19.9 item 4). Where the account's answer does not come within
5 s, the line stands alone and the focus is on the Account heading.

### 19.7 Text names

`curvyo-ui-core::start_here_text` (new; provider, account name and reason passed in):

| Name | Text | Where |
|---|---|---|
| `START_HERE` | Start in this browser | button, confirm's action |
| `START_HERE_TOOLTIP` | Makes this browser the first of your devices. | button |
| `start_here_confirm(provider)` | Start in this browser? Keycloak asks you to sign in once more. This browser then becomes the first of your devices, and only it holds the keys to your documents until you make a recovery code, back up with a passkey or add another device. | confirm |
| `START_HERE_INCOMPLETE` | Sign-in did not complete. Nothing changed. Try again. | outcome |
| `start_here_other_account(name)` | You signed in as another account. Nothing changed. Try again as marc. | outcome |
| `start_here_not_fresh(provider)` | Keycloak did not ask for your sign-in again. Nothing changed. Sign out at Keycloak, then try again. | outcome |
| `start_here_unreachable(provider)` | Cannot reach Keycloak. Nothing changed. Try again later. | outcome |
| `START_HERE_FAILED` | Could not start in this browser. Nothing changed. Try again. | outcome |
| `ALREADY_STARTED` | Your account has devices already, so this browser did not start its own. Nothing changed here. Press Restore my devices to join them. | under Restore my devices |
| `start_here_not_started(reason)` | This browser could not start your devices: not connected. Nothing was linked to your account. Try again. (reasons of `start_over_text::NotStarted`); `KeysNotStored`: This browser could not store the keys of your devices, so nothing was linked to your account. Allow this site to store data, then try again. | after `done` |
| `START_HERE_FIRST` | Press Start in this browser in the Share tab first. | greyed New workspace, Add device |
| `RESTORE_FIRST` | Press Restore my devices in the Share tab first. | the same while Restore my devices is in the slot |
| `START_HERE_OTHER_TAB` | This device is open in another tab. Nothing changed. Close the other tab, then try again. | `done` in a tab that is not the device |
| `start_over_text::START_OVER_OTHER_TAB` | This device is open in another tab. Close the other tab, then try again. | the same for Start over |

Reused: `start_over_text::{STARTING, start_over_throttled, start_over_full(false), NotStarted}`,
`account_text::{CANCEL, opening_text, SESSION_ENDED, LINK_STORE_FAILED, LINK_TIMEOUT}`,
`devices_text::{NOT_CONNECTED, BROWSER_OTHER_TAB, BROWSER_CANNOT_START}`, `cloud_list_text::NOT_NOW`, all of
`recovery_code_text`. Tests: the sentences that name a button contain its constant (`START_HERE`,
`RESTORE_MY_DEVICES`).

### 19.8 Keyboard, focus, screen reader; components

| Control | Keys and focus | Name, role, announcement |
|---|---|---|
| Start in this browser | Enter or Space opens the confirm | button, tooltip or greyed reason as `aria-description` |
| Confirm | Cancel focused; Tab: Cancel, Start in this browser; Escape = Cancel | `role="group"` named by the whole sentence (15.2), read once with the focus move |
| Opening the provider | focus stays on the action | "Opening Keycloak..." polite once, `aria-busy` |
| Starting | the page's focus is not moved | "Starting..." polite once, button `aria-busy` |
| Code step | focus on the code display; Tab: Copy, Save as text file, Not now, Next; step 2 as 17.13 | `role="group"` "Make a recovery code", then the list "Recovery code" |
| Refusals | 19.5, 19.6 | `AlertLine` assertive once |

Hit targets 28px (36 coarse); nothing colour-only; `LoaderCircle` static under reduced motion; both themes;
no new token and no new element. **Components:** `StartHereForm` (button, confirm, busy state, line, code
step; in the slot of `AccountBlock`), with `LinkConfirm` taking its words and `RecoveryCodeForm` its place.
The rules extend `lib/startOver.ts` (a third `Act`, `found`), so no second fragment reader or founding loop.

### 19.9 Points for the architect and the product owner, answered 2026-12-22

Answers (architect; items 6 and 7 the lead): ADR k68q and ADR 0040 notes 2026-12-22, `adrs.md` of that day.

| Item | Answer |
|---|---|
| 1 | Taken: the ADR sentence reads "has not used the action and cannot". |
| 2 | Agreed for both ways; closed by the server instead of a mark: the page asks `POST /api/account/confirmed` and founds on `200` only. A `sessionStorage` mark lets a link pass after a cancelled press and fails with storage off. For `#start-over=done` a `409` leaves **no line** (the old space may be set aside, so "Nothing changed" could be false): the account is read and the slot shows what it says, state S's button included. |
| 3 | The nine words as listed; `linked` and `full` at the start and again at the callback; the body is `{}`. |
| 4 | Debt entry "An empty group room can stay after a cut or lost founding". |
| 5 | Not taken: a young session proves no login (an ordinary sign-in may come from the provider's own session and its `auth_time` is not checked). As designed above. |
| 6 | Only "holds no device group" counts (Proposal). Premise corrected: a browser cannot join by invitation; the workspace is left from an earlier group. |
| 7 | "add another device" stays; criterion 133c says it too. |

The points as they were raised:

1. **Greyed reason (PO, architect).** Criterion 44a keeps "Pair this device from a desktop device first." for
   a browser that has not used Start in this browser **and cannot**; the ADR 0040 note keeps it for one that
   "has not used the action". 19.1 follows the criterion. Proposal: the ADR sentence gets "and cannot".
2. **A crafted link founds a group (architect).** The route writes nothing and the browser founds on `#found=done`
   alone, so a link to `https://cloud.lan/#found=done` opened by a signed-in maker without a group would found
   one with no confirm and no fresh sign-in, against 133b and c. Proposal: the press leaves a one-time mark in
   this tab's `sessionStorage` (5 minutes, consumed on the return); `done` without it is `incomplete`. The
   built `#start-over=done` has the same gap (`returnStep` asks only for no group) and can take the same mark.
3. **Outcome words (architect).** The note names `#found=<outcome>` without the list. Needed: `done`,
   `other-account`, `not-fresh`, `full`, `linked`, `unreachable`, `incomplete`, `throttled`, `failed`, with
   `linked` and `full` checked again at the callback (minutes can pass at the provider). The route's body
   `{"name"}` has no typed name behind it (133c): Proposal, an empty object; else the page sends the account's name.
4. **An empty group room can stay (architect).** A cut after the genesis, or a loser whose `DeleteRoom` does not
   arrive, leaves a room charged to the account that no browser knows. The screen is right in both cases.
   Proposal: a debt entry beside "The losing browser's group room stays a current room of the account".
5. **Two sign-ins in a row (architect).** The first-start maker signed in moments ago and is sent to the
   provider again. Where the session's own sign-in is younger than 5 minutes, criterion 133b is met already.
   Proposal: the route may then answer "fresh" without a location, the page founds at once and the confirm
   drops its second sentence. Default if not taken: as designed above.
6. **"And no workspace" (PO).** Criterion 133a hides the action in a browser that joined someone's shared
   workspace by invitation, with no reason shown, though founding does not touch that workspace. Built as
   written. Proposal: only "holds no device group" counts, as for Start over.
7. **"A desktop device" (PO).** Any added device holds the keys (ADR 0040, A7), so the confirm says "add
   another device", not 133c's "a desktop device".

No question for the customer.

### 19.10 Review checklist (c1b)

1. Fresh account, fresh browser: the button at the Link slot, tooltip, Tab right after the heading; Restore
   my devices under Add device; no other text added to the block.
2. Absent: login off, signed out, desktop, account unanswered (block `GET /api/account`), in a group, state S,
   a second browser once the account has a group. Greyed in a second tab, with its reason.
3. New workspace and Add device name Start in this browser while it is offered, Restore my devices while that is
   in the slot, and the desktop sentence else; in My devices the reason is directly under Add device.
4. Confirm: the sentence, Cancel focused, a double press does nothing, Escape and Cancel put the focus back
   and send no request; the row wraps at 244px; the unsaved-changes check and its Cancel.
5. Every row of 19.5 at the start and on the return, word for word, with its focus; `#found=done` and
   `#start-over=done` typed into the address found nothing, also right after a sign-in left at the provider.
6. `done`: "Starting..." from the first render, no flash of the button, the Link row or My devices; then the
   code step, focus on the code, "Linked", one own row; no old cloud space row.
7. Code step: Not now and Escape in step 1, Back and Escape in step 2, Save; the focus afterwards; no second
   Make button while it is open; the row after Save.
8. Not now, then the first workspace: the keys step appears once. With a saved code: it does not.
9. Cut at each row of 19.3's table (close the tab, kill the server): the next visit as listed; the retry
   inside and after 5 minutes; Restore my devices usable after a failed start. With a second tab open: the
   other-tab line on the return, and the retry after closing that tab.
10. Two browsers at once: one group on the account; the loser shows Restore my devices with the line and the
    focus, never a device row, a Link row or "Ask your cloud admin."; its form restores by a device code.
11. A group linked elsewhere while the confirm is open (focus the window): the confirm closes with the line.
12. Keyboard-only run from sign-in to the first workspace; a screen reader for confirm, "Starting...", code
    step and refusals; coarse targets; reduced motion; both themes.

## 20. c2: open one document, thumbnails, keep on this device

Authority: `specification.md` criteria 41 (the tagged-room half), 46, 47, 48, 52, 53, 54 (workspaces,
documents, thumbnails), 55, 64, 65, 103; `plan.md` C2.1 to C2.5 and "From the architect's c1 review 3, for
c2" items 3 and 7; ADR 17n3 decisions 1 to 4, 8 and 9 and its notes of 2026-12-17 (a workspace row reads
only `summaries`, a document row only the list replica; `thumb` is c2's); `adrs.md` note 2026-12-17 (slice c
pre-build pass). Built on section 18 (the cloud section, its rows and states, 18.14's "unsent") and
`specs/0095-workspace` ux-notes 3 (the tree, its row states, **Download again**). The customer decided on
2026-12-22 that c2 and c3 ship in **one PR**; section 21 (c3) sits in the same cloud section. New texts:
module `curvyo-ui-core::cloud_open_text` (one responsibility: the words of getting a cloud document onto
this device), 20.12. **(Proposal)** marks a reversible choice of these notes.

**One-line meaning:** in a browser, a cloud document comes onto this device when it is opened, or when its
workspace is kept, and stays while there is room.

**Build split.** Nearly everything new is the browser's. A desktop holds every document of its synced
workspaces as files (ADR 17n3 decision 4, unchanged), so on the desktop c2 adds only: the thumbnail is also
sealed and sent at each save (20.5), the "Not in sync" way out (20.8), and the virtualised workspace list
(20.5).

**Met by c1 already, nothing new to design:** workspace rows read the group's summaries (criterion 45a), so a
fresh browser lists its workspaces without opening a single workspace room (the first half of 47 and 65's
"names first"); every state word of the section (18.2); offline Save (18.6); Download a copy (18.6); "In the
cloud" in the tooltip and name (18.3); the marker search over names and registers (criterion 55, c1 part).

**What c2 does not show:** no thumbnail on a workspace row (18.3), no notice after an opening, a keep or an
eviction, no count of what is on this device, no "on this device" word on a row (20.3), no progress number
for a workspace's list (it is small), no download control per document, nothing new in the desktop's
cloud section.

### 20.1 Where things live

| Surface | c2 shows | Build |
|---|---|---|
| Cloud section, workspace rows (18.3) | "Receiving..." while a pressed workspace's list arrives; "Not available offline" (greyed) for a workspace whose list is not here while its room cannot be reached; "Receiving 7 of 20" while a kept workspace arrives; virtualised (criterion 48) | browser; virtualised in both |
| Cloud section, under the workspace list | an `AlertLine` when a workspace could not be opened (20.2) | browser |
| Workspace section header (0095) | **Keep on this device** in the slot the desktop's Recent workspaces toggle has (20.4); the header line "Receiving 7 of 20" while a kept workspace arrives | browser |
| Workspace tree, document rows (0095) | the thumbnail from the cloud (20.5); "Receiving 1.2 of 3.4 MB" with **Cancel** while it is received (20.2); "Not available offline" (20.3); "Not in sync" with **Download again** (20.8) | browser; thumbnail sending and Not in sync both |
| Save to cloud form (18.6) | a workspace whose list is not here and whose room cannot be reached is a disabled option "Not available offline" | browser |
| Share tab, My devices, own browser row | the existing storage line, now with the 500 MB cap (20.6) | browser |
| Server console | the format 4 migration lines (20.9) | operator |

### 20.2 Opening a document that is not on this device (criterion 47)

**Rule: the bytes first, then the switch (Proposal).** A press on a document that is not on this device
starts receiving it; what is open stays open and usable; when the document is complete it opens through the
same path as any opening (the File tab's check of 18.14). Why: an empty canvas under a document's title while
bytes arrive is a state the editor does not have, and a cancelled or failed opening then leaves the maker
exactly where he was. **Nothing opens over new work** (below).

**What starts an opening** (one at a time; a new one cancels the running one):
- a document row of the tree (click, Enter);
- a Recent row (21.3);
- a workspace row (18.3): its list first (next paragraph); then the workspace opens as in 18.3, and when its
  most recently changed document is not here the workspace opens with **no document open** (c1's state after
  Close: the empty project under the workspace's header) and that document is received in its tree row;
- **Duplicate** of a document that is not here: received first (same row state), then duplicated. **As built
  (c2 stage 3c, Proposal kept by the stage 3 leftovers):** Duplicate is greyed on a row that is not here, with the
  reason `cloud_open_text::not_here_reason(name)` ("Lid is not on this device. Connect to open it.") as its tooltip
  and description; the maker opens the document first. Why: a duplicate that waits for bytes is a second opening
  with its own Cancel, which 20.2 does not design.

**A workspace's list.** A press on a workspace row whose list is not on this device fetches it first (one
room, a few KB). The row stays as it is for 300 ms (`RECEIVING_DELAY_MS`, a named constant **(Proposal)**),
then its line 2 reads "Receiving..." (`workspace_tree_text::RECEIVING_TEXT`, 0095's word) and the row is
`aria-busy`. When the list is here, 18.3's opening runs (the check for unsent edits, then the switch). A
fetched list stays on this device (20.6), so this wait happens once per workspace per browser.

**The document row while it is received** (the tree row and, if shown, the Recent row of the same document,
21.2; nothing else on the panel changes):

| Part | While receiving |
|---|---|
| Line 2 | after 300 ms: "Receiving 1.2 of 3.4 MB" (`receiving_part(done, total)`, sizes by `cloud_storage_text::size_text`); "Receiving..." while the total is not known (20.13 A1) |
| Action slot | 0095's `StateButton` **Cancel** (24px outline text button, accessible name "Cancel opening Lid"), in place of Duplicate and Delete, shown without hover, reached with Right as a cell |
| Row | `aria-busy="true"`; the thumbnail stays; the open document keeps the open-row look |
| Screen reader | the hidden status "Receiving Lid..." (`receiving_status(name)`), polite, once, when line 2 first changes; nothing per step |

**Done:** the document opens through the File tab's opening path; the check appears only if it would appear
for that press now (18.14: a cloud document whose room has every edit goes on without a question; a file
project with unsaved changes asks). **Nothing over new work:** when the open project is a workspace's empty
project (the workspace-row case above) and the maker drew in it meanwhile, the received document does not
open by itself; its row returns to its normal look and opens at the next press, from this device. **Focus:**
still on the pressed row (keyboard press): it stays there, as 0095 3.1 does after a keyboard open; on the
canvas or the page body: the canvas; anywhere else: where the maker put it **(Proposal: a late arrival never
pulls the focus out of a field)**. No notice.

**Cancel** (the button, a press on another document row, Close workspace, another workspace): the transfer
stops, line 2 returns to the time, the open project is unchanged, the focus stays on the row. What arrived is
dropped **(Proposal, 20.13 A5)**. No line, no status.

**Not opened** (the connection dropped, no answer in 30 s, this browser's storage refused the write after
eviction, the server refused): line 2 returns to the time; the tree's action slot shows 0095's alert (8 s,
`role="alert"`, `--field-invalid`): "Lid was not opened: the connection was lost." (`not_opened(name,
reason)`); the row is the retry. A workspace list that could not be fetched: one `AlertLine` under the
workspace list with the same function and the workspace's name ("Box job was not opened: ..."), until the
next press; the focus stays on the row.

**A document that is here** (opened before, or of a kept workspace) opens as in c1, from this browser's
storage, without waiting, also offline (criterion 52).

### 20.3 On this device; Not available offline (criterion 52)

**On this device** is not written on a row **(Proposal; the reading of 18.10 P2 again: the usual case has no
word, the exception has one)**. It is in the accessible name of a document row (", on this device",
`ON_DEVICE_NAME`) and in the tooltip and name of a workspace row whose documents are all here (" · On this
device"); the kept mark is 20.4's.

**Not available offline** is the exception, a row state (0095's rule: a second line in place of the time,
always text), shown only for what is not here and only while this device cannot reach that room (the section
shows one of its state words: Offline, Login required, Sign in again, Account disabled, Needs a newer Curvyo,
Address must change, Deleted on the server):

| Row | Looks | A press | Reason (tooltip and `aria-description`) |
|---|---|---|---|
| tree document row | line 2 "Not available offline" (`NOT_AVAILABLE_OFFLINE`); thumbnail as last fetched, else the placeholder; Delete, rename and move stay (they are list changes and sync later); Duplicate `aria-disabled` with the reason | nothing opens; the action slot shows the reason as a status for 3 s (0095's "Cannot be read" behaviour) | "Lid is not on this device. Connect to open it." (`not_here_reason(name)`, the one text of criterion 52 d, offline and refused alike; the section's state line names a refusal's cause) |
| workspace row whose list is not here | line 2 the same word; c1's `greyed` (`aria-disabled`, 40 percent, roving focus and Tab stop kept) | nothing; the focus stays | "Box job is not on this device. Connect to open it." |
| Recent row (21.2) | the same word; `aria-disabled` | nothing | the document's sentence |
| Save to cloud's workspace list | disabled option | | the workspace's sentence |

The tree row is not dimmed, because its list actions still work. When the room is reachable again the word
leaves in the same frame; nothing opens by itself.

### 20.4 Keep on this device (criterion 53)

**Where:** browser only, the Workspace section's header (0095), in the slot of the desktop's **Recent
workspaces** toggle, which the browser has not shown since c1 (18.1): New document, New folder, **Keep on this
device**, Close workspace. `ToggleButton` look "icon" (`docs/ui-elements.md` §6), `HardDriveDownload` 16px,
`aria-pressed`, tooltip and name "Keep on this device" (`KEEP_ON_DEVICE`) in both states (§6: the name does
not change). Absent for a workspace "On this device only" (nothing to fetch).

**On** (acts at once, no confirm): every document of the workspace is received, and so is every later one
(ADR 17n3 decision 4: all its tags). The header line and the workspace row's line 2 read "Receiving 7 of 20"
(`devices_text::sync_state_text(SyncState::Receiving)`, 0096's word, counting documents), then the usual
header words; the 300 ms delay of 20.2 applies. Offline: the mark is set at once and the receiving starts when
the room is reached. Storage full on the way: criterion 37's existing alert (`browser_storage_full_text`);
the mark stays and the rest arrives once there is space (next start, or another Keep switched off).
**Greyed** (`aria-disabled`, reason as tooltip and description): "This device is open in another tab."
(`BROWSER_OTHER_TAB`).

**Off** (at once, no confirm): nothing is deleted; the documents fall under 20.6's rule like any opened one.
After a mouse press the focus goes to the canvas (§6).

**The mark** (criterion 53's "marked"): the pressed toggle while the workspace is open; on its workspace row
the tooltip gains " · Kept on this device" and the accessible name ", kept on this device" (`KEPT_TOOLTIP`,
`KEPT_NAME`), in place of " · On this device". No word on the row's surface **(Proposal, as 20.3)**.

### 20.5 Thumbnails (criteria 46, 48, 64, 65)

**Made at save, both builds:** where the editor writes the document's file (Save, or the close's write of
18.14), the container's own `thumbnail.png` (160 x 112, ADR 0084) is also sent sealed as the document's blob,
byte for byte when at most 16 KiB, else redrawn at 80 x 56, else none (ADR 17n3 note 2026-12-22, which
corrects the spec's 112 x 80). Nothing to see; a save that makes none (an older build) leaves the previous
blob or none.

**Shown in** the existing 40 x 28 slot of the tree's document row (0095) and the same slot of a Recent row
(21.2). Browser: from the sealed blob; desktop: from the file, as today. **Placeholder first:** `FileText`
16px in the slot, whose size is fixed, so a thumbnail filling in moves no row (criterion 46). **Fetched with
the list** (Frage 1hhm, default **B**, 20.14): right after a workspace's list has arrived, every thumbnail it
names is asked for in tag order, at most 64 per request, independent of scrolling; once here a thumbnail is
kept (20.6) and asked for again only when the list's `thumb` hash changes. Rows fill in as their pictures
arrive, whether on screen or not; drawing stays virtualised (0095's tree). **Slow connection** (criterion
65): the names come with the list, the rows are usable at once, thumbnails follow. **Changed elsewhere:** a
newer thumbnail (20.13 A8) replaces the image in place once decoded; the old one stays until then, never a
flash to the placeholder. **Never an error** (criterion 46 d): no blob, a blob that does not open, names
another document, whose hash differs from the list's, that is not a PNG or is over 16 KiB, or a failed fetch:
the placeholder, with no error, mark or retry control. Thumbnails stay `aria-hidden` (0095). Under Frage 1hhm
**A**, only this paragraph changes: see 20.14.

**Workspace rows** keep the folder glyph (18.3). The workspace listbox is virtualised with the tree's rules
(at most 60 row elements plus the focused one; roving focus and type-ahead unchanged), as 18.8 announced for
c2.

### 20.6 What stays on this device; the storage line (criteria 52, 53)

Nothing of this is on the surface; it decides what 20.3 shows.
- **Kept:** the documents opened on this browser, least recently opened leaving first, while together they
  stay under 500 MB (ADR 17n3 decision 4). **As built (c2 stage 3c, Proposal kept by the stage 3 leftovers):**
  while a workspace is open none of its documents is evicted, not only its open document: its link holds the
  documents it fetched and would write their next records into a missing file. Since architect review 3 the
  same holds for every workspace with a link on this page (a background link after Close workspace or a switch). Eviction runs after an opening,
  after Keep off and after every write that grows the store. **Never evicted (Proposal, 20.13 A5):** the open document, a
  document with an unsent or saved-but-unsent edit (18.14), a document of a kept workspace, a workspace's
  list, thumbnails (at most 16 KiB each).
- **An eviction is silent:** no notice; nothing changes on a row while the room is reachable; offline the row
  reads "Not available offline".
- **The storage line** (criterion 52's "shown in the Sync block"; there is no Sync block since `0105`, see
  11.5): the own browser row's existing line in My devices (`devices_text::browser_storage_text`, 0096
  criterion 37), "Stored 120 MB of 500 MB on this device: Box job, Poster.": the second number is the cap, or
  the browser's own quota where that is smaller **(Proposal)**; the names are the workspaces of which anything
  is here. Kept workspaces count in the first number, so with them above the cap the line reads "Stored 620
  MB of 500 MB on this device: ..." (true: Keep wins over the cap); no further text.

### 20.7 Site data cleared (criterion 54)

Nothing new to press: the maker restores as in 17.4 to 17.6, or pairs. Afterwards the section lists every
workspace at once (summaries, no connection to any workspace room), Recent comes back from the group room with
its names (21), a workspace's document list and thumbnails arrive when it is opened (20.5), and documents come
onto the device when opened (20.2); every document that had synced has its earlier content. **This replaces
18.3's "Receiving 7 of 20 (a browser after a restore or pairing)":** from c2 a restored or paired browser
receives no workspace in full; in the browser "Receiving 7 of 20" belongs to a kept workspace only (criterion
54 a; on the desktop it stays the arrival of 18.10 A6). Edits that had not
reached the room are gone with the site data; the warning is what already showed while they waited, the four
dirty cues and "Offline, 1 change waiting" (18.14) or "Sign in again" (15.5); no new text (20.13 P5).

### 20.8 A change that never applies: Not in sync (plan, c1 review 3, item 3)

Today a record the open document cannot take is retried every 2 s and the header says "Syncing" for good.
From c2, both builds: after 60 s of retries (`STUCK_AFTER_MS`, **Proposal**) that document's tree row shows the
state **"Not in sync"** (`NOT_IN_SYNC`, line 2) with the tooltip and description "A change from another
device could not be applied here." (`NOT_IN_SYNC_REASON`), and in its action slot 0095's existing **Download
again** (`StateButton`, name "Download Lid again"): it fetches that document's stream again from its snapshot
(`Fetch`), line 2 reading "Receiving..." meanwhile. The document stays open and editable; nothing of this
device is dropped. If the record still does not apply, the state returns after the next 60 s.

**The workspace header** (answered, 20.13 A9): a stuck document leaves the "Syncing n of m" count, and the
header takes the first state that holds in this order: Offline / Server full / Server cannot store (with "n
changes waiting"), then "Syncing n of m documents", then **"Not in sync"**, then "Synced, n devices". It never
says "Synced" while a document is stuck. The same word is the workspace row's state while it holds (c1's row
states, 18.3).

### 20.9 Old apps and the server's upgrade (criteria 41, 103)

**Criterion 41, the tagged half** (ADR 17n3 note 2026-12-22: protocol 5; a room is tagged once it holds a
tagged record, snapshot or blob): an app of protocol 1 to 4 (every build up to c1b) is refused `protocol` in a
tagged room, also on a connection already open when the room becomes tagged. The current app has its state
word and sentence already (15.4: "Needs a newer Curvyo", "This cloud requires a newer Curvyo."), and its open
documents, local copies and unsent edits stay. A build of c1b or older shows its own text for the refusal
(15.4 "Old app"); the group room and untagged rooms keep working for it. A version 5 app on a protocol 4
server works as c1 does and shows nothing new.

**Criterion 103, operator text** (ADR rz9m note 2026-12-22: format 4 rewrites no file; only the marker
changes; no copies, no `pre-migration/`). The start prints the line `opened_line` already has, unchanged:

```
data directory migrated from format 3 to format 4: only its marker was rewritten
```

A format 1 or 2 directory reaches 4 the same way, with the same line naming its format. A directory of a newer
format: 4.2's refusal, naming both formats ("... written by a newer Curvyo cloud (format 5). This server reads
up to format 4. Nothing was opened. ..."), exit code 2. No copy line and no downgrade line in the console: the
guide says that before the first tagged write the marker can be set back to 3 (with its command and check),
and afterwards only a copy of the data directory the operator took before the upgrade brings it back (criterion
103 d).

### 20.10 The states of the File tab (c2 additions; 18.7 for the rest)

| State | Browser | Desktop |
|---|---|---|
| Fresh browser after a restore or pairing | rows at once; no row "Receiving"; a press opens list, workspace, then its newest document (20.2) | not a case |
| Online, a document not here | normal row (time, thumbnail); a press receives it | not a case |
| Offline, or the room refused (15.4) | 20.3 for what is not here; everything here opens | unchanged |
| A kept workspace | toggle pressed; "Receiving 7 of 20" until complete | no toggle |
| Another tab is the device | rows here open; a press on one not here, Keep and Download again `aria-disabled` "This device is open in another tab." | not a case |
| Quota full (7.2) | opening and thumbnails work (reads); a thumbnail the room refuses is dropped silently, the save's own state shows | the same |
| Signed out, optional cloud or linked group | works (15.0) | works |
| No cloud, no group, two clouds | as 18.7 | as 18.7 |
| A record that does not apply | "Not in sync" with Download again (20.8) | the same |

### 20.11 Keyboard, focus, screen reader; components

| Control | Keys and focus | Name, role, announcement |
|---|---|---|
| Tree document row, not here | Enter opens (20.2); Right to its cells | name gains nothing online; ", not available offline" while 20.3 applies |
| Receiving row | Right to **Cancel**, Enter or Space presses it; the focus stays on the row | `aria-busy`; "Receiving Lid..." polite once; Cancel "Cancel opening Lid" |
| Not opened | the focus stays on the row | action-slot alert, assertive once |
| Workspace row, list arriving / not available | as 18.8; a greyed row keeps the roving focus | `aria-busy` / `aria-disabled` with the reason as `aria-description` |
| Keep on this device | one Tab stop in the header; Enter or Space toggles; mouse: focus to the canvas | button "Keep on this device", `aria-pressed`; greyed: reason as `aria-description` |
| Not in sync | Right to Download again | state in the row name: "Lid, document, not in sync" |
| Thumbnails | not stops | `aria-hidden` |

Hit targets 24px cells as 0095 (36 coarse), 28px header buttons (36 coarse). Nothing colour-only. Reduced
motion: no spinner is added (the text is the progress). Both themes: existing tokens only. **Components
reused:** 0095's tree row, `StateButton`, `Thumbnail`, action slot and its alert, the header icon buttons;
`ToggleButton` (§6); c1's `CloudSection` rows with `greyed`; `AlertLine`; the tree's virtualising
(`rowWindow`) for the workspace listbox. **New:** none; the hooks `useCloudOpen` (one opening at a time, the
delay, cancel) and `useKeepOnDevice` (Proposal names). Into `docs/design-system.md` when built: the cloud
sections row gains Keep on this device, Not available offline, the receiving row and the thumbnail source.

### 20.12 Text names

`curvyo-ui-core::cloud_open_text` (new; names, sizes and causes passed in):

| Name | Text | Where |
|---|---|---|
| `receiving_part(done, total)` | Receiving 1.2 of 3.4 MB | row line 2 |
| `receiving_status(name)` | Receiving Lid... | hidden status |
| `CANCEL`, `cancel_opening(name)` | Cancel / Cancel opening Lid | the row's button, its name |
| `not_opened(name, NotOpened)` | Lid was not opened: the connection was lost. (/ the server did not answer in time. / this browser's storage is full. / the server refused it.) | action slot alert; under the workspace list |
| `NOT_AVAILABLE_OFFLINE` | Not available offline | row state |
| `not_here_reason(name)` | Lid is not on this device. Connect to open it. | tooltip, description, action slot |
| `ON_DEVICE_NAME`, `ON_DEVICE_TOOLTIP` | , on this device / · On this device | row name; workspace row tooltip |
| `KEEP_ON_DEVICE` | Keep on this device | toggle |
| `KEPT_NAME`, `KEPT_TOOLTIP` | , kept on this device / · Kept on this device | workspace row |
| `NOT_IN_SYNC`, `NOT_IN_SYNC_REASON` | Not in sync / A change from another device could not be applied here. | row state, its tooltip; `NOT_IN_SYNC` also the header's and the workspace row's state (20.8) |

`cloud_list_text::row_tooltip` and `row_name` take the place on this device as one more argument. Reused:
`workspace_tree_text::RECEIVING_TEXT`, `devices_text::sync_state_text(Receiving)`, `browser_storage_text`,
`browser_storage_full_text`, `BROWSER_OTHER_TAB`, `cloud_storage_text::size_text`, 0095's "Download again" and
"Download Lid again" (TypeScript today). The operator lines of 20.9 live in `curvyo-sync-server`
(`opened_line`), not in `curvyo-ui-core`. Tests: every sentence that names a button contains its constant.

### 20.13 Cannot be designed as written: answered 2026-12-22

Answers: the architect (`adrs.md` "answered 2026-12-22", ADR 17n3 notes 2026-12-22 "answers") and the product
owner (criteria 41, 46 to 50, 52 to 54, 59 and 103 reworded, rows of 2026-12-22 in "Changes to accepted
decisions"). Each is **(Proposal)** unless a customer question is named. The text above is written to them.

| Item | Answer |
|---|---|
| A1 the total of "Receiving 1.2 of 3.4 MB" | progress is `min(done, bytes)` of the list's `bytes` register, held at the total until the fetch's `Pong`; a room counts as converted once its list's tag delivered a tagged snapshot or record; unconverted, or no `bytes` register: "Receiving..." with no numbers (criterion 47 c) |
| A2 when a list is fetched | at the first press on its workspace row, an opening from Recent into it, or Save to cloud's pick of it; then kept; live connections only for the open and the kept workspaces; decision 3's "the File tab reads every list" is withdrawn |
| A3 the opening sequence | confirmed: receiving runs outside the project gate; the switch takes the gate when complete and 18.14's check runs then |
| A4 a c1 build in a tagged room | protocol 5; a tagged room refuses protocol 1 to 4 (criterion 41 a to f), 20.9 |
| A5 eviction | the open document, unacknowledged changes, kept workspaces' documents, every list and every thumbnail are never evicted (criterion 52 b); Cancel drops the partial stream (47 d) |
| A6 a browser that held whole workspaces | every stored document counts as opened at its stored `modified`; none is kept (52 e) |
| A7 an offline press | confirmed: nothing is queued |
| A8 `thumb` | `SHA-256(png)[0..16]`; a cached picture is kept while the hash matches |
| A9 Not in sync and the header | changed: the stuck document leaves "Syncing n of m"; header order Offline / full / store, then Syncing, then Not in sync, then Synced; never "Synced" while one is stuck (20.8) |
| A10 thumbnails near the view | outside Frage bk1e A (which documents sit together in the sealed tree would show); customer question Frage 1hhm, 20.14 |
| P1 criterion 48 | reworded: two lists (200 workspaces at most 60 row elements, no connection per workspace; a workspace of 200 documents). Its thumbnail half is written for Frage 1hhm A; see 20.14 |
| P2 criterion 47 | reworded: the 2 s and 1 MB start at the press on the workspace row, after unlock |
| P3, P4 criteria 52, 53 | reworded as these notes read them (tooltip and name; the storage line; the pressed toggle) |
| P5 criterion 54 | reworded: the existing cues and words are the warning; no new text |

### 20.14 For the customer, through the lead: Frage 1hhm (CLOUD-THUMB-FETCH)

The question is the architect's (A10); its id is 1hhm. Fetching thumbnails only for the rows near the view
would let the cloud see which documents a browser scrolls past together, so which ones sit side by side in the
sealed tree, which Frage bk1e A did not allow.

- **A:** near the view: the thumbnails of the rows on screen plus 10, asked for after the list rested 100 ms
  (criterion 48 b as written). The cloud learns which documents' thumbnails a browser looked at and when.
- **B:** with the list: every thumbnail of a workspace right after its list, in tag order, at most 64 per
  request; the cloud learns nothing new; each thumbnail costs at most 16 KiB once per browser (a workspace of
  200 documents up to 3.2 MB at its first opening, then only changed ones).
- **C:** B up to 64 documents in a workspace, A above.
- Recommendation **B**; **default B**, and these notes are designed for B (20.5).

**What A would change in these notes:** only 20.5's "Fetched with the list" paragraph (it becomes: the rows on
screen plus 10, after the list has rested 100 ms, `THUMBNAIL_REST_MS` of 0095), the Recent rows' placeholder
rule of 21.2 (unchanged in effect: a Recent row's picture still waits for its workspace's list), and checklist
item 9 of 20.16. Criteria 47 b, 48 b and 54 b are worded for A ("the thumbnails of the rows in view"); under B
the product owner rewords them to "every thumbnail of the workspace, after its list".

### 20.15 Open UX questions (each with a default)

- **CLOUD-OPEN-ORDER:** bytes first, the old document stays open until the new one is complete (20.2) / the
  switch first with an empty project while it arrives. Default: bytes first.
- **CLOUD-RECEIVING-DELAY:** progress shown after 300 ms / at once. Default: 300 ms (no flash for small
  documents).
- **CLOUD-KEEP-PLACE:** Keep on this device in the Workspace header (20.4) / the Share tab's Workspace block.
  Default: the header (it is about this device's copy, not about sharing).
- **CLOUD-ON-DEVICE-WORD:** "on this device" only in tooltip and name (20.3) / a word or glyph on every row
  held here. Default: tooltip and name.
- **CLOUD-STORAGE-LINE:** the existing line with the cap as its second number (20.6) / a second line for the
  cap. Default: one line.

(Frage 1hhm is the customer's, 20.14, not a UX question.)

### 20.16 Review checklist (c2)

1. Fresh browser after a restore: workspace rows at once, no "Receiving" on any; Recent back (21); the network
   log shows no workspace room opened before a press.
2. Workspace press: list "Receiving..." only after 300 ms on a throttled link; the workspace opens with its
   newest document; when that is not here: empty project, the tree row receiving with Cancel; drawing in the
   empty project meanwhile, then the arrival: nothing replaces the drawing.
3. Tree press on a document not here: line 2 progress, Cancel as a cell (Right, Enter), mouse Cancel; the old
   document stays editable; done: the switch, the check only where 18.14 asks; focus rules of 20.2 (keyboard on
   the row, mouse on the canvas, a field keeps it); a second press elsewhere cancels the first.
4. Criterion 47 numbers: one document of 20 at 15 percent or less, the other 19 not fetched; Cancel stops the
   transfer.
5. Each "not opened" cause word for word; a list that failed: the `AlertLine` under the list.
6. Offline (and each refused state): rows not here read "Not available offline", the reasons word for word;
   tree row keeps Delete and rename, Duplicate greyed; workspace rows greyed; everything here opens.
7. Keep on this device: toggle in the header, pressed state, "Receiving 7 of 20" on header and row, offline
   press, storage-full alert, off at once; the tooltip and name of the kept row; never evicted.
8. Eviction over 500 MB: silent; never the open document, unsent edits, kept workspaces; the storage line's
   numbers and names.
9. Thumbnails: placeholder first, no row moves; every thumbnail of the workspace asked for right after its
   list, in tag order, at most 64 per request, none again unless its hash changed (Frage 1hhm B); a 1 Mbit
   link: names first, the tab usable; a change on another device swaps in place; a save from an older build: the
   placeholder; the packet capture shows no PNG header (criterion 64).
10. 200 workspaces: at most 60 row elements, roving focus, type-ahead, Home and End.
11. Not in sync: after 60 s the state and Download again; the document stays editable; the header reads "Not
    in sync" (never "Synced") unless Offline, full, store or Syncing ranks above it.
12. Another tab; two clouds on the desktop; the desktop unchanged apart from thumbnails being sent and Not in
    sync.
13. Criterion 41: a c1b build against a tagged room, also one connected when the room becomes tagged; the
    current app's state word and sentence; its work unchanged.
14. Server start on a format 3 directory: the one "only its marker was rewritten" line, no copies; a newer
    directory refused naming both formats, exit code 2.
15. Keyboard-only run; screen reader names and the one status; coarse targets; 244px with long names; both
    themes.

## 21. c3: Recent

Authority: `specification.md` criteria 49, 50, 54 (Recent), 59, 61 (Recent), 63 (Recent), 66 (a cloud's
Recent holds only its documents); `plan.md` C3.1 to C3.4; ADR 17n3 decision 5 and its note of 2026-12-17 (the
desktop's `recent-documents.toml` is never read into, merged with or uploaded to the cloud's Recent); Frage
khmq **A** (answered 2026-12-21: two lists side by side; the browser shows only the cloud's);
`specs/39n4-recent-documents` ux-notes (row, header, Clear list, keyboard: reused). Ships in one PR with c2
(section 20). New texts: module `curvyo-ui-core::cloud_recent_text` (one responsibility: the words of a cloud's
Recent), 21.8.

**One-line meaning:** Recent lists the cloud documents you opened last, the same on each of your devices; only
your devices can read it.

**Two lists, never mixed** (khmq A): the desktop's Recent of 39n4 stays exactly as it is (place, rows, Clear
list, ten entries, this computer's files, never sent, never read into the cloud's); each cloud section gets
that cloud's Recent; the browser shows only the cloud's. A synced document can be in both on a desktop.

**What c3 does not show:** no count, no empty text (hidden while empty, as 39n4), no "opened on <device>", no
notice after Remove, Clear list or the setting, no Recent outside its cloud section, no other maker's
openings (criterion 63), nothing on a device in no group.

### 21.1 Where it sits and when it shows

Inside each cloud section (18.2), between Save to cloud... (with its open form) and the workspace list: 1
heading, 2 state line, 3 full lines, 4 Save to cloud..., 5 the open form, **6 Recent**, 7 the workspace list.
While Recent shows, the workspace list gets a 12px semibold caption **"Workspaces"**
(`cloud_list_text::WORKSPACES_CAPTION`) **(Proposal: without it the workspace rows read as more of Recent)**;
without Recent there is no caption (18.2).

**Shows when** this device is in a device group, the group's "Keep a recent list" is on (21.5), and at least
one entry of this cloud can be shown. Otherwise absent, with no trace.

**Which entries** (criteria 49, 63, 66): the group's one Recent (sealed in the group room), newest opened
first, those whose workspace room lives on this section's cloud (a workspace joined on a friend's cloud sits in
that cloud's section, as its row does, 18.1), at most **12** (ADR 17n3 decision 5; 50 are kept). An entry
shows when **its workspace is in this section's workspace list** (a row of 18.3); its **name and folders come
from that workspace's list when this device holds it, else from the entry itself**, which carries them sealed
as of the opening (21.7 A1). So a fresh or restored browser, or a second one, shows every entry named at unlock
without receiving any workspace (criteria 49 c, 54 c). Left out, hidden and not deleted, and the next one moves
up (criterion 49): a workspace on another cloud, switched off or deleted, a workspace a browser cannot reach
(18.10 A6), and a document that a held list no longer has.

### 21.2 The list

`section` named "Recent on cloud.lan" (`recent_section_name(cloud)`), 12px above. **Header** 28px: "Recent"
(`RECENT_HEADING`, 12px semibold `--toolbar-icon`, one step under the cloud's 14px heading so it reads as part
of the section and not as 39n4's Recent at the top of the tab) **(Proposal)**; at the right the small secondary
button **Clear list** (`docs/ui-elements.md` §4 and I11: an act, not a link; `buttonClass("secondary", "bar")`,
28px; corrected by the UX review of c2/c3, S10, from 39n4's text link; `CLEAR_LIST`), tooltip and
`aria-description` "Empties Recent on all your devices." (`CLEAR_TOOLTIP`).

**Row** (39n4's row: an `li` holding the open button and the remove button): 40px (44 coarse); the 40 x 28
thumbnail slot of 20.5 in place of 39n4's `FileText` glyph: the placeholder until the workspace's list, and with
it its thumbnails (Frage 1hhm B), is on this device, then the picture; line 1 the document's name
(14px, ellipsis); line 2 (12px muted, cut at the start so the end stays) the workspace and folders, "Box job /
Sides" (`recent_line`); at the right the 28px **Remove** button `X` (36 coarse), name and tooltip "Remove Lid
from Recent" (`remove_from_recent(name)`). Row tooltip (`side="left"`): "Box job / Sides / Lid · Opened 2 Nov
12:03" (`recent_tooltip`, times as `workspace_text::change_time_text`). The open document's row has no
selected look (Recent is not a selection; 39n4 has none).

| Row state (line 2 replaced, always text) | When | A press |
|---|---|---|
| normal | | opens (21.3) |
| "Receiving 1.2 of 3.4 MB" / "Receiving..." | this document is being received (20.2), whatever started it | nothing; the Remove button is replaced by 0095's **Cancel** text button, "Cancel opening Lid" |
| "Not available offline" | browser, not here, its room not reachable (20.3) | nothing; `aria-disabled`, the reason as tooltip and description |
| "Not on this computer" | desktop, the workspace is arriving and this document's file is not there yet (18.10 A6) | nothing |

**Order and live changes** (criterion 49): newest opened first. An opening on this device moves its row to the
top in the same frame (committed locally first, as 18.10 A2 does for summaries). An opening, Remove or Clear on
another device arrives within 30 s and changes the list in place; while the pointer is over the Recent list,
arriving changes wait until it leaves, at most 10 s **(Proposal: no row moves under a pointer about to
press)**. The focused row keeps the focus when it moves; if it leaves the list, the focus goes to the next row,
else the previous, else the workspace list.

### 21.3 Opening from Recent (criteria 49, 61)

A press (click, Enter, Space on the row's button) opens the document as a press on its tree row would, through
the File tab's check (18.14):
- its workspace is open: as the tree row (20.2 in the browser when it is not here);
- another workspace or none is open: that workspace opens (18.3) with **this** document, not its most recently
  changed one; in the browser, when it is not here, as 20.2's workspace opening with this document received;
- desktop: from the synced folder, no download (criterion 61).

**The document is gone.** When the press fetches the workspace's list (the browser held it not, or it was
behind) and the caught-up list no longer has the document (deleted or moved out on another device), the press
deletes the entry and opens the workspace as a press on its row does (18.3, 20.2: its newest document); no
line, no notice. On a device whose held list already lacks it the entry is not shown at all (21.1).

After a keyboard opening the focus goes to the document's tree row (where the document lives); after a mouse
press to the canvas (39n4's rule). The opening writes the entry (21.4), so the row moves to the top.

### 21.4 What writes Recent (criteria 49, 50, 63)

Every opening of a cloud document (criterion 51's definition) on any device of the group while the setting is
on, whatever started it: tree, Recent, a workspace row, Save to cloud's Done, the desktop's synced folder,
exactly when the app binds the document to its workspace session (21.7 A3). The entry carries the workspace,
the time, and the document's name and folders as of the opening (sealed, 21.7 A1). **Timing** (criterion 49 b):
written at once unless the document is already the newest entry; repeated openings of the newest entry at most
once per 60 s; sent through c1's coalescer (15 s), so another online device shows it first within 30 s. A device
that finds an entry while the setting is off deletes it (the race with a device that has not seen the switch).
Not: a document from disk, a desktop local workspace, a document "On this device only". Only the
opener's group writes, so other makers of a shared workspace never see it (criterion 63). Offline: committed
locally, sent later. A full group room: kept and sent when there is space; nothing shown beyond My devices'
state (7.2). The desktop's own Recent also gains the file, as any opening of a file on the desktop does (two
lists, khmq A).

### 21.5 Remove, Clear list, Keep a recent list (criterion 50)

**Remove** (the row's `X`): the row leaves at once here and within 30 s on every device; the focus goes to the
next row's button, else the previous, else (the list is now hidden) the workspace list. No confirm (39n4: the
list holds shortcuts only, nothing can be lost) **(Proposal)**. Under Frage enr4 (21.10) the words say what the
list shows, "Remove ... from Recent" and "Empties Recent", never "erase" or "delete" (criterion 50 e).

**Clear list:** at once, everywhere; the Recent part leaves; the focus goes to the workspace list (keyboard) or
the canvas (mouse, 39n4). No confirm **(Proposal, 39n4's rule; no document is touched)**.

**Keep a recent list** (the setting per device group): in **My devices** (Share tab, both builds), under the
device list and the Recovery code row, above Add device; a panel `ToggleButton` (`docs/ui-elements.md` §6, 244 x
28, `History`, label "Keep a recent list", `KEEP_RECENT`), pressed by default for every device group (21.7
P4). Its tooltip's second line and `aria-description`: "Your devices list the cloud documents you opened. The
cloud cannot read the list." (`KEEP_RECENT_TOOLTIP`). **Off** (at once, no confirm **(Proposal)**): Recent
empties and hides on every device of the group within 30 s, and no opening writes an entry. **On** again:
Recent starts empty. Greyed only in a tab that is not the device (`BROWSER_OTHER_TAB`). Absent on a device in no
group. Not in the cloud section, because Recent hides when off and the way back would hide with it.

### 21.6 States, desktop and browser, the Pages demo (criterion 59)

| State | Browser (cloud origin or Pages demo) | Desktop |
|---|---|---|
| No cloud, or in no group | no Recent (18.7) | no Recent in any cloud section; 39n4's Recent unchanged |
| Setting off | no Recent; the toggle unpressed in My devices | the same |
| Online | rows, thumbnails, opening as 21.3 | rows open from the synced folders |
| Offline / refused (15.4) | rows stay (local replica); here opens, not here "Not available offline"; Remove and Clear list commit locally and sync later | rows stay and open |
| Another tab is the device | rows here open; Remove, Clear list, the setting and opening one not here greyed "This device is open in another tab." | not a case |
| Two clouds | one section (18.7) | each section its own Recent, filtered by the workspace's cloud (66), the group's cloud first |
| Shared workspace (63) | only my own openings | the same |
| Group deleted on the server (15.4) | after OK no group, no Recent | the same |

**As built (c2/c3, UX review S9) (Proposal):** a tab that is not the device shows no Recent at all and its
workspace rows stay greyed with "This device is open in another tab." (c1b's tab lock holds the group and its
devices list in the device's tab only, so this tab has no Recent to read and no workspace link to open one with);
the setting is greyed as above. The row "Another tab is the device" in the table is the design for a later tab
that reads the group; until then the other tab's way is to switch to the device's tab.

**The Pages demo** (criterion 59). A browser of the Pages demo is a browser like any other here: Server field
(editable), pairing, the cloud section (c1), opening and thumbnails (c2), Recent (c3). It has no Account block,
so no sign-in, no Start in this browser and no Restore my devices (a page on another site cannot sign in). On a
cloud that requires a login a device of a linked group syncs without signing in (15.0), so it works there too;
only an unlinked group after the grace is refused, and its line must not say "Sign in", which this page cannot
do. Proposal: the group line "This cloud requires a login. Link your devices to your account at cloud.lan.
Your work stays on this device." (`cloud_access_text::login_required_other_site(cloud)`), the workspace line
the desktop's ("This cloud requires a login to keep syncing Box job. ..."). Nothing on the surface says the
cloud's origin is the better place; `docs/deploy-demo.md` says it (C3.4, no hint text).

### 21.7 Cannot be designed as written: answered 2026-12-22

Answers: the architect (`adrs.md` "answered 2026-12-22", ADR 17n3 notes 2026-12-22) and the product owner
(criteria 49, 50 and 59 reworded). Each is **(Proposal)** unless a customer question is named; the text above
is written to them.

| Item | Answer |
|---|---|
| A1 names and thumbnails of Recent rows | the entry carries the name and folders, sealed (`{w, at, n, f}`); a held list's name wins; no list is fetched for Recent; Recent is complete at unlock on a fresh or restored browser (21.1; criteria 49 c, 54 c). Rejected: fetching up to 12 lists at start. Thumbnails: the placeholder until the workspace's list is here (21.2) |
| A2 write timing | at once unless the document is already the newest entry, then at most once per 60 s; 15 s coalescer, so 30 s holds (21.4; criterion 49 b) |
| A3 which openings count | written exactly when the app binds the document to its workspace session (21.4) |
| A4 the Pages demo | confirmed: the relay socket checks no `Origin`, the Pages page has no CSP (criterion 59 b) |
| P1 criterion 49 | reworded: the same entries except those a device cannot name or open, hidden not deleted |
| P2 criterion 50 | reworded: the visible "Clear list" is the first text's "Clear Recent"; remove name "Remove <document> from Recent" |
| P3 criterion 59 | reworded: also a login-required cloud for a linked group; the unlinked group's line (21.6) |
| P4 criterion 50 c | reworded: on by default for every device group |

### 21.8 Text names

`curvyo-ui-core::cloud_recent_text` (new; names, paths, times and clouds passed in):

| Name | Text | Where |
|---|---|---|
| `recent_section_name(cloud)` | Recent on cloud.lan | section name |
| `RECENT_HEADING` | Recent | header |
| `CLEAR_LIST`, `CLEAR_TOOLTIP` | Clear list / Empties Recent on all your devices. | header button |
| `recent_line(workspace, folders)` | Box job / Sides | row line 2 |
| `recent_tooltip(workspace, folders, name, opened, now, offset)` | Box job / Sides / Lid · Opened 2 Nov 12:03 | row tooltip |
| `recent_row_name(name, line, state)` | Lid, Box job / Sides (/ ..., not available offline / ..., receiving / ..., not on this computer) | row button name |
| `remove_from_recent(name)` | Remove Lid from Recent | remove button |
| `KEEP_RECENT`, `KEEP_RECENT_TOOLTIP` | Keep a recent list / Your devices list the cloud documents you opened. The cloud cannot read the list. | My devices toggle |

Also: `cloud_list_text::WORKSPACES_CAPTION` "Workspaces"; `cloud_access_text::login_required_other_site(cloud)`
"This cloud requires a login. Link your devices to your account at cloud.lan. Your work stays on this device."
Reused: 20.12's receiving, cancel and not-available words, `NOT_ON_THIS_COMPUTER`, `BROWSER_OTHER_TAB`,
`workspace_text::change_time_text`, `login_required_desktop(Some(name))`. 39n4's TypeScript words stay where
they are (its list is untouched).

### 21.9 Keyboard, focus, screen reader; components

| Control | Keys and focus | Name, role, announcement |
|---|---|---|
| Recent | 39n4: every row button and every remove button is a Tab stop, Clear list first (header) | `section` "Recent on cloud.lan"; `ul` |
| Row button | Enter or Space opens; keyboard: focus to the tree row; mouse: canvas | `recent_row_name`; greyed: `aria-disabled` and the reason as `aria-description` |
| Remove / Cancel | Enter or Space; focus as 21.5 / stays on the row | "Remove Lid from Recent" / "Cancel opening Lid" |
| Clear list | Enter or Space; focus as 21.5 | button, description `CLEAR_TOOLTIP` |
| Keep a recent list | one Tab stop; Enter or Space; mouse: canvas | button, `aria-pressed`, description `KEEP_RECENT_TOOLTIP` |
| Live changes | the focused row keeps the focus | no announcement |

Tab order of a cloud section: New workspace, (lines), Save to cloud..., the form, Clear list, the Recent rows
(button, remove), the workspace list. Hit targets 28px (36 coarse), rows 40px (44 coarse). Nothing
colour-only. Both themes: existing tokens. **Components:** 39n4's `RecentDocuments` becomes one list component
with the glyph slot, the words and the row state passed in **(Proposal: one list, two uses)**; 0095's
`Thumbnail` and `StateButton`; `ToggleButton`. No new token, no new element in `docs/ui-elements.md`. Into
`docs/design-system.md` when built: a "Recent of a cloud (`yccg` c3)" line in the cloud sections row and the
toggle in the My devices row.

### 21.10 For the customer, through the lead: Frage enr4 (CLEAR-RECENT)

Frage enr4 is the architect's (ADR 17n3 decision 5's history): what Remove, Clear list and Off erase.
- **A:** the entries leave the list on every device; the earlier values (document ids, times, and since 21.7 A1
  the names and folders an entry carries) stay, sealed, in the devices list's history on each group device and
  in the sealed group snapshot; the server can read neither; the security document says so.
- **B:** Clear list and Off also replace the devices list by a history-free snapshot, so the values are gone
  everywhere; every device of the group must run c3 first, and changes an older device makes afterwards are
  refused by the others.
- **C:** Recent as its own group stream whose snapshot drops history, guarded; until every device runs c3 an
  older device's group snapshot can delete Recent.
- Recommendation A; **default A** (built). Nothing on the surface changes between A, B and C: the words say
  what the list shows ("Remove Lid from Recent", "Empties Recent on all your devices."), never "erase" or
  "delete", and "The cloud cannot read the list." holds for the history too (criterion 50 e).

Every other choice of section 21 is a **(Proposal)** inside criteria 49 and 50, vetoable at the demo (Remove,
Clear list and Off at once on all devices without a confirm; the setting in My devices; 12 shown; changes wait
while the pointer is over the list).

### 21.11 Open UX questions (each with a default)

- **CLOUD-RECENT-PLACE:** inside each cloud section above the workspace list (21.1) / one Recent at the top of
  the File tab. Default: inside the section (khmq A, criterion 66).
- **CLOUD-RECENT-THUMBS:** rows with the thumbnail slot (21.2) / 39n4's `FileText` glyph. Default: thumbnails;
  the placeholder until the workspace's list (and with it its thumbnails, Frage 1hhm B) is on this device.
- **CLOUD-RECENT-HOLD:** arriving changes wait while the pointer is over the list / move at once. Default: wait.
- **CLOUD-RECENT-SETTING:** My devices (21.5) / the cloud section. Default: My devices.
- **CLOUD-RECENT-CLEAR:** Clear list at once / an armed action. Default: at once (39n4).

### 21.12 Review checklist (c3)

1. Desktop: 39n4's Recent unchanged (place, ten entries, Clear list, words); each cloud section with its own
   Recent above "Workspaces"; a synced document opened on the desktop is in both.
2. Browser: only the cloud's Recent; the Pages demo the same.
3. Criterion 49: open on `A`, within 30 s first on `W`; open on `W`, first on `A`; own openings move at once.
4. Rows: thumbnail slot (placeholder until the workspace's list is here), name, "Box job / Sides" cut at the
   start, tooltip with the opened time, remove name; at most 12; a fresh or restored browser names every entry
   at unlock with no workspace room opened; a renamed document shows the held list's name; a joined
   workspace's entry absent in the browser.
4a. A document deleted on another device: where the list is held the entry is hidden; where it is not, a press
   catches the list up, deletes the entry and opens the workspace with its newest document.
5. States: receiving (Cancel in place of Remove), Not available offline, Not on this computer; each press.
6. Remove and Clear list: at once here, within 30 s elsewhere, focus as 21.5, offline commits sync later.
7. Keep a recent list: pressed by default; off empties and hides everywhere and writes nothing (open a
   document, then check the group room got no Recent change); an entry written by a device that had not seen
   the switch is deleted; on again starts empty; greyed in another tab.
7a. Timing: a document that is not first is first elsewhere within 30 s; reopening the first entry writes at
   most once per 60 s. The surface says "Empties" and "Remove ... from Recent", never "erase" or "delete".
8. Shared workspace: Ben's openings never in Marc's Recent (criterion 63).
9. Two clouds on the desktop: each section only its documents (66).
10. Site data cleared, restore: Recent back (criterion 54).
11. Pointer over Recent while another device opens: no row moves until the pointer leaves (at most 10 s).
12. Pages demo against a cloud with login not required: pair, rows, opening, Recent; against a required
    cloud with a linked group: works; unlinked after the grace: the other-site sentence, never "Sign in".
13. Keyboard-only run; screen reader names; coarse targets; 244px with long names; both themes.

## 22. d: the machine connector through the cloud

Authority: `specification.md` criteria 67 to 95, 113 to 119, 124 (132 is documentation only, plan D1i);
ADR m3wr (decisions 1 to 9, J0 to J16), ADR 0070 (machine room, channel, enrolment, decision 2 roles), ADR
0071 (`curvyoctl enrol` by an owner, the code in `curvyoctl`); `plan.md` d1 to d3 (D2f is the UI task).
Built on: `specs/0064-machine-connector/ux-notes.md` (Connector group, Code field, job buttons per state, job
block, "Connection lost", terminal lines), `specs/0128-connector-api-and-ctl` (trust block "Belongs to" and
"This app", member start words), `specs/0118-machine-control` (the Machine controls footer, its toolbar and
greyed causes), `specs/0132-connector-job-queue` (Job list, "Interrupted at line <n>", Restart from line),
`specs/0173-connector-network` (Find connectors), `specs/crx6-connector-three-ways` (Apply greyed "A job is
running", member view), `specs/0096-own-devices-sync/ux-notes.md` 3 and 4 (code field, check words, Pair and
Words differ); `docs/design-system.md` rows "Connector group (`0064`)", "Machine controls (Operations tab)",
"Job list (`0132`)", "Machines tab", conventions "Armed action" (its accent exception), "Hidden, not
disabled", "No notice after a success". `0177` (several machines per connector) is Draft: these notes
work with one machine per connector and name what `0177` adds (22.4). New texts: modules
`curvyo-ui-core::connector_cloud_text` (one responsibility: the words of reaching a connector through the
cloud) and `curvyo-ui-core::connector_enrol_text` (the words of enrolling a connector), 22.14; the
connector's and `curvyoctl`'s lines live in their crates (22.12). **(Proposal)** marks a reversible choice
of these notes; D1 to D24 number them for the veto (22.17).

**One-line meaning:** an enrolled connector is a machine of your devices that each of them reaches
through your cloud, end to end, while a started job never depends on that link.

**The customer's principle governs every state below** (2026-12-08, R-MFG-013, m3wr decision 7): a started
job runs to its end; nothing on the network, account or key side ends, pauses or alters it. On the surface
that is the rules S1 to S6 of 22.2.

**What d does not show:** no notice after an enrolment, a rotation, a reconnect or a finished job; no
count of channels, devices or bytes; no "secure" or lock badge (the channel is always end to end, so a
badge would be on every row and say nothing); no cloud word anywhere while this device is in no device
group on a cloud (criterion 90); no queue in the cloud ("machine offline" is a refusal, 22.11); no remote
update control (criterion 83).

### 22.1 Where things live

| Surface | d shows | Build |
|---|---|---|
| Machines tab, new **Connectors** section after the machine list | the device group's enrolled connectors, each with its link and machine state (22.4); **Enrol** in its heading (22.3); per connector: owner, role, path, key, version, **Rotate credentials** (22.9), the log and keyring warnings (22.10) | both; absent without a device group on a cloud |
| Machines tab, a machine's Connection group | the **Connector** pick, by address or one of the group's connectors (22.5); for a cloud-bound machine the Connector group's link line and trust block with **Path** | both; the browser's first way to reach a machine |
| Operations tab, Machine controls footer (`0118`) | the path word at the right of the heading; the job buttons per link state (22.6); refusals and end words (22.6) | both |
| Share tab, My devices | nothing new on the surface: **Remove** (armed, as built) now also ends the removed device's reach to every connector (22.8) | both |
| The connector's console (service journal or terminal) | enrolment, owner, cloud link, "cloud only", exit lines (22.12) | connector |
| `curvyoctl` | `enrol`, the Cloud and Owner rows of `status`, `rotate`, `log verify` (22.12) | `curvyoctl` |

### 22.2 The job-safety rules (S1 to S6; criteria 82, 113 to 119, 124)

- **S1 Stop and Pause stay in place in every state.** The Machine controls toolbar never loses or moves
  them (`0118`: everything that comes and goes sits above the toolbar). They follow `0064` §7's table by
  job state; a link state greys them **only when the app knows that no path can carry them from this
  device** (this device removed, the owner disabled or the room deleted with no LAN pairing, the channel
  not verified), each with its cause as the tooltip's second line and `aria-description`. While the
  connection is lost or being made they stay enabled: a press opens a fresh channel (LAN first, then the
  cloud) and sends; if none opens within 10 s the second line reads "Stop did not reach Laser PC: it cannot
  be reached." (`stop_not_sent(connector)`, alert) **(Proposal D1)**.
- **S2 No control looks like it ends a job unless it does.** Only Stop (and Pause, which holds) acts on
  a running job. Remove (a device), Rotate credentials, disabling an account, a removed room, Forget, the
  Connector pick and Close never show a job word, a stop glyph or the destructive look of Stop; where one
  of them could be mistaken for it, its armed name says the job goes on ("... a running job goes on.",
  22.9).
- **S3 Nothing guesses a job state.** While the connection is lost the state line says "Connection lost",
  never "Running"; the bar and the counts keep the last values the connector sent, the elapsed time stops.
  On return the first status read from the connector replaces state, line, percent and elapsed time in one
  frame (criterion 117).
- **S4 No end word names the cloud, the app, a token or a log** (criterion 119, J11). The end words are a
  closed list (22.6, `job_end_text`); a test fails on any other.
- **S5 A refusal that protects a job says so in the same words everywhere:** "A job is running" in the
  app (Apply, the Connector pick, 22.6), "<connector> refused: a job is running" in `curvyoctl`, and the
  connector's own lines of criterion 124.
- **S6 Stop never asks and is never armed** (`0064`, unchanged); Start through the cloud is not armed
  either (Frage 1tx9 C, 22.6).

### 22.3 Enrolling a connector (criterion 67)

**Who starts it.** An owner of the connector runs `curvyoctl enrol` on any computer that holds an owner
pairing with it (22.12), or on the connector's own computer. `curvyoctl` prints the code and waits. The maker
enters the code on one of his devices, both sides show the same four check words and the other's
fingerprint, and the device presses **Pair**.

**Where on the device:** the Connectors section's heading line (22.4) has the bar button **Enrol**
(`Plus`, 28px, the Maintenance section's **Task** look; name and tooltip "Enrol a connector",
`ENROL_BUTTON`, `ENROL_NAME`). Shown to a device that is an admin of its device group (an owner, 22.8);
absent for a member (Hidden, not disabled; the trust block's "This app: Member" is the role) **(Proposal
D2)**. Greyed in a browser tab that is not the device (`BROWSER_OTHER_TAB`) and while the group's room
cannot be reached ("Not connected", the section's state word), and with the cause "This cloud must be updated for machines" while the cloud speaks a relay protocol below 6 (`CLOUD_TOO_OLD`; no connector row exists then; `adrs.md` §d.7). Its press opens the **enrol form** in place
under the heading (`docs/ui-elements.md` §17 Inline form box), focus in its Code field.

**Step 1, the code.** One row: the `0064` **Code** field (212 x 28, label "Code" inside, mono, upper case,
spaces and hyphens ignored, paste works, never stored) and **Connect** (`KeyRound`, 28 x 28, name and
tooltip "Connect"), greyed until 8 characters of the code alphabet, so a slip never spends a try (`0064` §6).
Enter presses Connect; Escape closes the form, focus back on Enrol. Connecting: Connect busy, the field
read-only, status "Connecting..." (`CONNECTING`).

**Step 2, compare** (0096's compare step, the same grid and words):
- 14px "Enrol Laser PC" (`enrol_heading(connector)`, the connector's name as it sent it, ellipsis);
- its key: 12px mono muted, the connector's identity fingerprint in 0096's form (16 characters in four
  groups), the same text `curvyoctl` prints for it (22.15 A3);
- label 12px "Check words" and the 2 x 2 grid of the four words (16px semibold, bordered surface);
- the sentence "They must match in curvyoctl." (`WORDS_MATCH_CTL`; the one fact the screen needs, as
  0096's "They must match on Laptop.");
- the sentence of ADR 0070 decision 4, once: "The cloud sees when Laser PC is online and how much it
  receives, never a job." (`enrol_sees(connector)`; a consequence, as 0096's sentence of criterion 1);
- **Pair** (Apply look, 76 x 28) and **Words differ** (outline), in that Tab order. Focus goes to the
  group, named "Enrol Laser PC. Check words: maple, otter, fjord, lamp.", never to Pair, so Enter cannot
  enrol by reflex. Escape is Words differ.

**Step 3, Pair.** "Enrolling Laser PC..." (`enrolling(connector)`, `aria-busy`, no buttons). Done: the
form closes, the connector's row appears in the list, open, and the focus goes to its header; no notice
(the row is the result). When the enrolment was started from a machine's Connector pick (22.5), that
machine is bound to the new connector and the focus goes to its Test connection instead.

**Failures** (alert in the form, `role="alert"`, `--field-invalid`; the form stays with **Try again**,
which clears the field and focuses it). The words are 0096's where the mechanism is the same:

| Cause | Text |
|---|---|
| wrong code, tries left | "Wrong code, 4 attempts left" (`0064`'s words; "1 attempt left"; a cloud enrolment code takes 5 tries, criterion 67 b, `PAIR_WRONG_TRIES`) |
| fifth wrong code | "Too many wrong tries. This code no longer works." |
| expired (5 minutes, criterion 67) | "This code has expired." |
| Words differ, on either side | "Enrolment stopped. The code no longer works." (`ENROL_STOPPED`) |
| connection lost before Pair | "Lost the connection. Nothing was enrolled." (`ENROL_LOST`) |
| the connector refused a change of its enrolment while a job runs (criterion 118) | "Laser PC refused: a job is running." (`refused_job_running(connector)`) |
| anything else | "Could not enrol: <cause>." (`could_not_enrol(cause)`, the cause in the connector's or relay's fixed words) |

After Words differ or a failure nothing is written on either side; `curvyoctl` prints its matching line
(22.12).

### 22.4 The Connectors section (criteria 67, 69, 85, 90, 92)

> **Amended by `specs/0177` (ux-notes 2, 15):** the section also stands without a device group, with the connectors
> paired by address and this computer's. The "New machine" button (D4, never built) became **Add to my machines** at
> the machine's row, without the rename field.

**Place and presence.** In the Machines tab after the machine list, 24px above: `h3` "Connectors"
(`CONNECTORS_HEADING`, `SECTION_HEADING`) with **Enrol** at the right (22.3). Present only while this device
is in a device group on a cloud (criterion 90: absent, with no trace, otherwise); with no connector the
heading and Enrol stand alone, no empty text (as 39n4's lists). A connector paired only on the LAN is not
listed here; it stays in its machines' Connection groups as today **(Proposal D3; `0177` brings one list for
both)**.

**Row** (List row look, 40px, 44 coarse; collapsible like a machine row, chevron `aria-expanded`, open state
per connector in `curvyo.connector-rows-open`): `Server` 16px, line 1 the connector's name (14px, ellipsis,
the name from its machine record), line 2 (12px) its state, always text, first that holds:

| # | Line 2 | When | Look |
|---|---|---|---|
| 1 | "Not verified" | the end-to-end channel failed to establish or was torn down (criterion 71, 22.7) | `--destructive`, `CircleAlert` 12px |
| 2 | "Deleted on the server" | the cloud deleted the machine room (criterion 87, 22.11; 7.5's word) | muted |
| 2a | "Enrolled elsewhere" | the connector left the machine room's keyring by its own removal: another owner enrolled it with `--replace` (criterion 77, 22.8; `adrs.md` §d.7 A4) | muted |
| 3 | "Owner disabled" | the linked account is disabled or deleted (criterion 76) | muted |
| 4 | "Update the connector" | its version is older than this app's minimum (criterion 83) | muted |
| 5 | "Connection lost" | a channel was open and dropped; the app is reconnecting (criterion 82) | muted |
| 6 | "Offline" | no channel opens, the relay answers `offline`, and no job was held, running or paused at the last contact (criterion 84; otherwise row 5, D7) | muted |
| 7 | "Connecting..." | the first channel of this session is being opened | muted |
| 8 | "<path> · <machine state>": "Through the cloud · Idle", "On the local network · Running 42 %" | reachable (criterion 92) | `--toolbar-icon` |

The machine state is `0064`'s state word (Idle, Sending, Ready, Waiting for the start at the machine,
Running with its percent, Paused, Alarm, No controller); "Running 42 %" follows the connector's line count
(`machine_state_text`). Line 2 changes in place; it is not live (the footer of an open page announces job
states, 22.6).

**Open body** (the trust block's `dl` look, 80px label column, 12px):
- "Belongs to" the owner's display name (absent without accounts, criteria 67 and 77; the name the relay
  sends, m3wr decision 3);
- "This app" "Owner" or "Member" (22.8);
- "Path" "Through the cloud" or "On the local network" (absent while unreachable);
- "Key" its identity fingerprint (22.3, selectable);
- "Version" "Curvyo connector 0.5.1";
- with `0177` (several machines): one 28px sub-row per machine, name and its state word, and the
  **New machine** button of the next paragraph; until then the one machine's state is line 2's;
- the warnings of 22.10 and, for an owner, **Rotate credentials** (22.9) as the last row.

**New machine** (bar button `Plus` 28px at the right of the row header (with `0177`: of each machine
sub-row), name "New machine on Laser PC", tooltip "New machine"): adds a maker's machine of the connector's
kind (Laser or Mill, as it reports `spindle`) named after the connector's machine, bound to it (22.5),
opened with its Name field in rename, exactly as a pick of Add machine does (one undo step with the library
journal) **(Proposal D4: a fresh browser on another network has no machine of its own yet, so the way from
"I see my connector" to "I send a job" is one press)**.

**Removed from the list:** a connector leaves the section when it leaves the devices list (another
enrolment moved it and an owner pressed **Remove** in row 2a's state, 22.8, or **Remove** in row 2's state, 22.11). Nothing else removes a row: there is no
"forget connector" in d (no criterion) **(Proposal D5)**.

### 22.5 A machine through the cloud: the Connector pick and the Connector group (criteria 69, 73, 92)

> **Amended by `specs/0177`:** one row per machine, "Laser PC · Router"; a one-machine connector stays "Laser PC".

**The Connector pick.** While this device is in a device group on a cloud, a maker's machine's Connection
group starts with one row: an `InlinePickList` trigger 228 x 28 **"Connector: by address"** /
**"Connector: Laser PC"** (with `0177`: "Connector: Laser PC · Laser"; `connector_pick_label`), accessible
name "Connector of Ortur LM3". Rows: "By address" first, then each enrolled connector (and with `0177` each
of its machines) with its line 2 word as the row's detail (22.4), then **"Enrol a connector..."** (opens 22.3's
form in place under the pick; done binds this machine). Without a group on a cloud the row is absent and the
Connection group is as built (criterion 90) **(Proposal D6)**.

| Pick | The Connection group shows |
|---|---|
| By address | as built: Connector address, Find connectors, Connector program, Connector group (`0064`, `0173`, `crx6`). The browser keeps its built rows ("Needs the desktop app", the Copy form) |
| a cloud connector | the Connector address row and the Connector program group are hidden (Hidden, not disabled; the address keeps its value); the **Connector group** reads that connector: heading with **Test connection**, the link line (22.6 words), the trust block (below), the Controller block as built. No Pair row and no **Forget pairing** (the binding ends by picking "By address"; the enrolment is the device group's, 22.4) |

**Trust block of a cloud-bound machine** (the built rows, one more): "Connector" (name; the LAN block's
"Paired with" becomes "Connector" here because nothing was paired for this machine), "Belongs to", "This
app", **"Path"** ("Through the cloud" / "On the local network"), "Key". **A machine bound by address whose
connector is also enrolled** (the same connector: the LAN pairing's pinned key hash equals the machine record's `lan_spki_sha256`, `adrs.md` §d.7 A1; the binding to a cloud connector is stored in the group's devices list, so every device of the group sees the same pick) keeps its built
trust block and gains the **Path** row; the app uses the LAN path whenever it works and the cloud otherwise
(criterion 92, m3wr decision 9), and the row says which, at once when it changes.

**Changing the pick** is a plain write (no History step, as the Connection group, ADR 0098) and is greyed
with "A job is running" (S5) while the machine's connector reports a job held, running or paused for this
machine, because the footer would lose that job's controls.

### 22.6 Machine controls through the cloud (Operations tab footer; criteria 69, 82, 84, 113, 117 to 119)

**The path word.** At the right of the footer's `h3` "Machine controls" row: 12px `--panel-muted-fg` "Through
the cloud" / "On the local network" (`PATH_CLOUD`, `PATH_LAN`), only for a machine whose connector is
enrolled (criterion 92) and only while it is reachable; the toolbar "Machine" gets it as its
`aria-description`. Not live. A machine reached only on the LAN in a device with no cloud shows nothing
(criterion 90).

**Buttons per link state** (the job-state table of `0064` §7 and `0118` applies first; a link state can only
grey more). "Last known" is the last status read.

| Link state | Send job... | Start / Resume | Pause | Stop | State line |
|---|---|---|---|---|---|
| reachable (either path) | `0064` §7 | `0064` §7, no start warning (below) | `0064` §7 | `0064` §7 | the job block |
| Connecting... | greyed "Connecting" | greyed "Connecting" | last known (S1) | last known (S1) | "Connecting..." (muted) |
| Connection lost (82) | greyed "Connection lost" | greyed "Connection lost" | last known (S1) | last known (S1) | "Connection lost" (`0064`'s word, failure look); S3 |
| Offline (84) | greyed "Machine offline" | greyed "Machine offline" | `0064` Idle row (no known job) | `0064` Idle row | "Machine offline" (`MACHINE_OFFLINE`) |
| Update the connector (83) | greyed "Update the connector" | greyed "Update the connector" | `0064` §7 | `0064` §7 | `update_connector(connector, has, needs)` (22.11) |
| Owner disabled (76), no LAN pairing | greyed "Owner disabled" | greyed "Owner disabled" | greyed "Owner disabled" | greyed "Owner disabled" | "Owner disabled: Laser PC takes no start through the cloud." (`owner_disabled(connector)`) |
| Deleted on the server (87), no LAN pairing | greyed "Deleted on the server" | the same | the same | the same | `room_deleted(connector)` (22.11) |
| Enrolled elsewhere (77), no LAN pairing | greyed "Enrolled elsewhere" | the same | the same | the same | `enrolled_elsewhere(connector)` (22.8) |
| Not verified (71) | greyed "Not verified" | greyed "Not verified" | greyed "Not verified" | greyed "Not verified" | 22.7's sentence |
| this device removed (74), no LAN pairing | greyed "Removed from your devices" | the same | the same | the same | "This device was removed from your devices." (0096's first sentence) |
| the connector exits after this job (124 a) | greyed "The connector exits after this job" | the running job's Resume as `0064`; another job's Start greyed with the same cause | `0064` §7 | `0064` §7 | the job block; the second line "The connector exits after this job" (muted) |

With a LAN pairing, the rows "Owner disabled", "Deleted on the server" and "Removed" do not apply ("Enrolled
elsewhere" does: the move rotated the LAN credentials, so that pairing ended too): the LAN
path carries everything and the path word reads "On the local network" (criterion 76's "the LAN path with
its own pairing still works"). "Offline" never shows while the last status had a job running or paused:
then the connector may be running it with its cloud link down (J1), so the state is "Connection lost" and
S1 keeps Stop and Pause **(Proposal D7, accepted by the architect and written into criterion 84: the app
cannot tell a switched-off computer from a lost link; it says only what it knows)**.

**No start warning** (ADR m3wr decision 7; Frage 1tx9, answered **C** by the customer on 2026-12-26).
*Amended 2026-12-26, Frage 1tx9: C.* These notes were first written for default A: the first Start or Resume of
an app session through the cloud armed instead of acting and said "If the connection drops, Curvyo cannot stop
this job from here. Start only when someone can stop it at the machine." (`START_WARNING`). The customer chose
no warning in the app: a Start, a Resume and Send to machine's start through the cloud **act at the first
press**, as on the LAN path, with no armed state, no accent fill, no second tooltip line, no extra status read
and no memory per session. `START_WARNING`, its word key and `createStartWarnings` are removed. The sentence's
meaning lives in `docs/guides/connector.md` (a quoted paragraph after "A started job completes"). A Start whose
safety checklist is due asks as built (`bjx3`), without the sentence. After the start the focus stays on the slot,
which reads Pause/Stop as built.

**A member's start** (criterion 73; the connector applies ADR 0071 decision 7, Frages 244 A and 245 A, on the
cloud path too, `adrs.md` §d.7 A11): `0128`'s words unchanged ("Waiting for <owner> to confirm", "Start
requested by <member>", "Confirm start"); a connector run with `--require-local-start` shows `0064`'s
"Waiting for the start at the machine" on every path.

**Refused at send or start (criterion 113).** The whole job reaches the connector and passes its checks
before Start can be pressed (J0); a refusal stands in the state line where `0064`'s "Refused on send" texts
stand, `CircleAlert`, `--destructive`, alert once, no bar, the counts line with the name; nothing is held and
Start stays greyed (no job is Ready). The named reasons: `0064`'s "Not plain ASCII text", "Larger than 64 MiB",
"Hash mismatch" (the whole-text SHA-256 differs), and new **"Not received completely (50 %)"**
(`not_received(percent)`: the transfer ended before its last chunk; the percent of bytes that arrived) and,
when the channel was torn down by a failed message tag, 22.7's sentence. After a Start press that the
connector refuses: `0134`'s second line "Not started: <reason>" under "Ready: ...", same reasons.

**Connection lost and the return (criteria 82, 116, 117).** S3. The `0064` link line also reads "Connection
lost"; the app retries every 5 s while the footer or the Connector group is shown (as built) and, through the
cloud, with the relay's backoff. On return: the first `Status` replaces the job block in one frame; the
hidden status announces the state word once ("Running", "Completed, 5,000 lines", ...); nothing else moves;
the focus stays where it is. A job that ended meanwhile shows its end word below. No "reconnected" text.

**End words (criterion 119; S4).** The state line of a job that ended, from the connector's end reason
(22.15 A2), `curvyo-ui-core::connector_cloud_text::job_end_text`:

| End | State line | Exists |
|---|---|---|
| the program's end | "Completed, 5,000 lines" | `0064` |
| Stop by a client | "Stopped at line 1,204 by Laptop" (`stopped_by(line, client)`; the client's name as the job log has it: a device name, "curvyoctl on Laser PC", "the connector's terminal") | new suffix **(Proposal D9)**; "Stopped at line 1,204" when the connector names none |
| the machine's alarm or error | "Alarm: <meaning> (alarm <n>)", "Failed at line <n>: <cause>" | `0127` |
| the machine's power or its link | "Lost the controller at line <n>" | `0127` |
| the operator's second signal (124 b) | "Interrupted at line 1,204: the connector was stopped" (`interrupted_stopped(line)`) | new |
| SIGKILL, a crash or the host's power (124 d) | "Interrupted near line 1,204: the connector ended without a stop" (`interrupted_unclean(line)`) | new; `0132`'s Job list row keeps "Interrupted near line <n>" and Restart from line |

Nothing of the network, the cloud, an account, a token, a rotation or a log is in this list, and a job never
ends for them (criterion 114, J1 to J14). A job of a removed or disabled sender that had not started keeps
its Job list row and loses **Run next automatically** (unpressed); no word is added (J5).

### 22.7 "The connection to this machine could not be verified" (criterion 71)

When the Noise `KK` handshake fails, a message's tag fails, a frame is replayed, reordered or dropped (the
tester's four cases), the channel is torn down and nothing is sent. Shown:
- the Connector group's link line: "The connection to this machine could not be verified." (`NOT_VERIFIED`,
  the spec's sentence), failure look, also alert when it answers the maker's press (Test, Send job,
  Start);
- the Machine controls state line: the same sentence, failure look, no bar (a job block of a known job keeps
  its last values with S3);
- the Connectors row's line 2 "Not verified" (22.4 row 1); every job button greyed "Not verified" (22.6);
- **no retry by itself** for 60 s **(Proposal D10: a swapped key is not a lost link; retrying at once
  hammers an attacker's relay)**; Test connection is the retry and stays enabled. A later channel that
  verifies clears every place in the same frame.

No word says "attack", "compromised" or names the cloud: the app knows only that the check failed. The
connector's own log records the failed opening with time, source and reason (criterion 81).

### 22.8 Owner and member; a removed device; owner disabled; another owner (criteria 73 to 77, 86, 91)

**Roles** (criterion 73, ADR 0070 decision 2): a device-group admin is an **Owner**, every other device of
the group a **Member**; "This app" in the trust block and the Connectors body says which (`0128`'s words). A
member sees the connector, its state and its jobs and drives them as `0128` (a start waits for an owner);
**Enrol**, **Rotate credentials**, the log warning's OK and (with `0177`) adding or removing machines are
absent for a member (Hidden, not disabled; rights are drawn, the Job list rule). A device outside the
group sees nothing: there is no row, no pick entry, no word (the connector refuses without saying whether
the machine exists, criterion 73; two makers never see each other's connectors, criterion 91).

**A device is removed** (criterion 74) with My devices' **Remove** (armed, as built): nothing new on the
removing device (no sentence: the Armed action shows none). The removal also ends the removed device's LAN
pairing with the connector when its app had sent its member id there, so "removed" holds on both paths
(`adrs.md` §d.2.6). The ADR's "Stop the job it started" in the
removal is **not** offered (ADR m3wr J5's sentence is withdrawn, m3wr note 2026-12-23) **(Proposal D11, accepted by the architect: the armed Remove has no confirm in which to offer it; a running
job is stopped in the Machine controls footer, where Stop always is, S1; putting a stop into a removal would
break S2)**. On the removed device: 0096 7.2's alert and, for a cloud-bound machine without a LAN pairing,
22.6's "Removed" row; the Connectors section leaves with the group. The job it started runs on and shows on
the owner's devices as any job, with "Sent by Laptop" where the Job list shows it.

**Owner disabled** (criterion 76): the account linked to the machine room is disabled or deleted; the relay
refuses the room. Connectors row "Owner disabled"; footer 22.6; the connector's console and its LAN apps
read "Owner disabled" (22.12); a running job goes on (S1, S2). When an owner links the room again (re-bind,
slice b's link) the words leave at the next channel.

**The owner shown** (criterion 77): "Belongs to <display name>" in the Connectors body and the trust block,
on the connector's console and in `curvyoctl status`, only while accounts are on (criterion 67).

**Another owner** (criterion 77): a fresh enrolment by the new owner's device (22.3). The connector holds one
machine room at a time (m3wr decision 3), so the old owner's devices lose it. Before it leaves, the connector
removes itself from the old machine room's keyring (`adrs.md` §d.7 A4), so their row reads "Enrolled
elsewhere" (22.4 row 2a) with **Remove** for an owner (as 22.11) and the footer `enrolled_elsewhere(connector)`;
when the old cloud was unreachable at the move, the row reads "Offline" until an owner removes it; their running job, if any, is not touched (the connector refuses
the move while a job runs, S5).

**Login required** (criterion 86) and the grace period change nothing on the surface: the enrolment stays
valid; the cloud's own state words of 15.4 apply to the group, not to the connector row.

### 22.9 Rotate credentials (criterion 80)

**Where:** the last row of an owner's Connectors body: a 28px outline text button **Rotate credentials**
(`RotateCcwKey` 16px, the body column's full 228 width), tooltip and name "Rotate credentials" (`ROTATE`).

**Armed action, destructive** (it ends every LAN pairing; nothing else of the maker is lost): first press
arms (`--destructive` fill, white glyph, 400 ms guard, 4 s, Escape and focus leaving disarm); armed name and
tooltip "Rotate credentials. Apps paired on the local network must pair again; a running job goes on."
(`ROTATE_ARMED`, S2); the second press acts. **Allowed while a job runs** (J12): never greyed for a job.
Greyed: "Connection lost", "Offline", "Not verified" (it needs a channel), and in another tab
(`BROWSER_OTHER_TAB`).

**Acting:** busy (`LoaderCircle`, `aria-busy`), up to 60 s (the spec's bound). Done: the **Key** rows show the
new fingerprint (the visible result; no notice) and one 12px line appears under the button: "Must pair again:
Laptop, Workshop PC" (`must_pair_again(names)`, the apps whose LAN pairing ended, from the
connector's answer `Rotated.unpaired`, `adrs.md` §d.7 A5; a LAN caller is renewed and not listed, a caller through
the cloud needs no token). It is a state the maker acts on, not a success notice; it stays
until this app session ends **(Proposal D12)**; with no LAN client there is no line. The group's devices
reconnect through the cloud by themselves (the new connector identity is in the machine room) and show
"Connecting..." briefly. Refused or no answer: the failure line under the button, "Could not rotate the
credentials: <cause>." (alert), the old credentials stay. Focus stays on the button.

### 22.10 The log and keyring warnings (criteria 75, 81)

**The log no longer extends what this app saw** (criterion 81): an owner app keeps the last log heads it read
(`log_heads`, m3wr decision 6). When the connector's heads do not continue them, the Connectors body shows,
above Rotate credentials, a Notice-look block (`docs/ui-elements.md` §16, `role="alert"` once): "Laser PC's
admin log changed: it no longer continues the log this device saw on 22 Dec at 14:03. Check it on that
computer with curvyoctl log verify." (`log_changed(connector, which, seen_at)`; which: "admin log", "job log",
"admin and job logs") with one text button **OK**, which stores the new heads; the row's line 2 is unchanged
(the state of the link is not the log's). Until OK the block shows on every device of that owner that saw the
old head, and again at each opening of the section. Members never see it (they hold no head) **(Proposal
D13)**. Focus after OK: the row header.

**The connector has not seen your latest change** (criterion 75): when a channel opens and the connector's
keyring heads lack this owner device's entries, the app sends them inside the channel (`KeyringEntries`); only
if that has not caught up within 5 s, the Connectors body shows the 12px line "This machine has not seen your
latest change." (`KEYRING_BEHIND`, the ADR's words, muted, polite) until it has, and a start sent meanwhile
waits with the footer's second line "Waits until Laser PC has seen your latest change" (`start_waits(connector)`,
muted) **(Proposal D14: the 5 s keep a normal catch-up silent)**. Emergency stop, Stop, Pause and status reads
never wait (criterion 75).

### 22.11 Update the connector, machine offline, cloud room deleted (criteria 83, 84, 87)

**Update the connector** (criterion 83): link line and footer state line "Update the connector: Laser PC runs
0.4.2, this app needs 0.5.0 or newer." (`update_connector(connector, has, needs)`; the next step is the
words, there is no button: no remote update, criterion 83); Stop, Pause and status work, Send job and Start
greyed (22.6) **(Proposal D15: Pause stays too, because it holds a running job; the spec names only status and
stop)**.

**Machine offline** (criterion 84): row "Offline"; footer 22.6; a Send job... or Start that races the state
reads "Machine offline" in the second line (alert): nothing was queued, nothing waits in the cloud. When the
connector returns: the row's path word, no notice.

**Cloud room deleted** (criterion 87): the operator removed the machine room. Every device of the group:
row "Deleted on the server"; footer `room_deleted(connector)`: "Laser PC was deleted on the server. Enrol it
again to reach it through the cloud." (the next step is in the words, as 7.5's "Deleted on the server"); the
Connector pick's entry shows the same detail. An owner's row body gets **Remove** (in row 2a's state too, 22.8; `Trash2`, the armed delete
of the Machines tab, name "Remove Laser PC from your devices"), which takes the entry out of the devices list
on every device; a bound machine falls back to "Connector: by address". The connector itself reports "cloud
room deleted" and goes on on its LAN listener (22.12); a running job goes on (S2).

### 22.12 The connector's console and `curvyoctl` (criteria 67, 77, 87, 89, 124 a)

Plain lines, no colour codes, one fact per line, a failure names the next step (0064 §11, 4.2). The words
live in `curvyo-connector-server` and `curvyo-connector-ctl/src/texts.rs`, not in `curvyo-ui-core`.

**`curvyoctl enrol [<connector>] --cloud <url> [--replace]`** (D16, decided: the flag is `--cloud`, the app's
word; ADR 0071's amendment of 2026-12-23 renamed `--relay`). Usage sentence: "Enrol the connector in your Curvyo cloud;
a device of yours enters the code." A run:

```text
Enrolling Laser PC in cloud.example.org
Code:        K7QM-4XTR, valid for 5 minutes
Waiting for one of your devices to enter the code
Device:      Marc's laptop
Its key:     A7KQ 3MZT 9XWD 4PLR
Check words: maple otter fjord lamp
Waiting for Pair on Marc's laptop
Enrolled in cloud.example.org, owner Marc Luehr
```

The last line without accounts: "Enrolled in cloud.example.org". Exit 0. Failures (exit 1; the code is spent):
"The code expired. Nothing was enrolled.", "Too many wrong tries. The code no longer works.", "Words differ on
Marc's laptop. Nothing was enrolled.", "Lost the connection to cloud.example.org. Nothing was enrolled.",
"Laser PC refused: a job is running" (exit 1, the existing `refused` form, S5); an address that is not
`https` or loopback: ADR 7xv5's fixed text, exit 2. Already enrolled without `--replace`: "Laser PC is
enrolled in cloud.example.org, owner Marc Luehr. Enrol with --replace to move it; that binding ends." (exit 2)
(decided, `adrs.md` §d.7 A8: a second `enrol` is refused, `--replace` is the explicit move, `reset` still wipes
everything; ADR 0071 amendment 2026-12-23). Ctrl-C while
waiting: "Stopped. Nothing was enrolled."

**`curvyoctl status`** gains two rows after Connector (criterion 89), each absent when the connector is in no
cloud:

```text
Cloud:      cloud.example.org, online since 2026-12-23 09:14 UTC
Owner:      Marc Luehr
```

Cloud's other values: "cloud.example.org, link lost, trying again", "cloud.example.org, owner disabled",
"cloud.example.org, room deleted: local network only", "cloud.example.org must be updated for machines: local
network only" (the cloud speaks a relay protocol below 6; connector state `cloud-too-old`). Owner is absent without accounts. "Cloud only: no listening port" as a row "Local network: off" when
"cloud only" is set (criterion 68).

**`curvyoctl rotate [<connector>] --confirm <connector name>`** (the `reset` confirm form; Proposal D17):
"Rotate the connector's key and tokens; apps paired on the local network pair again." Output:

```text
Rotated the credentials of Laser PC
New LAN key:     3F2A 9C10 77B4 E2D1 0A5C 61F8 9B3E 4D27
New cloud key:   N4VC 8RTE 2KQM 7WXA (when an owner's Curvyo app next connects)
Must pair again: Laptop (owner), Workshop PC (member)
A running job goes on.
```

"New LAN key" is the TLS key in `0064`'s hex form (what a LAN pairing pins); "New cloud key" the connector's
next cloud identity in 0096's form (`Rotated.identity_next`), which takes effect when an owner's app completes
the cloud half (`adrs.md` §d.2.9; the parenthesis only while that waits; the line is absent without an
enrolment). The job line only while a job runs. This computer's own pairing is renewed by the answer and it
is not listed (`Rotated.unpaired`, `adrs.md` §d.7 A5).

**`curvyoctl log verify [<connector>]`**:

```text
admin.log: 1,204 lines, chain intact (lines 1 to 12 before chaining)
jobs.log:  311 lines, chain broken at line 207: changed, removed or inserted
```

Exit 0 when both are intact, 1 otherwise; the line numbers are the file's. Reading is allowed during a job.

**The connector's console** (service journal; foreground terminal the same), in addition to `0064` §11 and
the start banner ("Configured: Laser PC, belongs to <LAN owner label>"):

| When | Line |
|---|---|
| start, enrolled | "Cloud: cloud.example.org, owner Marc Luehr" (without accounts: "Cloud: cloud.example.org") |
| link up | "Cloud: online" |
| link down | "Cloud: link lost; trying again" (once per loss, not per retry) |
| link back | "Cloud: online again after 2 min 14 s" |
| enrolled now | "Cloud: enrolled by Marc's laptop, owner Marc Luehr" |
| moved | "Cloud: enrolled by Ben's laptop, owner Ben Weber; the binding to Marc Luehr ended" (the old room was told, 22.8) |
| owner disabled (76) | "Cloud: owner disabled on cloud.example.org; the local network still works" |
| room deleted (87) | "Cloud: room deleted on cloud.example.org; local network only" |
| the cloud speaks a relay protocol below 6 (J3, state `cloud-too-old`) | "Cloud: cloud.example.org must be updated for machines; local network only" |
| "cloud only" (68) | "Cloud only: no listening port" in place of "Listening on ..." |
| channel refused or failed (81) | in `admin.log` only, with time, source and reason; nothing on the console per attempt |
| first signal with a job (124 a, the spec's words) | "Exit requested: finishing Lid.gcode first; send the signal again to stop it now" |
| a new job refused meanwhile | "Refused Box.gcode: the connector exits after this job" |
| the job ended, exit | "Lid.gcode completed; exiting" (or its end word, 22.6) |
| second signal (124 b) | "Stopping Lid.gcode at line 1,204 for the exit" then "Lid.gcode interrupted at line 1,204; exiting" |
| start after SIGKILL or power loss (124 d) | "Lid.gcode was interrupted near line 1,204; it does not start by itself" |

The app shows the connector's refusal "The connector exits after this job" as 22.6's state.

### 22.13 Keyboard, focus, screen reader; components

| Control | Keys and focus | Name, role, announcement |
|---|---|---|
| Enrol | Enter or Space opens the form, focus to Code | button "Enrol a connector"; absent for a member |
| Code, Connect | Enter connects; Escape closes, focus to Enrol | field "Code"; Connect greyed until 8 characters |
| Compare | focus on the group; Tab to Pair, Words differ; Escape = Words differ | group "Enrol Laser PC. Check words: maple, otter, fjord, lamp."; failures assertive once |
| Done | focus to the new row's header (or the bound machine's Test connection) | no announcement beyond the row |
| Connectors row | as a machine row: Enter or Space toggles, Right opens, Left closes | "Laser PC, connector, through the cloud, idle" (`connector_row_name`) |
| New machine | Enter or Space; focus to the new machine's Name field in rename | "New machine on Laser PC" |
| Connector pick | the `InlinePickList` keys (Up, Down, Home, End, Enter, Escape) | "Connector of Ortur LM3"; rows named "Laser PC, through the cloud" |
| Rotate credentials | armed: Enter or Space twice; Escape disarms; focus stays | name changes to the armed name while armed (`0064` Forget's pattern) |
| Log warning OK | Enter or Space; focus to the row header | block `role="alert"` once |
| Greyed job buttons | keep the Tab stop and roving focus (`0064` §3) | cause as tooltip line 2 and `aria-description` |

Focus never moves on a link change, a reconnect, a state change or a warning that answers no press. Hit
targets 28px (36 coarse), rows 40px (44 coarse). Nothing colour-only: every state is a word; failures carry
`CircleAlert`. Reduced motion: only `LoaderCircle` turns (as built). Both themes: existing tokens only.

**Components reused:** List row, the machine row's chevron and open state, the trust block `dl`, the `0064`
Code field, 0096's check-word grid, Inline form box, `InlinePickList`, `SymbolButton`, the Armed action
(`useArm`, its accent exception), the Notice look, the Machine controls footer. **New:** none as a component;
the hooks `useConnectors` (the group's machine rooms and their link states) and `useCloudChannel` (Proposal
names). **New glyphs:** `Server` (already used in the Jog tab), `RotateCcwKey`. Into `docs/design-system.md`
when built: a row "Connectors section (`yccg` d)", the Connector pick and the Path row in "Connector group
(`0064`)", the path word and the link-state greying in "Machine controls (Operations tab)", the safety rules are in "Interaction conventions" now (A started
job completes).

### 22.14 Text names

`curvyo-ui-core::connector_enrol_text` (new):

| Name | Text | Where |
|---|---|---|
| `ENROL_BUTTON`, `ENROL_NAME` | Enrol / Enrol a connector | Connectors heading button |
| `CONNECT`, `CONNECTING` | Connect / Connecting... | form |
| `enrol_heading(connector)` | Enrol Laser PC | compare |
| `WORDS_MATCH_CTL` | They must match in curvyoctl. | compare |
| `enrol_sees(connector)` | The cloud sees when Laser PC is online and how much it receives, never a job. | compare |
| `enrolling(connector)` | Enrolling Laser PC... | step 3 |
| `ENROL_STOPPED`, `ENROL_LOST` | Enrolment stopped. The code no longer works. / Lost the connection. Nothing was enrolled. | alerts |
| `could_not_enrol(cause)` | Could not enrol: <cause>. | alert |

`curvyo-ui-core::connector_cloud_text` (new):

| Name | Text | Where |
|---|---|---|
| `CONNECTORS_HEADING` | Connectors | Machines tab |
| `PATH_CLOUD`, `PATH_LAN` | Through the cloud / On the local network | path word, Path row, line 2 |
| `NOT_VERIFIED`, `NOT_VERIFIED_WORD` | The connection to this machine could not be verified. / Not verified | link line, state line / row, cause |
| `MACHINE_OFFLINE`, `OFFLINE_WORD` | Machine offline / Offline | state line, refusal / row |
| `CONNECTION_LOST` | Connection lost | reused from `0064` (TypeScript today, moves here) |
| `owner_disabled(connector)`, `OWNER_DISABLED_WORD` | Owner disabled: Laser PC takes no start through the cloud. / Owner disabled | state line / row, cause |
| `room_deleted(connector)` | Laser PC was deleted on the server. Enrol it again to reach it through the cloud. | state line |
| `update_connector(connector, has, needs)`, `UPDATE_WORD` | Update the connector: Laser PC runs 0.4.2, this app needs 0.5.0 or newer. / Update the connector | link line, state line / row, cause |
| `REMOVED_WORD` | Removed from your devices | cause |
| `ENROLLED_ELSEWHERE_WORD`, `enrolled_elsewhere(connector)` | Enrolled elsewhere / Laser PC was enrolled by another owner. It takes no jobs from your devices now. | row 2a, cause / state line |
| `CLOUD_TOO_OLD` | This cloud must be updated for machines | Enrol cause (22.4) |
| `EXITS_AFTER_JOB` | The connector exits after this job | cause, second line |
| `stop_not_sent(connector)` | Stop did not reach Laser PC: it cannot be reached. | second line (also "Pause did not reach ...") |
| `not_received(percent)` | Not received completely (50 %) | refusal |
| `job_end_text(end)`, `stopped_by(line, client)`, `interrupted_stopped(line)`, `interrupted_unclean(line)` | 22.6's table | state line |
| `machine_state_text(state)` | Idle / Running 42 % / ... | row line 2 |
| `connector_row_name(...)`, `connector_pick_label(...)` | Laser PC, connector, through the cloud, idle / Connector: Laser PC | names |
| `ROTATE`, `ROTATE_ARMED`, `must_pair_again(names)` | Rotate credentials / ... a running job goes on. / Must pair again: Laptop, Workshop PC | Connectors body |
| `log_changed(connector, which, seen_at)` | Laser PC's admin log changed: ... curvyoctl log verify. | warning |
| `KEYRING_BEHIND`, `start_waits(connector)` | This machine has not seen your latest change. / Waits until Laser PC has seen your latest change | body, second line |
| `refused_job_running(connector)` | Laser PC refused: a job is running. | enrol form; S5 |

Reused: `BROWSER_OTHER_TAB`, 0096's "This device was removed from your devices.", the `0064`, `0127`, `0128`,
`0132` and `0134` words (TypeScript in `connectorText.ts` today; they move into `connector_cloud_text` only where
this slice formats them with a name or a number). Tests: every sentence naming a button contains its constant;
`job_end_text` is exhaustive over the end reasons and contains none of the words cloud, app, token, log, account.

### 22.15 Cannot be designed as written: answered (architect, 2026-12-23)

The questions these notes put to the architect and the product owner, with the answers of the reconciliation
(`adrs.md` §d.7, where each is worked out; the notes above are corrected to them).

| Item | Question | Answer |
|---|---|---|
| A1 binding | how a machine profile names a cloud connector, and how the app knows a LAN-paired and an enrolled connector are the same | the group's devices-list entry of the connector lists the bound profiles (`profiles`); the machine record's `lan_spki_sha256` equals the LAN pairing's pinned key hash (22.5) |
| A2 end reason | `Status` carries the end of 22.6's table | `Status.stopped_by` for a stop, the job list's `interrupt_cause` (`stop`, `signal`, `unclean`) beside `interrupted_at`; the rest as built |
| A3 fingerprint at enrolment | the identity or the TLS key | the identities, 0096's 16-character form, both ways; "Key" of a cloud-bound machine the same |
| A4 moved owner | can the old group learn that the connector left | yes, when the old cloud is reachable: the connector removes itself from the old room's keyring; row 2a "Enrolled elsewhere" (22.4, 22.8); else "Offline" |
| A5 rotation | who gets new credentials; where "must pair again" comes from | a LAN caller (app or `curvyoctl`) is renewed; a caller through the cloud needs no token; the names are `Rotated.unpaired` |
| A6 exit flag | `Status` says "exits after this job" | yes, `Status.exit_after_job` |
| A7 who enrols | owner only | yes: the connector refuses `Enrol` from a member; the app shows Enrol only to a device-group admin (22.3) |
| A8 a second enrolment | `reset` (ADR 0071) or a fresh enrolment (m3wr) | refused without `--replace`; `--replace` moves it (22.12); ADR 0071 amended |
| A9 the flag word | `--cloud` or `--relay` | `--cloud` (D16 decided) |
| A10 Stop in the removal | J5's removal dialog | not offered (D11 accepted; J5's sentence withdrawn) |
| A11 member start through the cloud | ADR 0070 decision 2 or `0128` | ADR 0071 decision 7 (Frages 244 A, 245 A): waits for an owner's confirm, `0128`'s words |
| P1 criterion 82 | "link lost" | reworded "Connection lost" in the spec |
| P2 criterion 69 "listed with their online state" | in the Connectors section and the Connector pick | as 22.4 (a reading, no change of the criterion) |
| P3 criterion 83 | Pause works too (D15) | yes; criterion 83 names it |

### 22.16 For the customer, through the lead: Frage 1tx9 (CLOUD-START-WARN)

Answered **C** by the customer on 2026-12-26 (`specification.md`, "Answered"; A, the armed first start, and B,
once per connector and device, declined). These notes were designed for A and are amended (22.6): no warning in the
app, the guide says it.

### 22.17 Proposals (vetoable at the demo) and open UX questions

D1 Stop and Pause stay enabled while the connection is lost or being made, greyed only when no path can carry
them (S1). D2 Enrol only for an owner, absent for a member. D3 LAN-only connectors are not in the Connectors
section. D4 New machine on a connector row. D5 no "forget connector". D6 the Connector pick row only with a
group on a cloud. D7 "Offline" never while a job was last known running. D8 (withdrawn 2026-12-26, Frage 1tx9 C) the start warning as an armed
accent Start. D9 "Stopped at line n by <client>". D10 no automatic retry for 60 s after a failed
verification. D11 no Stop in the device removal. D12 "Must pair again" stays for the session. D13 the log
warning for owners only, with OK. D14 the keyring line only after 5 s. D15 Pause works with an old connector.
D16 `--cloud`. D17 `rotate --confirm <name>`. D18 the Connectors section after the machine list. D19 the
path word in the footer heading row, not in the state line. D20 the enrol form under the Connectors heading
and from the pick. D21 the "Connector" label in a cloud-bound trust block. D22 Remove only in "Deleted on the
server". D23 "Not received completely (50 %)". D24 console link lines once per change. Settled by the architect on 2026-12-23 (`adrs.md` §d.7), no longer
vetoable here: D7 (now criterion 84's text), D11 (ADR m3wr J5's sentence withdrawn), D16 (ADR 0071 amendment).
New with the reconciliation: row 2a "Enrolled elsewhere" (22.4) and the Enrol cause "This cloud must be updated
for machines" (Proposals, vetoable at the demo).

- **CONN-CLOUD-PLACE:** the Connectors section in the Machines tab (22.4) / a Connectors block in the Share
  tab's My devices. Default: the Machines tab (the connector is a machine's way, and the footer that drives
  it is the Operations tab's).
- **CONN-CLOUD-PATH-WORD:** the path in the footer heading row (22.6) / in the state line. Default: heading
  row (the state line holds the job).
- **CONN-CLOUD-ROTATE:** armed action (22.9) / Inline confirm with a sentence. Default: armed (the Armed
  action rule of the panel; the armed name carries the consequence).

### 22.18 Review checklist (d)

1. No cloud or no group: no Connectors section, no Connector pick, no path word, no console Cloud line, the
   connector and the app as today (criterion 90).
2. Enrol: `curvyoctl enrol` prints the code (5 minutes); Enrol in the Connectors heading (owner only); the
   code field greys Connect until 8 characters; compare shows name, key, the four words identical to
   `curvyoctl`, both sentences; focus on the group, never Pair; Pair enrols, Words differ stops on both sides;
   every failure word for word; no notice; the new row open, focus on its header.
3. Browser on another network: the row "Through the cloud · Idle"; New machine; the Connector pick; send a
   job, see progress and the result as from the desktop; the job log names the browser (criterion 93).
4. Path: a desktop with a LAN pairing shows "On the local network"; pull its LAN cable: "Through the cloud"
   at once on the row, the Path row and the footer (criterion 92).
5. Link loss during a job (cable pulled at the client, then at the connector): "Connection lost", bar and
   counts held, elapsed stopped, Stop and Pause enabled; Stop pressed: "Stop did not reach ..." after 10 s or
   the stop arrives; return: true state in one frame, announced once (criteria 82, 117).
6. Offline: the computer switched off with no job: "Offline", Send job greyed "Machine offline", a racing
   send refused; never "Offline" while a job was last running.
7. No start warning (Frage 1tx9 C): the first cloud Start sends at once, no armed state, no sentence; the LAN
   path as before; the connector guide carries the paragraph.
8. Refusals: the transfer cut at 50 percent: "Not received completely (50 %)", one byte changed: "Hash
   mismatch" or the not-verified sentence; nothing reached the virtual GRBL; Start greyed (criterion 113).
9. Not verified (key swap, replay, reorder, drop): the sentence in link line and footer, "Not verified" on
   the row, every job button greyed with it, no retry for 60 s, Test retries (criterion 71).
10. Member: no Enrol, no Rotate, no log OK; start waits for an owner with `0128`'s words (criterion 73).
11. Removal: the removed device's alert and "Removed" greying; the owner's device sees the job run on; no stop
    in the removal (criterion 74).
12. Owner disabled, room deleted, update the connector: each word, each greying, Stop and Pause per S1, LAN
    still working where paired (criteria 76, 83, 87).
13. Rotate credentials mid-job: armed name says the job goes on; the new key; "Must pair again" names; the job
    stream unchanged (criteria 80, 114).
14. Log changed (a line edited on the host): the warning on the owner's device, OK stores the head; `curvyoctl
    log verify` reports the line (criterion 81).
15. Keyring behind (withholding test relay): the line only after 5 s, a start waits with its words, Stop
    never waits (criterion 75).
16. End words: each reason of 22.6's table from the virtual GRBL; none names the cloud, the app or a token
    (criterion 119).
17. Exit: first SIGTERM mid-job: the console line, Send job greyed "The connector exits after this job",
    Pause, Resume, Stop work from the browser; the job completes and the connector exits; second signal: the
    interrupted line and the end word (criterion 124).
18. `curvyoctl status`, `rotate`, `log verify`, `enrol --replace` word for word (criterion 89).
19. Keyboard-only run of every step; screen reader names and the one announcement per state; coarse targets;
    244px with long names; both themes.

## 23. e: operations

Authority: `specification.md` criteria 87 (the operator's half), 96 to 102, 104 to 108; ADR rz9m (backup,
metrics, image), ADR 1zr0 (the admin socket); 7.6 (`admin rooms`, `admin delete-room`), 14.7 and 15.11
(operator text style), 15.7 and 15.8 (the admin view and its room table). Slice e has almost no app surface:
**the admin view gains one column, the admin command one column and one sentence; everything else is
operator text** (one fact per line, the next step in every error, no names or content, 4.2). Nothing else is
added to the app **(Proposal E1)**. Operator texts live in `curvyo-sync-server`, not in `curvyo-ui-core`.

### 23.1 A connector's room for the operator and the admin (criterion 87)

**`curvyo-sync-server admin rooms`** (7.6) gains a column at the right:

```text
ROOM                              SIZE     RECORDS  DEVICES  LAST ACTIVITY     CONNECTOR
3fa9c2d1e07b4a55c0de11aa98b2f310  412 MB    18204        3   2026-12-09 14:02
7be01c44a2d95e3f810c6a7d22e9b041   12 KB       38        3   2026-12-23 09:14  online since 2026-12-23 09:14
c40d9a17e6b2f58d3a1e09c7b4f62d85    9 KB       21        2   2026-12-20 18:40  offline
```

CONNECTOR is empty for a room that is not a connector's, "online since <UTC time>" while the connector's
connection is admitted, "offline" otherwise; it is the only thing said about a connector (no name, no
machine, no job, criterion 87's "cannot start, stop or read a job"). How the server knows a room is a
connector's (23.5 A1, answered): the room is linked with the kind `machine` (clouds with accounts, stored)
or the connector's connection sent the frame `Serving` since the server started (memory); "online since" is
that connection's admission time. On a cloud without accounts a connector's room is blank after a server
restart until its connector reconnects (within a minute).

**`admin delete-room <id> --confirm <id>`** on a connector's room answers, in place of 7.6's last sentence:
"Deleted room <id> (12 KB). Its connector falls back to its local network; a running job goes on."
(the consequence, S2 of 22.2). Nothing else changes in the command; the connector reports "cloud room
deleted" (22.12) and the group's devices show "Deleted on the server" (22.11).

**The admin view** (15.7, 15.8): the room table of Disable and Delete gains the column **Connector**
("Online since 09:14", "Offline" or "-", the same source), after Online, because disabling an owner ends
remote starts on that connector (criterion 76) and the admin should see it before confirming. 15.8's
sentence "The view never says workspace, machine or device" becomes "never says workspace or device; it
says connector only where the server knows it" **(Proposal E2)**. The admin view gets **no** room list
and **no** Delete room of its own: criteria 13 and 87 give removal to the operator (Frage tssy A, answered 2026-12-26 in
`specification.md`).

### 23.2 Operator texts of slice e (criteria 96, 101, 102, 105)

| Command or moment | Lines |
|---|---|
| `curvyo-sync-server healthcheck` (96; the image's health check) | exit 0 and "ok: serving on 127.0.0.1:8787, data directory format 4"; exit 1 and "not ready: <cause>" ("the data directory is not open yet", "no answer on 127.0.0.1:8787 in 2 s") |
| `admin backup <directory>` (101) | "Backing up 20 rooms (1.4 GB) to /backup/2026-12-23 while serving" then "Backup written: 20 rooms, 1.4 GB, consistent at 2026-12-23 14:02:11 UTC"; failures "Could not write /backup/2026-12-23: <cause>. The data directory is unchanged." and "/backup/2026-12-23 is not empty. Choose an empty directory." |
| starting on a restored copy (101) | the usual start lines; nothing says "restored" (a restore is a copy of the directory, ADR rz9m) |
| start after SIGKILL (102) | only when the start cut torn tails: "Cut unfinished writes in 2 rooms; they were never acknowledged." (no room id); otherwise the usual start lines, because the server cannot tell an unclean stop from a clean one (`adrs.md` §e.7, 23.5 A3) |
| shutdown signal (105) | "Stopping: closing 12 connections" then "Stopped: everything stored" within 10 s; a second signal: "Stopping now" |

Each line is one fact; none names a room id with content, an account with a room, or a device. The metrics
names (98) are the architect's fixed word list (rz9m decision 5); there is no UI for them.

### 23.3 The guides' words (criteria 95, 106)

The connector guide and the operations guide use the app's and the console's words exactly, so a maker who
reads one finds it in the other: "Enrol", "Connectors", "Through the cloud", "On the local network",
"Rotate credentials", "Must pair again", "Update the connector", "Machine offline", "Deleted on the server",
"Owner disabled", "The connection to this machine could not be verified.", "cloud only", `curvyoctl enrol`,
`rotate`, `log verify`, and the console lines of 22.12 and 23.2 verbatim. No screenshot of a state text (the
text is the source; a test greps the guides for the constants of 22.14) **(Proposal E3)**.

### 23.4 For the customer, through the lead: Frage tssy (CLOUD-ADMIN-ROOM)

Answered **A** (operator only) by the customer on 2026-12-26 (`specification.md`, "Answered"; B, Delete room in
the admin view, declined). These notes are as designed (23.1).

### 23.5 For the architect: answered (2026-12-23)

| Item | Question | Answer (`adrs.md` §d.7) |
|---|---|---|
| A1 a connector's room | how the server tells a connector's room from a workspace; does the security document's sentence change | by the link kind `machine` (stored) or the connector's `Serving` frame (memory); the security document's "cannot tell a machine room from a workspace" is replaced by the exact sentence in `adrs.md` §d.5 §6 (23.1) |
| A2 backup command | name and output | `curvyo-sync-server admin backup <empty directory>`, 23.2's words |
| A3 the unclean start | does the start report dropped records | only cut torn tails, by rooms, in one line (23.2); no clean-stop marker exists |

### 23.6 Review checklist (e)

1. `admin rooms` with an online and an offline connector and a workspace room: the column word for word,
   empty for the workspace.
2. `admin delete-room` on a connector's room: the sentence; the connector's console line; the devices show
   "Deleted on the server"; a running job goes on.
3. The admin view's Disable confirm for an account with a connector: the Connector column; no other change.
4. Health check, backup (while 5 devices write), the restored start, the start after SIGKILL and the shutdown:
   each line word for word, no name or id with content in any (criterion 99's marker grep).
5. The guides: every word of 23.3 present and spelled as the UI spells it.
