# Connector in three ways: on this PC, on a mini PC, built into the machine, each set up from Curvyo

Status: Draft (needs architect notes and UX notes before Ready; Fragen b0ym, rm5b and cw3q open, defaults below)
Priority: Should
Origin: Customer, 2026-12-21 (product-owner input, translated): the connector is run in three ways and each must be fully set up from Curvyo. (1) On the normal PC: Curvyo starts it and controls it fully, the whole connector can be set from Curvyo, never a manual start. (2) On a mini PC (NUC, Raspberry Pi) at one or two or three machines: from Curvyo he says "the laser hangs here" and does the settings; "I think today I still have to tell the connector what machine it is; that must go from Curvyo too." (3) Installed directly on a machine (embedded Linux on a mill): the connector can be configured to be exactly this machine; parameters can still be changed, but the machine itself does not change. Why parameters stay editable: he swapped a 10 W laser for a 40 W head and the end stops moved; he wants to set that in Curvyo without going to the machine. Everything marked **(Proposal)** is the product owner's and vetoable at the demo.
Requirements: extends R-MFG-011 (connector), R-MFG-016 (machine settings). No new requirement id (Proposal).

## User value

As a maker I want to set up my machine connector from Curvyo, wherever it runs (on this PC, on a small computer next to the machine, or inside the machine), so that I never open a terminal to tell it which machine it drives, and so that the machine's fixed identity stays fixed while its parameters stay editable.

What other tools do: LightBurn has no separate connector; OctoPrint and Mainsail are set up in their own web page on the Pi, and Klipper's machine file is edited by hand. **We do better (Proposal):** one setup form in the Curvyo app, the same for a connector on this PC and on another computer; and a way to pin a connector to exactly one machine.

## The three ways, what exists today (verified 2026-12-21)

