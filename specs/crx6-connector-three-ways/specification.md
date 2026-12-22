# Connector in three ways: on this PC, on a mini PC, built into the machine, each set up from Curvyo

Status: Done (PR #738; criterion 19 checked on Linux only; Fragen fy9f and jf5e open with defaults)
Priority: Should
Origin: Customer, 2026-12-21 (product-owner input, translated): the connector is run in three ways and each must be fully set up from Curvyo. (1) On the normal PC: Curvyo starts it and controls it fully, the whole connector can be set from Curvyo, never a manual start. (2) On a mini PC (NUC, Raspberry Pi) at one or two or three machines: from Curvyo he says "the laser hangs here" and does the settings; "I think today I still have to tell the connector what machine it is; that must go from Curvyo too." (3) Installed directly on a machine (embedded Linux on a mill): the connector can be configured to be exactly this machine; parameters can still be changed, but the machine itself does not change. Why parameters stay editable: he swapped a 10 W laser for a 40 W head and the end stops moved; he wants to set that in Curvyo without going to the machine. Everything marked **(Proposal)** is the product owner's and vetoable at the demo.
Requirements: extends R-MFG-011 (connector), R-MFG-016 (machine settings). No new requirement id (Proposal).

## User value

As a maker I want to set up my machine connector from Curvyo, wherever it runs (on this PC, on a small computer next to the machine, or inside the machine), so that I never open a terminal to tell it which machine it drives, and so that the machine's fixed identity stays fixed while its parameters stay editable.

What other tools do: LightBurn has no separate connector; OctoPrint and Mainsail are set up in their own web page on the Pi, and Klipper's machine file is edited by hand. **We do better (Proposal):** one setup form in the Curvyo app, the same for a connector on this PC and on another computer; and a way to pin a connector to exactly one machine.

## The three ways, what exists today (verified 2026-12-21)

| Way | What works today | What is missing |
|---|---|---|
| 1. This PC | `0169` (Done, PR 561): the app writes `connector.toml` from `LocalSettings` (`curvyo-connector-core/src/launch.rs`), starts and stops the connector (`curvyo-app/src/connector_local.rs`). After a crash the status reads "Stopped unexpectedly: <last line>" with an enabled **Start** and no restart by itself (built; Frage cw3q B keeps it). | The form has no laser/mill choice (the `spindle` flag on `grbl-serial` and `grbl-tcp` is never set by the app). A killed connector shows a stale last line, no exit status. The binary is not shipped with the app (`0169` plan item 12, waits for a release workflow). |
| 2. Mini PC | The wire messages `ListPorts`/`Ports`, `GetConfig`/`Config`, `ApplyConfig`/`ConfigApplied` exist (`curvyo-connector-core/src/message.rs`); an owner swaps the controller live; maintenance mode for first setup (ADR 0071); "Find connectors" (`0173`, Done); systemd unit (`docs/guides/connector-service-linux.md`). | Only `curvyoctl` sends these messages. The app never does, so "tell the connector what machine it is" still needs `curvyoctl`. One connector serves one controller (`0177`). |
| 3. In the machine | Only per-setting locks of controller values (ADR xw54: `[locks]`, set anywhere, lifted at the host). | A way to pin the connector's own identity (name, kind, connection and baud). Editable machine parameters at the connector (`bkdk` slice 1b, `cac8`) are not built. No deb, no ARM build, no Pi image. |

## Slices (each tryable end to end in the desktop app; build order; Proposal)

1. **Set up a connector from the app** (way 2 for one machine, and the way-1 form gap).
2. **A fixed machine** (way 3). Shares the form and the config messages with slice 1.
3. **Way 1 rest:** the exit status after a crash; the binary ships with the app (waits for a release workflow).

Slices 1 and 2 are Ready. Slice 3's first criterion (18) can be built any time; criterion 19 waits for the release workflow.

## New operations (one-line meanings, for the customer to veto)

- **Set up a connector:** the app reads a paired connector's setup (`GetConfig`), shows it as the form of `0169` (its "Connector program" group), and sends the changed setup back (`ApplyConfig`); the connector then drives the machine the form describes. It writes nothing to the controller.
- **Machine kind (Laser or Mill):** says whether the connector expects laser mode or a spindle (the existing `spindle` key); nothing else.
- **Fixed machine (slice 2; Frage b0ym, answer B):** a mark in the connector's `connector.toml` that freezes the machine's identity (its name, its kind Laser or Mill, its connection port or address, and its baud rate) against changes over the network, so that the connector stays exactly this machine; it freezes no machine parameter and is set and lifted only on the connector's computer.

## Slice 1: Set up a connector from the app

**What changes in the demo (Proposal).** For a paired connector on another computer, the Connector group of the Machines tab shows the "Connector program" form (after the trust block, before the Controller block; layout in `ux-notes.md`): name, machine kind (**Laser** or **Mill**), connection (**Serial port** or **Network machine**), the port picked from the ports the connector itself lists, baud rate. For an owner, changing a value shows **Not applied** with **Cancel** and **Apply**; Apply changes what the connector drives, as `curvyoctl apply-config` does today, and the form then shows the connector's answer. A member sees the same values as plain text with "Only an owner changes the connector setup." A fresh connector in maintenance mode is reached by typing its address and pressing **Test**: the block reads "Not set up yet" with the connector's key fingerprint, and the app sets it up with the same form, without `curvyoctl`. The local start form (`0169`) gains the same Laser/Mill choice and is the **same form** with a different carrier: this PC writes the file, another computer receives `ApplyConfig`. The browser build is unchanged except that the copy text carries Mill.

**Meaning decisions (Proposal).**
- The form edits what `LocalSettings` already holds, plus the machine kind and, on another computer, the name. Other controller kinds (HPGL, GPGL, Smoothieware, Duet, LinuxCNC) are shown read-only as their kind and name with "Set with curvyoctl on this connector"; they join the form per family later. An apply never changes their keys, and never turns them into the fake controller.
- A remote Apply sends `listen`, `owner`, locks, addons and inputs back unchanged: an untouched Apply leaves `connector.toml` byte-identical. Listen port, Reachable and Announce are not in the form on another computer (`ux-notes.md` X4).
- Apply restarts the controller link, not the connector process, as `ApplyConfig` does now. It is refused while a job is held or running **and** while the machine is jogging, framing, focusing or pulsing (the connector's check is extended to these states, because swapping the link mid-move leaves the motion unstopped; ADR 0071 A16).
- The first setup of a fresh connector uses the maintenance-mode step of ADR 0071 (30 minutes, first applier becomes owner, trust on first use). The app shows the presented fingerprint, so the maker can compare it with the connector's console line; comparing is offered, not forced, as for `curvyoctl` without `--fingerprint`. A key that differs between Test and Apply is refused before anything is sent.
- A connector in maintenance mode never announces itself (accepted `0173` criterion 20), so it is reached by typed address plus Test, not through Find connectors. Whether it should announce is Frage jf5e.

**Criteria.**

1. Given a paired connector on another computer and an owner app, when the form opens, then the app sends `GetConfig` and shows name, kind (Laser or Mill from `spindle`), connection, port and baud as the connector holds them; nothing is written.
2. Given the serial connection, then the port pick lists the ports the **connector's** computer reports (`ListPorts`), not this computer's; "No ports found" when none; a chosen port that is not listed stays chosen and reads "Not found"; "Fake controller (no machine)" is offered last.
3. Given a changed value and the press of Apply, then the app sends `ApplyConfig` with the whole setup, the connector answers `ConfigApplied`, and the form shows the connector's answer (read back with `GetConfig`), not the typed value; a refusal (`InvalidConfig`) shows the connector's words with the field named, the draft stays, and nothing else changes (recording connector: exactly one `ApplyConfig`). An Apply with no change leaves `connector.toml` byte-identical, including `listen`, `owner`, locks, addons and inputs.
4. Given Laser or Mill chosen, then `connector.toml` carries `spindle = true` for Mill and no key for Laser, on `grbl-serial` and `grbl-tcp`, by both carriers (file and `ApplyConfig`); the Mill choice is also in the local start form of `0169`, and a golden in `tests/fixtures/` covers both. The browser build's copy text emits `spindle = true` for Mill and matches the goldens.
5. Given a member, then the form shows name, kind, port and baud as the connector reports them in `Welcome` (nothing when no controller is attached), read-only as text, with "Only an owner changes the connector setup."; no `GetConfig` and no `ApplyConfig` is sent from it.
6. Given a connector in maintenance mode at a typed address, when Test is pressed, then the block reads "Not set up yet" with the connector's key fingerprint, and the form is shown empty (name and kind preset from the machine) with the ports the connector lists; after Apply the connector is configured, the app is its owner (the token is stored) and the maintenance window is gone (`0128`, ADR 0071 behaviour unchanged; no new way around the key check). "Find connectors" is unchanged (`0173` criterion 20); a missing credential store stops the setup before anything is sent.
7. Given a controller kind the form does not edit, then its kind and name are shown read-only with "Set with curvyoctl on this connector"; Apply is not offered for them and an apply never changes their keys, by either carrier.
8. Given a job held or running on the connector, or the machine jogging, framing, focusing or pulsing, then Apply is greyed beforehand with "A job is running" and the draft stays; given a job started between the press and the answer, then the connector refuses with its own reason, which the form shows, and the typed values stay.
9. Given the desktop app on a connector it started itself (`0169`), then the form is the local start form: a draft, **Start** writes the file, and the settings apply at the next start, as `0169` criterion 7 says (this stands until Frage fy9f is answered; default B). Given the browser build, then the Connector group shows "Needs the desktop app" as before, there is no browser setup group, and the local start form stays the copy form.
10. Given the gate, then the form's state decision (editable, read-only for a member, read-only for another controller kind, which rows are frozen) is one pure function in a `*-core` crate with a table test; no wall-clock sleeps; no `format_version` change of the project; `connector.toml` gains no key in this slice (the existing `spindle` is used).

## Slice 2: A fixed machine

**What changes in the demo (Proposal).** On the connector's computer the maker marks the connector fixed (`curvyoctl fixed on` run on the host, or a key in `connector.toml`). The app then shows the form's **name, kind, connection (port or address) and baud rate** as plain text with "Fixed to this machine at the connector <name> · curvyoctl fixed off"; every other value of the form (Require Home, homing timeout, log level) stays editable, and every machine parameter in Curvyo (travel, power, rates in the Settings tab or, later, bkdk slice 1b) is untouched by the mark, so the 10 W laser swapped for a 40 W head gets its new travel and power in Curvyo with no walk to the machine. Setting and lifting the mark is possible only on the connector's computer.

**Meaning (Proposal).** The mark is the machine's identity lock, the sibling of a setting lock (ADR xw54): a setting lock freezes a controller value; this mark freezes what the connector **is** and how it is wired: name, Laser or Mill, connection (port or address) and baud. It reuses xw54's rule for "on the host" (same-host peer and the `curvyoctl` client kind), so the app can neither set nor lift it, also not the app on the connector's own computer. Fixed by Frage b0ym, answer B.

**Criteria.**

11. Given `fixed = true` in `connector.toml` (config format 10), then the connector refuses an `ApplyConfig` that changes name, controller kind, connection (port, host), baud rate or machine kind with `InvalidConfig` naming the field ("fixed to this machine at the connector"); the whole message is refused, so a change is never half done. No new error code.
12. Given the mark, then `GetConfig` reports it, and the app shows the four identity values (name, kind, connection, baud) as text with the reason; an owner's Apply of the other rows (Require Home, homing timeout, log level) works as before.
13. Given a request to set or lift the mark, then an app on any host (including the connector's own computer) gets `LockedAtConnector`, `curvyoctl` from another computer gets `UnlockLocalOnly`, a member gets `OwnerRequired`, and `curvyoctl` on the connector's computer sets and lifts it; each change is one `admin.log` line; in maintenance and configured mode alike.
14. Given a fixed connector this app started itself, then Start refuses to write a file whose identity keys differ from the fixed one, naming the field; the app neither sets nor lifts the mark.
15. Given a fixed connector and an owner who changes a non-identity row (for example the homing timeout), then `ConfigApplied` answers normally, the new value holds after a restart, and the mark is still set. Given the same owner changing the baud rate, then the connector refuses with `InvalidConfig` naming the baud field.
16. Given a connector that is not fixed, then nothing changes from slice 1. Given an older connector, then it refuses a file with `fixed` as written by a newer version (format 10).
17. Given the gate, then the rule `identity_change(old, new)` is a pure function in `curvyo-connector-core` with a table test over name, kind, connection, baud and the editable rows; golden `connector.toml` files with and without the mark (formats 1 to 9 load unchanged); no wall-clock sleeps.

## Slice 3: Way 1 rest

**What changes in the demo.** A local connector that dies shows why, including how it ended (a killed connector no longer shows an old last line as its reason), and the existing **Start** button; it is never started again by itself (Frage cw3q, answer B; built). A fresh install of the app starts a connector with no extra download.

**Meaning (Proposal).** The app never restarts a crashed connector on its own; the maker sees the reason and presses Start (built). A job that was running is never resumed by itself (the machine state is unknown after a crash); the maker starts again from the app's existing recovery (`specs/0132`). This works within the app session that started the connector; after an app restart a dead connector reads "not running".

**Criteria.**

18. Given the app started the connector and it exits unexpectedly (not by Stop, and not by the app closing), then the Status says "Stopped unexpectedly" with the last output line and the exit status (for example exit code 101, or signal 9; exact text per `ux-notes.md`) and **Start** is offered; the app does not start the connector again by itself (test with an injected child and clock, no wall-clock sleeps; SIGKILL and a panic each show a reason).
19. Given a release build of the app, then the connector binary stands next to the app's executable and Start finds it (`0169` criterion 11 no longer fires on a standard install). **Depends on a release workflow that builds and bundles the sidecar (`0169` plan item 12); not buildable before it.**

**Notes of the build (slice 3).** A connector stopped from outside with a clean exit reads "Stopped unexpectedly (exit code 0)": the app only knows it was not stopped by Stop or by closing. The last output line is shown whole, with no cap.

## Relation to other stories

- **`0177-connector-multi-machine` (Draft):** several machines per connector stays there. This story's slice 1 builds the one-machine form that `0177` slice 2 (add, rename, remove machines) extends; `0177` takes the form over and adds the machine list; `fixed` and `[locks]` move per machine in its format. Way 2 with "one or 2-3 machines" is whole only when both are built. Note: `0177` names "config format 4"; the connector's `CONFIG_FORMAT` is already 9 (`curvyo-connector-core/src/config.rs`) and this story's slice 2 takes 10, so the number there is stale and its architect picks the next level. A dated line is added there.
- **`bkdk-canonical-machine-interface` (slice 1b) and `cac8-machine-follows-the-controller`:** editable machine parameters at the connector (travel, power, rates) live there; the form must not grow those fields. This story only guarantees that the fixed mark does not freeze them (criteria 12, 15).
- **`0169-connector-launch`:** this story reopens its form (adds Laser/Mill) and adds the exit status to its criterion 20; "no restart by itself" stays (Frage cw3q, answer B). Frage fy9f may change its criterion 7.
- **`0173-connector-network`:** discovery is used, not changed; "Not set up yet" appears at Test, not in Find connectors (unless Frage jf5e is answered A).
- **ADR xw54 (setting locks), ADR 0071 (maintenance mode), ADR 0107 (local connector):** reused, not changed, except the new mark of slice 2 and the extended refusal of slice 1.

## Out of scope

- Several machines per connector (`0177`).
- Editable machine parameters at the connector, their storage and their sync (`bkdk`, `cac8`).
- Installing the connector on another computer from the app (copying a binary, creating a service, SSH).
- Updating the connector from the app.
- Other machine families' connection forms (HPGL, GPGL, Smoothieware, Duet, LinuxCNC) in the form.
- A phone app or the browser build starting or setting up a connector (the browser build cannot pair; it keeps the copy form).
- Listen port, Reachable and Announce of another computer's connector in the form.
- Autostart at login, tray icon (`0169` Out of scope stands).
- Restarting a crashed connector by itself, with or without a limit; resuming a job after a crash; a Start button in the Operations footer.
- Packaging (`.deb`, ARM build, Pi image); see Later.
- Per-user rights beyond owner and member (`0128`).

## Later

- Packaging: a `.deb` for the connector, an ARM build, a ready-made Raspberry Pi image (Frage rm5b, answer A, 2026-12-21: later; until then the install is by hand per `docs/guides/connector-service-linux.md`).
- An automatic restart of a crashed local connector, only if the customer asks for it (Frage cw3q, answer B: not now).
- A pre-set image of the connector for one machine's embedded Linux (way 3 is whole for a person who installs it by hand; shipping inside a vendor's image is the vendor's).
- Other machine families in the form, one per story.

## Dependencies

- Slice 1: none beyond what is built (`0128`, `0169`, `0173`); a test seam for the connector's port directory (tester).
- Slice 2: slice 1; ADR xw54's "on the host" rule; config format 10 (`adrs.md` C8 to C13).
- Slice 3: criterion 18 none; criterion 19 a release workflow that builds the connector binary and bundles it (`0169` plan item 12; no spec for it yet, to be raised by the lead).
- `0177` slice 2 builds on slice 1.

## Answered (2026-12-21)

- **Frage b0ym (FIXED-MEANING): B.** The fixed mark freezes name, Laser/Mill, connection (port or address) **and baud**; it is set and lifted only on the connector's computer (`curvyoctl` on the host or the file), never from the app. Machine parameters (travel, power, rates) stay editable from Curvyo; baud is frozen and is not an editable example anywhere. Applied in slice 2 and criteria 11 to 17.
- **Frage rm5b (PACKAGING): A.** Packages (`.deb`, ARM build, Pi image) come later; until then the connector is installed by hand per `docs/guides/connector-service-linux.md`. Applied in Out of scope and Later.
- **Frage cw3q (CRASH-RESTART): B.** When the local connector crashes, the app shows the reason and a **Start** button only; it does not restart by itself and never resumes a job. Applied in slice 3 and criterion 18; the built behaviour needs no further criteria.

## Open questions

**Frage fy9f (APPLY-LOCAL): Apply on this computer, and the desktop Copy form.** On this computer the form is a draft that Start writes; while the connector runs, a change waits with "Applies at the next start" (accepted `0169`). Which behaviour?
- **A.** While the connector this app started runs, the form gets the same Apply slot as for another computer: Apply sends the change to it and it applies now (no Stop and Start); "Applies at the next start" goes. Stopped, the draft and Start stay as built. The desktop Copy form for another computer's address goes (it showed defaults, not that connector's setup; the live form replaces it); the browser keeps it. The app must be an owner of the connector it started (architect).
- **B.** As built: draft, Start writes, "Applies at the next start". Only another computer has Apply. The desktop Copy form for another computer's address stays, but shows only while that connector is neither paired nor in maintenance, so two "Connector program" sections never stand in one Connection group.
- **C.** An Apply button that writes the file now; the change still applies at the next start. The Copy form goes as in A.
- Recommendation: **A** (one form behaves one way wherever the connector runs, and a Laser/Mill or port change needs no restart). It changes accepted `0169` behaviour (criterion 7, L3), hence the question.
- **Default if unanswered: B (keep as built).** Slice 1 is built with B and the Copy form kept (criterion 9) until the customer answers; A or C is then a follow-up on the same form.

**Frage jf5e (MAINT-DISCOVER): Should a fresh connector announce itself?** A connector in maintenance mode (no `connector.toml` yet) does not announce itself today (accepted `0173` criterion 20), so it does not appear under "Find connectors".
- **A.** It announces itself in maintenance mode with a mark (TXT `setup=open`), so Find connectors lists it as "<address> · not set up yet" and a pick focuses the form's Name. Changes accepted `0173` criteria 20 and 13.
- **B.** No: the maker types the address and presses Test, which shows "Not set up yet" with the fingerprint (criterion 6). Works on macOS and Windows, where discovery is absent.
- Recommendation: **B** (the architect's: built in either case, works everywhere, and keeps `0173` unchanged).
- **Default if unanswered: B.**

## Decided by the product owner (no question; Proposal, vetoable at the demo)

- Maintenance-mode first setup by the app uses ADR 0071's fingerprint step; no new way in; the fingerprint is shown, not typed.
- Apply restarts the controller link only; a running job or a moving machine refuses it.
- Controller kinds other than GRBL stay read-only in the form for now.
- "Laser or Mill" is the existing `spindle` key, with no new `connector.toml` key in slice 1.
- Member wording "Only an owner changes the connector setup." (`ux-notes.md` X8, replaces "Setup needs an owner").
- Slice order 1 (set up from the app), 2 (fixed machine), 3 (way 1 rest; the binary needs a release workflow nobody has specified yet). The earlier draft's numbering (1, 2 = way 1 rest, 3 = fixed machine) is replaced; old criteria 11 to 13 are dropped or merged into criterion 18.
- Slice 3 keeps the exit status (a kill shows a reason instead of a stale line); a Start in the Operations footer is out of scope (`ux-notes.md` X11).

## UX notes

See `ux-notes.md` (sections 1 to 12; decisions X1 to X16, vetoable at the demo). The "Setup group" of the earlier draft is the existing "Connector program" group of `0169`, widened.

## Links

Requirements: R-MFG-011, R-MFG-016. Specs: `0128-connector-api-and-ctl`, `0169-connector-launch`, `0173-connector-network`, `0177-connector-multi-machine`, `bkdk-canonical-machine-interface` (slice 1b), `cac8-machine-follows-the-controller`. ADRs: 0071, 0107, xw54; notes `specs/crx6-connector-three-ways/adrs.md`. Guide: `docs/guides/connector-service-linux.md`. PR: none yet.
