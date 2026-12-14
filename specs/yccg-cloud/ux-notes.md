# yccg Curvyo cloud: UX notes

Status: Draft for Ready. Owner: ux-engineer, 2026-12-09. **Slice a (PRs a0 to a4) in full; sub-slice
b1 in full (section 14, 2026-12-13); b2 to e as an outline only (section 12): each gets its full
notes when it starts.**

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
  in full in section 14.** For b2 to b4, in the Account block of 14.1: **Link to my account** with
  its one-sentence fact (30). The unlock step after sign-in in a fresh browser: **Restore my devices**
  with recovery code or passkey (31), the honest text and "Start over with an empty cloud space"
  behind a destructive confirm (32). "This cloud requires a login" (29), "this cloud requires a
  newer Curvyo" (41), "Sign in again" with sync paused (42, building on 14.3's "Your sign-in has
  ended."), desktop sign-in through the system browser (40), the session list (b3). The **admin view**
  (accounts, quotas, login required with its counts, disable with the room table of 34, delete with
  typed name): open question where it lives (a separate admin page of the web app, Proposal, versus
  a Share tab block); settings with a fresh sign-in (36).
- **c Cloud documents in the browser.** File tab: one section per cloud by name (66) with the
  workspace list (place mark "in the cloud" / "on this device only", 45) and **Recent** (at most 12,
  thumbnails from the `0095` document row, placeholder first without moving rows, 45, 46, 65),
  virtualised rows and thumbnail fetch near the view (48), open with a cancellable progress (47),
  **Keep on this device** (53), "not available offline" (52), Remove from Recent, Clear Recent,
  "Keep a recent list" (50), New workspace in a browser (44), "Save to cloud" never the default
  for a file from disk (60), the full state of 7.2 in the File tab (58). Desktop shows the same
  lists beside local workspaces (61); no cloud, nothing new (62).
- **d Connector through the cloud.** Machines tab: enrol by code with the `0096` code field, check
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