| Way | What works today | What is missing |
|---|---|---|
| 1. This PC | `0169` (Done, PR 561): the app writes `connector.toml` from `LocalSettings` (`curvyo-connector-core/src/launch.rs`), starts and stops the connector (`curvyo-app/src/connector_local.rs`). | The form has no laser/mill choice (the connector's `spindle` flag on `grbl-serial` and `grbl-tcp` is never set by the app). A crashed connector stays "Stopped unexpectedly" (`0169` criterion 20). The binary is not shipped with the app (`0169` plan item 12, waits for a release workflow). |
| 2. Mini PC | The wire messages `ListPorts`/`Ports`, `GetConfig`/`Config`, `ApplyConfig`/`ConfigApplied` exist (`curvyo-connector-core/src/message.rs`); an owner swaps the controller live; maintenance mode for first setup (ADR 0071); "Find connectors" (`0173`, Done); systemd unit (`docs/guides/connector-service-linux.md`). | Only `curvyoctl` sends these messages. The app never does, so "tell the connector what machine it is" still needs `curvyoctl`. One connector serves one controller (`0177`). |
| 3. In the machine | Only per-setting locks of controller values (ADR xw54: `[locks]`, set anywhere, lifted at the host). | A way to pin the connector's own identity (name, connection, kind). Editable machine parameters at the connector (`bkdk` slice 1b, `cac8`) are not built. No deb, no ARM build, no Pi image. |

## Slices (each tryable end to end in the desktop app; smallest first; Proposal)

1. **Set up a connector from the app (way 2 for one machine, and the way-1 form gap).**
2. **Way 1 rest: a crashed local connector comes back; the binary ships with the app.**
3. **Way 3: a fixed machine.**

Order: 1, then 3 (they share the form and the config messages), then 2 (it waits for a release workflow). Slice 2's restart part can be built any time.

## New operations (one-line meanings, for the customer to veto)

- **Set up a connector:** the app reads a paired connector's setup (`GetConfig`), shows it as the form of `0169`, and sends the changed setup back (`ApplyConfig`); the connector then drives the machine the form describes. It writes nothing to the controller.
- **Machine kind (Laser or Mill):** says whether the connector expects laser mode or a spindle (the existing `spindle` key); nothing else.
- **Fixed machine (slice 3; confirmation by Frage b0ym):** a mark in the connector's `connector.toml` that freezes the machine's identity (its name, its connection and its kind) against changes over the network, so that the connector stays exactly this machine; it freezes no parameter and is set and lifted only on the connector's computer.

## Slice 1: Set up a connector from the app

**What changes in the demo (Proposal).** In the Machines tab the Connector block of a paired connector shows a **Setup** group for an owner: name, machine kind (**Laser** or **Mill**), connection (**Serial port** or **Network machine**), the port picked from the ports the connector itself lists, baud rate. Changing a value and pressing **Apply** changes what the connector drives, as `curvyoctl apply-config` does today. A member sees the same values read-only with the cause. A fresh connector in maintenance mode shows up in "Find connectors" with "Not set up yet" and is set up from the app with the same form, without `curvyoctl`. The local start form (`0169`) gains the same Laser/Mill choice and is the **same form** with a different carrier: this PC writes the file, another computer receives `ApplyConfig`.

**Meaning decisions (Proposal).**
- The form edits what `LocalSettings` already holds, plus the machine kind. Other controller kinds (HPGL, GPGL, Smoothieware, Duet, LinuxCNC) are shown read-only as their kind and name with "Set with curvyoctl"; they join the form per family later.
- Apply restarts the controller link, not the connector process, as `ApplyConfig` does now; a job running on the connector refuses Apply with the connector's existing reason.
- The first setup of a fresh connector uses the maintenance-mode step of ADR 0071 (the connector shows its key fingerprint on its console and for 30 minutes accepts one setup); how the app takes the fingerprint is the architect's call.

**Criteria (draft; numbers fixed at Ready).**

1. Given a paired connector and an owner app, when the Setup group opens, then the app sends `GetConfig` and shows name, kind (Laser or Mill from `spindle`), connection, port and baud as the connector holds them; nothing is written.
2. Given the serial connection, then the port pick lists the ports the **connector's** computer reports (`ListPorts`), not this computer's; "No ports found" when none; a chosen port that is not listed stays chosen and reads "Not found"; "Fake controller (no machine)" is offered last.
3. Given a changed value and the press of Apply, then the app sends `ApplyConfig` with the whole setup, the connector answers `ConfigApplied`, and the form shows the connector's answer, not the typed value; a refusal shows the connector's words with the field named, and nothing else changes (recording connector: exactly one `ApplyConfig`).
4. Given Laser or Mill chosen, then `connector.toml` carries `spindle = true` for Mill and no key for Laser, on `grbl-serial` and `grbl-tcp`; the Mill choice is also in the local start form of `0169`, and a golden in `tests/fixtures/` covers both.
5. Given a member, then the Setup group is read-only with the cause "Setup needs an owner", and no `ApplyConfig` can be sent from it.
6. Given a connector in maintenance mode, then "Find connectors" lists it as "Not set up yet"; the form is shown empty with the ports the connector lists; after Apply the connector is configured, the app is its owner and the maintenance window is gone (`0128`, ADR 0071 behaviour unchanged; no new way around the fingerprint check).
7. Given a controller kind the form does not edit, then its kind and name are shown read-only with the reason; Apply is not offered for them and an apply never changes their keys.
8. Given a job running on the connector, then Apply is refused with the connector's reason and the form keeps the typed values.
9. Given the desktop app on a connector it started itself (`0169`), then the Setup group is the same form; Apply writes the file and the settings apply at the next start, as `0169` criterion 7 says; given the browser build, the Setup group of a paired connector works as for the desktop app over the network, and the local start form stays the copy form.
10. Given the gate, then the form's state decision (what is editable, read-only, refused) is one pure function in a `*-core` crate with a table test; no wall-clock sleeps; no `format_version` change of the project; `connector.toml` gains no key (the existing `spindle` is used).

## Slice 2: Way 1 rest

**What changes in the demo.** A local connector that dies comes back without a press (or with one, per Frage cw3q), and a fresh install of the app starts a connector with no extra download.

**Meaning (Proposal).** A restart changes only the process: the same `connector.toml`, the same port, the same owner. A running job is **not** resumed (the machine state is unknown after a crash); the maker sees the job as stopped and starts again from the app's existing recovery (`specs/0132`).

**Criteria (draft).**

11. Given the app started the connector and it exits unexpectedly (not by Stop), then the Status says "Stopped unexpectedly: <last line>" (as `0169` criterion 20) and, per the answer to Frage cw3q, either the app starts it again once and the Status reads "Restarted after a stop" with the last line, or a **Start** button stays with the reason.
12. Given a restart, then it is tried at most 3 times in 60 seconds of thread-independent test time (an injected clock) and then stops with "Stopped unexpectedly <n> times: <last line>" and no further try; a Stop pressed by the maker is never restarted; the app closing is not a crash.
13. Given a restart, then a job that was running is shown as stopped by the connector's own recovery, nothing is resumed, and no byte is sent to the machine except what the connector sends on connecting.
14. Given a release build of the app, then the connector binary stands next to the app's executable and Start finds it (`0169` criterion 11 no longer fires on a standard install). **Depends on a release workflow that builds and bundles the sidecar (`0169` plan item 12); not buildable before it.**

## Slice 3: A fixed machine

**What changes in the demo (Proposal).** On the connector's computer the maker marks the connector fixed (a key in `connector.toml`, or `curvyoctl fixed on` run on the host). The app then shows the Setup group's **name, connection and kind read-only**, with the reason "Fixed to this machine at the connector"; every other value stays editable, so the 10 W laser swapped for a 40 W head gets its new travel and power in Curvyo with no walk to the machine. Lifting the mark is again only possible on the connector's computer.

**Meaning (Proposal).** The mark is the machine's identity lock, the sibling of a setting lock (ADR xw54): a setting lock freezes a controller value; this mark freezes what the connector **is**. It reuses xw54's rule for "on the host" (same-host peer and the `curvyoctl` client kind), so the app can neither set nor lift it. Which values count as identity and who may lift is Frage b0ym.

**Criteria (draft).**

15. Given `fixed = true` in `connector.toml` (the config format gains one level; the architect numbers it), then the connector refuses an `ApplyConfig` that changes name, controller kind, connection (port, host) or machine kind, with `FixedMachine` and the field named; every other key in the same message that is not frozen is applied, or the whole message is refused; the architect decides which (Proposal: refuse the whole message, so a change is never half done).
16. Given the mark, then `GetConfig` reports it, and the app shows the three identity values read-only with the reason; an owner's Apply of parameters (travel, power, rates, baud) works as before.
17. Given a client that is not on the connector's computer (including the desktop app on another computer, and the app on the same computer), then a request to set or lift the mark is refused with `UnlockLocalOnly`-style wording (reuse ADR xw54's code if the architect allows); `curvyoctl` on the host sets and lifts it; each change is one `admin.log` line.
18. Given a fixed connector with a baud rate or other non-identity parameter changed by the owner, then `ConfigApplied` answers normally and the new value holds after a restart; the mark is still set.
19. Given a connector that is not fixed, then nothing changes from slice 1. Given an older connector that does not know the key, then it refuses the file with the key named (as every newer key).
20. Given the gate, then the rule `identity_change(frozen, old, new)` is a pure function in `curvyo-connector-core` with a table test over name, kind, connection and parameters; golden `connector.toml` files with and without the mark; no wall-clock sleeps.

