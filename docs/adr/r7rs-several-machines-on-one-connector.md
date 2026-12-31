# ADR r7rs: Several machines on one connector: machine ids, config format 12, protocol 2, one hub per machine

**Status:** Accepted 2026-12-31 by the customer (Frage n82s A: accept the protocol break; app, connectors and cloud image are
updated together). Proposed 2026-12-30 (architect) as needs-customer, because it is persistence and a new protocol major.
The customer also decided: one connector serves all machines of a computer with one pairing (Frage 551 A), members drive all
machines (555 A), discovery says nothing about them (554 A), Remove keeps the machine config and the tool table aside
(f4j7 B), and `fixed` freezes only its own machine, so others may be added beside it (k684 A). Every other choice was the
architect's **(Proposal)**.

Spec [`0177`](../../specs/0177-connector-multi-machine/specification.md); the build notes MM1 to MM19 are in its
[`adrs.md`](../../specs/0177-connector-multi-machine/adrs.md). Amends
[0035](0035-machine-connector-protocol.md), [0038](0038-machine-profile-records.md),
[0071](0071-connector-api-ctl-and-maintenance-mode.md), [0107](0107-desktop-app-starts-a-local-connector.md),
[0112](0112-connector-advertising-and-discovery-through-avahi-with-zbus.md),
[2sak](2sak-connector-input-hooks-jog-device-at-the-connector.md),
[3vpj](3vpj-canonical-jobs-in-the-connector.md), [e7py](e7py-open-connector-protocol.md),
[fv64](fv64-machine-settings-read-and-write-through-the-connector.md), [gy9m](gy9m-connector-hooks.md),
[m3wr](m3wr-connector-through-the-cloud-owner-binding-and-hardening.md),
[nht4](nht4-machine-tool-table-held-by-the-connector.md), [x7wr](x7wr-machine-config-held-by-the-connector.md) and
[xw54](xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md).

## Context

- `connector.toml` (format 11) describes one controller. Its keys mix the computer (name, owner, listen, log level,
  announce) with the machine (controller, Require Home, `fixed`, locks, add-ons, inputs).
- No message names a machine. `Hub` holds the state of both scopes behind one lock.
- The state directory keeps the queue, the job log, the machine config and the tool table at its root.
- `handshake.rs` compares protocol 1 for equality. The version ranges of ADR e7py are not built.
- Nothing is in the field. Only reading an older `connector.toml` is required.

### Options

**Where the machine id sits on the wire**
- **A. In an envelope beside `type` (chosen).** `{"type":"Start","machine":"<id>", ...}`. The message types and their
  goldens stay as they are, and one function decides which kinds carry it.
- B. A field in each message. Lost: about 60 types change, and forgetting one is only found by a test.
- C. One connection per machine, bound at login. Lost: the cloud carries one channel per connector for all its profiles.

**How several machines run**
- **A. One hub per machine in one process (chosen).** Each has its own lock, controller thread and supervisor.
- B. One hub with a map of machines. Lost: one lock couples the machines, so a slow write on one delays Stop on another.
- C. One process per machine. Lost: one port, one pairing and one cloud enrolment would need a broker in front.

**How the app connects**
- **A. One connection per watched profile, as today, with a higher limit (chosen).**
- B. One multiplexed connection per connector. Lost for now: `watch.rs` and every short command would be rewritten, and
  the gain is a few idle threads. The envelope already allows it later without a protocol change.

## Decision

1. **Machine id.** `MachineId(Uuid)`, a version 4 UUID in the hyphenated lower-case form, as job ids are. It is
   assigned on the connector's computer when the machine is added: by the connector, or by the app that edits the file of
   its stopped local connector under the state lock. `-io` makes it, because core has no randomness. It is never given to
   another machine. Over the network an id that the connector does not hold is refused, so a removed machine cannot return
   under its old id.
2. **Config format 12.** The connector's keys stay at the top; everything about a machine moves into `[[machines]]`:
   ```toml
   format = 12
   name = "Workshop PC"
   listen = "0.0.0.0:7447"

   [[machines]]
   id = "6f1c1c1e-3a53-4b53-9d0b-0c6f2f0e7a11"
   name = "Laser"
   require_home = true
   fixed = true
   [machines.controller]
   kind = "grbl-serial"
   port = "/dev/serial/by-id/usb-Ortur_LM3_1234-if00"
   baud = 115200
   [machines.locks]
   "$110" = {}
   [[machines.addons]]
   # as today
   [[machines.inputs]]
   # as today
   ```
   - An empty list is valid and counts as configured.
   - Names are 1 to 64 characters and unique without regard to case. A name may not have the form of an id.
   - Formats 1 to 11 are read into the same type as one machine named after the connector. **Only format 12 is written.**
     Nothing is written when nothing changes.