## Relation to other stories

- **`0177-connector-multi-machine` (Draft):** several machines per connector stays there. This story's slice 1 builds the one-machine Setup form that `0177` slice 2 (add, rename, remove machines) extends; `0177` takes the form over and adds the machine list. Way 2 with "one or 2-3 machines" is whole only when both are built. Note: `0177` names "config format 4"; the connector's `CONFIG_FORMAT` is already 9 (`curvyo-connector-core/src/config.rs`), so the number there is stale and its architect picks the next level. A dated line is added there.
- **`bkdk-canonical-machine-interface` (slice 1b) and `cac8-machine-follows-the-controller`:** editable machine parameters at the connector (travel, power, rates) live there. This story only guarantees that the fixed mark does not freeze them (criterion 16).
- **`0169-connector-launch`:** this story reopens its form (adds Laser/Mill) and its criterion 20 (no restart by itself) as slice 2 (changed only by the answer to Frage cw3q).
- **`0173-connector-network`:** discovery is used, not changed; "Not set up yet" is a new label for a maintenance-mode connector.
- **ADR xw54 (setting locks), ADR 0071 (maintenance mode), ADR 0107 (local connector):** reused, not changed, except the new mark of slice 3.

## Out of scope

- Several machines per connector (`0177`).
- Editable machine parameters at the connector, their storage and their sync (`bkdk`, `cac8`).
- Installing the connector on another computer from the app (copying a binary, creating a service, SSH).
- Updating the connector from the app.
- Other machine families' connection forms (HPGL, GPGL, Smoothieware, Duet, LinuxCNC) in the app's Setup group.
- A phone app or the browser build starting a connector (the browser build can set up a paired connector, criterion 9, nothing more).
- Autostart at login, tray icon (`0169` Out of scope stands).
- Per-user rights beyond owner and member (`0128`).