3. **Protocol 2.** Exact equality stays. Protocol 1 is refused with `UnsupportedProtocol` and the text "Update Curvyo".
   When e7py is built, its ranges start at major 2.
   - **Scope.** Each message kind is per machine or per connector, in one exhaustive function in core, so a new kind does
     not compile without a scope. `GetLog`, `GetLogSince` and `LogLines` follow the log they name. `Error` carries the
     machine of the request it answers.
   - **Without a machine** a per-machine request means the only machine. Otherwise it is refused: `NoMachine` ("No machine
     on this connector"), `MachineNotNamed` ("Name a machine") or `UnknownMachine` ("Unknown machine"). An event of a
     machine always names it.
   - **`GetMachines` and `Machines`.** `Machines` lists every machine with its name, id, kind, state, running job and
     line count. It answers `GetMachines`, follows every login, and is sent again when the list, a state or a job's
     percent changes, at most once a second.
   - **`Welcome` no longer describes a controller**, because it is sent before the login. What it said about the
     controller, the formats and the head of `jobs.log` moves into `Machines`.
   - **`EditConfig`** carries a list of small edits (connector, add, set, rename, remove), applied all or none. An edit
     names the values it started from and is refused with `ConfigChanged` when they are no longer current. `ApplyConfig`
     still carries a whole file, for the first setup and for `curvyoctl`.
4. **Runtime.** `Hub` becomes a connector part and one `MachineHub` per machine.
   - Each machine has its own lock, controller thread and supervisor thread. Locks are taken in the order connector, then
     machine; two machine locks are never held together.
   - A panic in a controller thread is caught. Its machine shows "Controller failed", its job ends as after a lost link,
     and the supervisor tries the controller again with a back-off. No job resumes by itself.
   - Actions on the whole connector (Shutdown, Reset, cloud changes) first close every machine for new starts, then ask each
     one, and open them again when one refuses. A change or removal of one machine closes that machine the same way.
5. **One device, one machine.** The file is refused when two machines name the same device, compared after symlinks are
   resolved. The check runs again just before a port is opened, because a port may be unplugged at the start; then only
   that machine fails.
6. **Stable port names.** `/dev/ttyUSB0` and `/dev/ttyUSB1` can swap after a restart, and a job would go to the wrong
   machine. When a port is saved on Linux, the connector stores a name that stays:
   - the `/dev/serial/by-id/` name when the adapter has a serial number that no other connected adapter shares;
   - otherwise the `/dev/serial/by-path/` name, which means the USB socket;
   - otherwise the name as given.

   A new name for the same device does not restart the link.
7. **State directory.** What belongs to a machine lives in `machines/<id>/`, with the machine's name, so the
   folder also remembers the id for an older file. The connector's own files stay at the root.
   The files of today's single machine move there once, by renaming.
   - **Remove** deletes the queue, the job log, the tasks and the outputs. It keeps the machine config and the tool table
     in `removed/<id>/`, which nothing reads (Frage f4j7 B). A machine dropped from the file by hand is removed the same
     way at the next start.
   - **Reset** keeps the two records of each machine, with its name. The first setup after it takes the records of a
     connector that had one machine; otherwise only a machine of the same name takes them.
8. **The app.** The profile's `Connection` gains an optional machine id, in the library record only. The app keeps one
   pairing per connector key; profiles point at it. The record of the connector on this computer stays as it is.
9. **The cloud needs no server change.** The relay forwards sealed frames and never reads them, so the envelope passes
   through. Enrolment, room and server are untouched.
10. **No new crate, dependency or trait.** `curvyo-connector-core` stays free of I/O and builds for wasm32.

## Consequences

- Machines are independent: an alarm, a lost link or a panic stays with its machine, and Stop on one takes no lock of
  another. Three things are still shared: Stop and Pause through the cloud go through the one thread of the link, a machine
  that hangs delays the connector's look at a LAN connection by up to 100 ms, and the heads of the logs share a lock.
- **An app and a connector of different majors cannot talk at all**, not even for Stop or Pause (`yccg-cloud` criterion 83
  asks for those with an older connector). With Frage n82s A this happens once, while nothing is in the field. The physical
  stop remains.
- **The cloud's web app speaks the protocol it was built with.** A cloud image from before this change is refused by a new
  connector until the image is updated. The server's code does not change, but it has to be deployed again.
- The first change to an older `connector.toml` writes format 12. An older connector then refuses the file, and comments
  in it are lost, as with every change today.
- An adapter without a serial number is tied to its USB socket. Moving the plug gives "Port not found" until the port is
  picked again. Swapping two such plugs still swaps the machines (`docs/technical-debt.md`).
- The connector accepts 32 authenticated connections instead of 8, each one thread.
- `fixed` protects the machine's name, no longer the connector's.
- A `curvyoctl` or app that sends a whole file still replaces the whole list. Only `EditConfig` protects another
  person's change.

## Note 2026-12-31: as built, and two more answers

- **Lock order** (decision 4). As built it is: one configuration change at a time, then at most one machine, then the
  connector's own values (clients, mode, `admin.log`), whose locks never take a machine's. Two machine locks are still never
  held together. `MachineHub` is called `Hub` in the code.
- **Frage fy9f A.** The app changes a running connector on this computer with `EditConfig`, as on another computer. It edits
  the file only while the connector is stopped. A new file `running.json` in the state directory names the port in use (build
  note MM17, ADR 0107).
- **Frage x3wg C.** "Add to my machines" makes a profile bound to a machine. It is in the app only (MM18).