## Later

- Packaging: a `.deb` for the connector, an ARM build, a ready-made Raspberry Pi image (Frage rm5b; nothing in slices 1 to 3 needs it, since `docs/guides/connector-service-linux.md` covers the install by hand today).
- A pre-set image of the connector for one machine's embedded Linux (way 3 is whole for a person who installs it by hand; shipping inside a vendor's image is the vendor's).
- Other machine families in the Setup group, one per story.

## Dependencies

- Slice 1: none beyond what is built (`0128`, `0169`, `0173`).
- Slice 2: a release workflow that builds the connector binary and bundles it (`0169` plan item 12; no spec for it yet, to be raised by the lead). The restart part has no dependency.
- Slice 3: slice 1; ADR xw54's "on the host" rule; an architect's ADR for the config format level and the `FixedMachine` code.
- `0177` slice 2 builds on slice 1.

## Open questions

**Frage b0ym (FIXED-MEANING): What does a fixed machine freeze, and who may lift it? Proposal below.**
- A. It freezes the connector's **identity**: name, controller kind, connection (port or host) and machine kind (Laser or Mill). Everything else, travel, power, rates, baud, homing, stays editable over the network. It is set and lifted only on the connector's computer (`curvyoctl` on the host or the file), never from the app.
- B. As A, and it also freezes the **baud rate** (a wiring detail that a different head never changes). Parameters of the machine, not of the link, stay editable.
- C. It freezes nothing by itself; "fixed" is only a name for locking `name`, `connection` and `kind` through ADR xw54's per-setting locks. No new key; those three values become lockable.
- Recommendation and default: **A**. It matches the sentence "the machine itself does not change, parameters do": the three values say what the machine is, the rest is how it is set. C means no new key but ties identity to the controller's `$` table keys, which the connector's name and port are not. Baud is a parameter in his example (a head swap), so B is more than he asked.

**Frage rm5b (PACKAGING): Is packaging part of this story now? Proposal below.**
- A. No. `.deb`, ARM build and Pi image go to Later; the install stays as `docs/guides/connector-service-linux.md` says. This story is the setup from Curvyo.
- B. A `.deb` and an ARM build of the connector, as slice 4 (built on the release workflow that slice 2 already needs).
- C. B plus a ready Raspberry Pi image.
- Recommendation and default: **A**. Nothing in slices 1 to 3 needs a package: the connector is already installed by hand on the Pi. The release workflow of slice 2 is the natural place to add `.deb` and ARM later, as its own story.

**Frage cw3q (CRASH-RESTART): What does the app do when a connector it started dies by itself? Proposal below.**
- A. It starts it again once, shows "Restarted after a stop: <last line>", and gives up after 3 tries in a minute with the reason. A job is never resumed.
- B. It never restarts by itself. The Status shows "Stopped unexpectedly: <last line>" and a **Start** button (the accepted `0169` behaviour plus a button).
- C. It restarts with no limit.
- Recommendation and default: **A**. He asked for a connector that is never started by hand, and a laser that stopped is not a surprise when the job is shown as stopped. B keeps a manual start, which the customer rejected for way 1. C can loop on a broken port and hide the cause.

## Decided by the product owner (no question; Proposal, vetoable at the demo)

- Maintenance-mode first setup by the app uses ADR 0071's fingerprint step; no new way in.
- Apply restarts the controller link only; a running job refuses it.
- Controller kinds other than GRBL stay read-only in the form for now.
- "Laser or Mill" is the existing `spindle` key, with no new `connector.toml` key.
- Slice order 1, 3, 2 (the binary needs a release workflow nobody has specified yet).

## UX notes

(filled in by ux-engineer before Ready; the Setup group is `0169`'s start form with the machine kind added, shown for any paired connector)

## Links

Requirements: R-MFG-011, R-MFG-016. Specs: `0128-connector-api-and-ctl`, `0169-connector-launch`, `0173-connector-network`, `0177-connector-multi-machine`, `bkdk-canonical-machine-interface` (slice 1b), `cac8-machine-follows-the-controller`. ADRs: 0071, 0107, xw54. Guide: `docs/guides/connector-service-linux.md`. PR: none yet.
