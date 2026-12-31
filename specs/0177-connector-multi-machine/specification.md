# Connector with several machines on one computer

Status: Ready (2026-12-31; all questions answered)
Priority: Should
Origin: Customer (Frage 551 CONNECTOR-MULTI, answered A on 2026-12-06 after `docs/2026-12-06-production-gap-analysis.md`): one connector serves several machines, one pairing and one port per computer. Nothing is in the field, so no compatibility is kept beyond reading an old `connector.toml`. Ordered to build: "Mach 0177. Alles nacheinander zusammen in einen PR".

**Built as one PR:** the three slices are commits, one after another, on `story/connector-multi-machine`.

Refresh of 2026-12-30: the text of 2026-12-06 is brought up to the repository (config format, protocol, controller kinds, the stories built since). Scope and the answers to Fragen 551, 554, 555 and jf5e are unchanged. Reconciled the same day with `adrs.md` (build notes MM1 to MM16, ADR r7rs) and `ux-notes.md`: where the two differ, structure follows the architect and labels follow UX. It still holds that nothing is in the field. Everything marked **(Proposal)** is the product owner's and vetoable at the demo.

Answers of 2026-12-31 (all six questions, see "Answered questions"): x3wg C adds criteria 61 and 62, fy9f A adds criteria 58 to 60 and changes 48, 49, 50 and 53; the other four equal the defaults built.

## User value

As a maker with a laser, a plotter and an embroidery machine on one workshop PC I want one connector for the whole computer, so that I pair once, see all my machines and run jobs on several of them at the same time (`R-MFG-011`, `specs/0064-machine-connector/`).

What others do: LightBurn runs one machine per window and one install per computer; OctoPrint needs one instance per printer (a farm tool on top); Mainsail/Klipper likewise. **We do better:** one process, one pairing, one port, a machine list the app manages.

## What changes in the demo

- Slice 1: the connector runs two virtual machines; the app lists them as two machine profiles on one connector; a job is started on each and both run at the same time with their own state, progress and Stop.
- Slice 2: the connector part of the Machines tab lists the connector's machines and adds, renames and removes them; **Add to my machines** makes the Curvyo machine for one of them in one press; on this computer a change to one machine is applied with **Apply** while the other machine's job keeps running.
- Slice 3: `curvyoctl --machine <name|id>` and the discovery entry for a connector with several machines.

Every demo and criterion runs without hardware: the connector's `fake` controller, its virtual doubles (`virtual_grbl`, `virtual_duet`, `virtual_smoothie`) or `curvyo/machine-simulations`. The only real machine at hand (Ortur LM3, GRBL) is a bonus check, never required.

## New operations (one-line meanings, for the customer to veto)

- **Add machine** (on a connector): registers one more controller (name, kind, port or host) with the connector and gives it a stable id.
- **Rename machine**: changes only the display name; the id and the profile bindings stay.
- **Remove machine**: deletes the machine, its queue and its job log from the connector; a profile bound to it shows "Machine removed" and keeps its settings.
- **Add to my machines** (on a connector's machine): makes a Curvyo machine bound to it; nothing changes at the connector.

## Slices

1. **Several machines end to end (customer-demonstrable).** Config format 12 with a machine list, protocol 2 that names the machine on every per-machine request and event, per-machine state, jobs on several machines at once, one pairing per connector in the app, a profile bound to "connector + machine id". Demo: two `fake` machines, two jobs at once from the desktop app. Criteria 1 to 24 and 38 to 47.
2. **Manage machines from the app.** The Machines tab lists, adds, renames and removes the connector's machines and edits each one's setup (extends the forms of `0169` and `crx6`), live Apply on this computer, Add to my machines. Criteria 25 to 31, 48 to 55 and 58 to 62.
3. **`curvyoctl` and discovery.** `--machine`, and the mDNS entry per connector (Frage 554). Criteria 32 to 37 and 56 to 57.

## Decisions

- One pairing, the roles (owner, member) and the TLS identity belong to the connector, that is to the computer. Per-machine pairing does not exist.
- Machine id: a stable random id (version 4 UUID) the connector assigns when the machine is added; never reused for another machine; the display name is free text and may change (Proposal). The connector's name and a machine's name are two things.
- Controller kinds per machine are **the kinds of today** (`ControllerConfig::KINDS`): `grbl-serial`, `grbl-tcp`, `hpgl-serial`, `gpgl-usb`, `linuxcnc-rsh`, `smoothie-serial`, `smoothie-tcp`, `duet-http`, `fake`. No new kind.
- A machine's failure (alarm, lost controller, controller error, panic in its controller task) stops only that machine; the others keep running (Proposal: each machine has its own lock, controller thread and supervisor).
- An older `connector.toml` (formats 1 to 11) is read as one machine named after the connector. Only format 12 is written, and nothing is written when nothing changes. No old protocol behaviour is kept: protocol 2; a client of protocol 1 is refused with "Update Curvyo". An app and a connector of different majors cannot talk at all (ADR r7rs, which amends ADR e7py and ADR fv64).

## What belongs to a machine and what to the connector

| Per machine | Per connector (computer) |
|---|---|
| controller (kind, port, host, baud, spindle, homing timeout, kind-specific keys) | connector name, owner label |
| Require Home | Listen port, Reachable, Announce, log level |
| the `fixed` mark (`crx6`) | paired clients, roles, TLS identity, pairing codes |
| value locks (`[locks]`, ADR xw54) | `admin.log`, the state-folder lock |
| machine settings read and write (ADR fv64), points | setup window (maintenance mode, ADR 0071), its `setup=open` record |
| machine config held by the connector (`machine-config.json`, ADR x7wr) | cloud enrolment, machine room, keyring (`yccg`) |
| tool table (`tool-table.json`, `cac8` slice 4) | the list of serial ports and USB devices |
| queue, job record and Continue job (`0132`, `x0k2`) | the mDNS record (`0173`) |
| job log (`jobs.log` as the maker sees it) | |
| maintenance tasks and their counters (`service.json`, `zxzg`) | |
| jog, frame, fire, probe, jog device (`[[inputs]]`) and its arming (`3q0n`) | |
| outputs and add-ons (`[[addons]]`, pins) | |
| a member's start waiting for an owner's confirmation | |

## Acceptance criteria

### Slice 1

1. Given a `connector.toml` of format 12 with two machines ("Laser" `fake`, "Plotter" `fake`), when the connector starts, then it lists two machines with distinct ids, each with its own controller, state and queue. A core test parses and round-trips the file.
2. Given a `connector.toml` of an older format (1 to 11), when the connector starts, then it has one machine named after the connector and behaves as before; the machine's id is the same after every restart and stays when the file moves to format 12. An Apply or Start with no change leaves the file byte-identical (`crx6` criterion 3); any real change writes format 12. (Proposal) The old state at the root of the state folder (queue and job records, job log, `machine-config.json`, `tool-table.json`, `service.json`) becomes that machine's at the first start; a test with such a folder finds all of it.
3. Given two machines with the same name (compared without regard to case) or the same id in the file, then the connector refuses to start with an error naming the duplicate. A machine name has 1 to 64 characters and may not have the form of an id.
4. Given a connector with no machine, then a per-machine request is refused with "No machine on this connector" and a profile offers Add machine. Given a per-machine request without a machine on a connector with more than one machine, then it is refused with "Name a machine"; on a connector with exactly one machine, a request without a machine addresses that one (Proposal, keeps `curvyoctl` short).
5. Given a request naming an unknown machine id, then it is refused with "Unknown machine" and nothing runs.
6. Given every message of the protocol, then each is listed in one of two sets, per machine or per connector, as in the table above (status, settings, locks, points, motion, jog, fire, probe, job transfer and control, queue, job log, machine config, tool table, outputs, maintenance tasks are per machine; setup, pairing, clients, admin log, rotate, reset, shutdown, cloud are per connector); each per-machine request and event carries the machine id, and a per-connector message that carries one is refused as malformed. Two kinds follow their context: `Error` carries the machine of the request it answers (none for a per-connector request), and the log requests and `LogLines` follow the log they name (a job log is per machine, `admin.log` per connector). A test walks all message kinds; a new kind without a scope fails the build.
7. Given a job running on machine A, when a job is sent and started on machine B, then both run at the same time; each reports its own line count; neither waits for the other. A test with two virtual controllers asserts overlapping `Running` states.
8. Given two running jobs, when Stop is pressed for A, then A ends in `Done { Stopped }` and B keeps running unchanged.
9. Given two running jobs, when A's controller reports an alarm, then A is in `Alarm` and B is unaffected.
10. Given two running jobs, when A's controller is lost (virtual controller closes), then A shows "Lost the controller" and B keeps running.
11. Given a controller task of A that panics or errors out of its loop, then A shows "Controller failed", its job ends as after a lost controller, and B and the server stay up. Where the controller takes a stop that needs no answer (GRBL, Smoothie), it is sent once before the port closes. The connector then tries A's controller again by itself, after 1, 2, 4 s and doubling up to at most 60 s; when it answers, A leaves "Controller failed" without any restart. No job resumes by itself (Continue job is offered as usual). Tested with a controller double that panics, with the waits passed in.
12. Given the queue of `0132`, then each machine has its own queue; jobs of A never appear in B's queue; the job log shown for a machine holds only its jobs and survives a restart. This includes the job record Continue job reads (`x0k2`): a job interrupted on A is offered for A only.
13. *Removed 2026-12-30.* It said maintenance mode is set per machine. Maintenance mode (ADR 0071) is the connector's setup window while no `connector.toml` exists; there is nothing per machine. The maintenance tasks of a machine are criterion 38.
14. Given the state folder, then each machine's queue, records and state live under its own id (`machines/<id>/`, ADR r7rs); removing machine A deletes nothing of another machine and not the connector's `admin.log`.
15. Given two machines of one connector that would drive the same device (the same serial port, the same network `host:port` with the host compared without case, the same USB device, or a `gpgl-usb` without a `device` beside any other `gpgl-usb`), then the connector refuses the file with an error naming both machines; `fake` is exempt. A port that is another name for the same device (a symlink) counts as the same port. A port that turns out taken only when it is opened fails that machine alone ("Used by <machine>"). On Linux a saved serial port is stored under a name that stays (`/dev/serial/by-id/` when the adapter has a serial number no other connected adapter shares, else `/dev/serial/by-path/`, else as given), also once when an older file first moves to format 12; a new name for the same device restarts no link and is no change of the machine (tested with a made-up device tree). Known limit: two cutters of the same model (`vendor:product`) cannot be told apart, so only one of them can be on a connector.
16. Given pairing, then one pairing code, one key and one TLS identity serve all machines; pairing again does not duplicate per machine. A member sees and drives all machines (Frage 555 answered A); only the owner adds, renames and removes machines.
17. Given a client that cannot name a machine (protocol 1), then it is refused with "Update Curvyo" and no job runs. Given a connector of protocol 1, then the app's connector row reads "Update the connector" and lists no machines.
18. Given the app, when a machine profile is bound, then its connection holds `connector_address` as today plus the new machine id (the profile's `controller_port` and `baud_rate` are not read for this binding), and two profiles may share one connector with different machine ids. The id is written only in the new profile record levels (laser 19, CNC 22, cutter 15), is damage in an older level, never enters the project file, and `format_version` is unchanged.
19. Given a connector with two machines and the app connected, then the Connectors section of the Machines tab shows the connector once and its machines under it, each with its kind word (Laser, Mill, Plotter) and state pill.
20. Given two profiles bound to A and B, when a job is started from each profile's Machine controls, then each shows its own state, progress and buttons and a Stop on one does not change the other (UI test with a recording connector; demo in the desktop app with two `fake` machines). With several machines on the connector the footer names its machine, Stop is named "Stop <machine>" and Send "Send to <machine>" (`ux-notes.md` section 7); with one machine the texts are as before.
21. Given the profile of a removed machine, then it shows "Machine removed" and every job button is greyed with that cause; the profile and its settings stay, and picking another machine brings the footer back. A profile with no machine picked shows "No machine picked" (`ux-notes.md` section 5.4).
22. Given a status request for all machines, then the connector answers with one entry per machine in one reply: name, id, kind (also Laser, Mill or Plotter), whether it is fixed, state, the cause of an alarm or a missing controller, running job, line count and number of waiting jobs, and no port. A member gets this list too. The list also follows every login and is sent again when the list, a state or a job's percent changes, at most once a second; nothing about machines is sent before the login.
23. Given the wire format, then a golden file of a two-machine status and of a started job per machine is in `tests/fixtures/` and read back by the app side.
24. Given the gate, then `curvyo-connector-core` still builds for `wasm32-unknown-unknown` and has no I/O.
38. Given maintenance tasks (`zxzg`), then each machine has its own tasks and counters; work on A counts for A only, and only A turns red.
39. Given machine config, tool table, value locks, settings, points, outputs and jog arming of A, then none of them appears on or changes B (a table test writes each on A and reads B unchanged); Require Home and the homing timeout of A apply to A only.
40. (Proposal) Given a connector on another computer paired once, when a second profile on that connector is set up in the app, then no second code is asked: the app keeps one pairing per connector (as it already does for this computer). A profile leaves a shared connector by changing its Connector address, picking another connector or being deleted; its own "Forget pairing" is offered only while it is the only profile on that connector. "Forget pairing" on the connector's row forgets it for all (armed, naming how many machines need a new code; absent for this computer's connector); deleting the last profile on a connector removes the pairing (`ux-notes.md` section 9).
41. Given a one-machine connector and no profile of this app with a machine id for it, then every profile on it works as before, with no pick, and stores the id at the first connection (Proposal). A profile set to the connector later, when another profile already holds that machine by id, shows "Machine: none" and offers the pick (criterion 49). Given several machines, or none, and a profile without an id, then the Connector group asks to pick a machine. In this case and in the one before, the profile sends no job or motion until picked, although the connector would take a request without a machine (criterion 4); it never guesses.
42. Given a job held or running, or a jog, frame, focus or pulse on A, then an Apply that changes only B is accepted and leaves A's job and controller link untouched; an Apply that changes A's setup or drops A is refused as today (`crx6` criterion 8), naming the machine. Adding a machine, renaming one and changing the connector's own keys (name, log level, listen, announce) are never refused because of a running job. Restarting a controller link is per machine.
43. Given a job running on any machine, then every connector-wide action that today refuses or warns during a job (Stop of the local connector, app close, Shutdown, Reset, "cloud only", cloud enrolment changes; `yccg` criterion 118) does the same, naming the machine (R-MFG-013), and no job can start on any machine between that check and the action. Stop of the local connector is armed as built and names the job's machine, two machines, or the number of running jobs ("Press again to stop connector program and the job on Router"; `ux-notes.md` 6.2); the close question names one or two machines or the number, with "Stop all" for more than one (section 7); on a one-machine connector the texts are as built. Rotate credentials stays allowed (Frage yhjb A) and leaves every machine's job running.
44. Given a connector enrolled with the cloud (`yccg`), then one enrolment and one machine room serve all its machines, the browser lists and drives each, the Connector pick offers one row per machine ("Laser PC · Router"; a one-machine connector stays "Laser PC"), a machine's error does not close the cloud link (`yccg` criterion 85, Frage 3fhf A), and a profile bound through the cloud holds the machine id as in criterion 18. Enrolment, room and server are unchanged.
45. Given `admin.log` and the job logs with their hash chain (`yccg` criterion 81), then `curvyoctl log verify` and the apps' log-head check still report a changed, removed or inserted line, and removing a machine by the Remove operation is not reported as tampering (the `admin.log` line of the removal carries the last head of its job log).
46. Given four `fake` machines, four profiles open in one app and a second app connected, then every command and status watch is answered and none is refused for the number of connections (the limit rises from 8 to 32 authenticated connections, the last one kept for an owner).
47. Given a Reset of the connector, then each machine's config and tool table are still there (Frage 2xpa B). (Proposal) If the connector had one machine and nothing kept from an earlier Reset, the first setup afterwards gets them whatever the machine's name (with several machines in that setup: the one of the old name, else the first). Otherwise only a machine of the same name gets them, then or later. Records set aside by Remove (criterion 55) are never picked up.

### Slice 2

25. Given the Machines tab with a paired connector (or this computer's), then its row in the Connectors section lists the connector's machines, each with name, kind and state, and for an owner a button "Machine" (accessible name "Add machine to <connector>"). Over the cloud path the button and the trash are greyed ("Use the local network for this"); in the browser they are absent.
26. Given Add machine, when name, controller kind and its port or host are filled and confirmed, then the machine appears in the list and in the connector's `connector.toml`; no success toast. A detected port of another machine shows "Used by <machine>" and cannot be chosen.
27. Given a machine row, when its name is edited inline (`F2` or double-click), then only the display name changes; the id and every bound profile stay. An empty, too long or taken name is refused in the field.
28. Given a machine row, when the trash is pressed, then the row turns soft red and a second press removes it (inline delete confirm, no dialog).
29. Given a machine with a job received, ready, running, paused or waiting for its start, with jobs waiting in its list, or homing, jogging, framing, focusing or pulsing, then its trash is greyed with the cause ("A job is running on this machine", "Jobs are waiting on this machine", "The machine is moving") and nothing can be removed (Proposal). If that state begins between the two presses, or the request reaches the connector anyway, the connector refuses it and the row shows the cause.
30. Given a connector with one machine, then removing it leaves a connector with no machines (allowed; the list is empty with an Add machine button). Such a connector is still configured: no setup window, no `setup=open`, and a restart keeps it empty.
31. Given the Start form of `0169` with no `connector.toml` yet, then Start creates a connector with one machine, named after the connector by default, and binds this profile to it; further machines are added through criteria 25 and 26. The form shows no hint labels.
48. **The "Connector program" form with several machines** (`0169`, `crx6`; layout: `ux-notes.md` section 6). It has a connector part and a machine part, the Machine pick between them. Connector part: name, on this computer also Listen port, Reachable, Announce (hidden for another computer, `crx6` `ux-notes.md` X4), and log level. Machine part, for the machine bound to this profile: Machine kind (Laser or Mill), Controller (the serial ports of the connector's computer, "Other port…", "Network machine", "Fake controller (no machine)" last), baud or host and port, Require Home, homing timeout. The machine's name is not a row of the form; it is changed in the list (criterion 27). While no pick shows, the form looks as today: the connector's name shows only on another computer and log level stays in Advanced; once the pick shows, the name shows on this computer too and log level moves to the connector part. Log level applies at once (criterion 59). Kinds the form does not edit stay read-only with "Set with curvyoctl on this connector". A port another machine uses is shown as taken and refused (criterion 15).
49. Given a second profile on this computer whose connector already has a machine that another profile holds, then its group offers to pick an existing machine or "Add machine…". While the local connector is stopped, Start writes the connector part and every complete draft made in this app, also those made in other profiles; every machine without such a draft stays byte-identical in the file, so Start never overwrites another machine's controller with this profile's values. An incomplete draft stays a draft and does not block Start.
50. Given the form of a running connector (another computer's, or this computer's, criterion 58), when Apply is pressed, then only the connector part and the bound machine change; the other machines stay byte-identical, and A's running job does not block an edit of B (criterion 42). If a value the form shows was changed or its machine removed by someone else since the form was read, then the whole Apply is refused, nothing is written and the form reads again; a machine added, changed or removed elsewhere is never removed, reverted or brought back. Unapplied changes made in other profiles are not sent.
51. Given a fresh connector in maintenance mode, then the first setup (`crx6` criterion 6) creates the connector with one machine, named after this profile, and binds this profile to it.
52. Given a member, then the list and each machine's values are read-only text with "Only an owner changes the connector setup." and no Add, Rename or Remove is offered; a request a member sends anyway is refused with `OwnerRequired`. **Add to my machines** (criterion 61) is not such a change and is offered to a member.
53. Given Add, Rename or Remove by an owner, then it takes effect without restarting the connector or any other machine's link, also on the connector this app started (Proposal; the local form's Apply does the same for a setup change, criterion 58); while the local connector is stopped the list edits its `connector.toml`, and drafts of other machines are kept. Each of the three writes one `admin.log` line.
54. Given a fixed machine (`crx6`), then it keeps its name, controller kind, connection, baud and machine kind against any app: Rename and Remove of it are refused with `InvalidConfig` ("fixed to this machine at the connector", as `crx6` criterion 11) and its row shows a lock and "fixed" instead of the trash; the mark is set and lifted per machine, only on the connector's computer. The connector's own name is no longer frozen by it, and the other machines behave normally; an owner may still add machines from the app (Frage k684, answer A).
55. Given a removed machine, then its queue, job log, value locks, outputs and maintenance tasks are gone from the connector and its id is never given to another machine; its machine config, tool table and controller file backups are kept aside and not used (Frage f4j7, answer B). They stay there until a Reset of the connector, which deletes them with everything else (Proposal).
58. **Apply on this computer** (Frage fy9f, answer A; changes `0169` criterion 7 and `crx6` criterion 9). Given this computer's connector is running and this app is its owner, when a value of the form is changed and **Apply** is pressed, then it takes effect at once, without Stop and Start: only a machine whose controller settings changed reconnects, and every other machine keeps its link and its job. A test with two virtual controllers runs a job on A and applies another connection to B: B's link opens once, A's is not reopened and A's job finishes. A change to A itself is refused while A is busy (criterion 42). An app that is not owner of the running connector has the read-only form of criterion 52. Stopped, the draft and **Start** work as before (criterion 49).
59. Given Apply on this computer's running connector, then only **Listen port**, **Reachable** and **Announce** need a restart of the connector: they are written to `connector.toml` and their rows show "Applies at the next start" until it is restarted. No other row shows that line; the connector name and log level apply at once. The name in the network announcement (`0173`) changes at the next start, as built. After a changed Listen port the app stays connected on the port still in use and Stop keeps working there; the Connector address takes the new port only at that next start (changes `0169` criterion 27 for this case).
60. Given the desktop app and a Connector address naming another computer, then there is no Copy form (Frage fy9f, answer A; changes `0169` criterion 27 and `crx6` criterion 9): the form of criteria 48 and 50 replaces it once paired or in maintenance, and until then no "Connector program" group shows for that address. The browser build keeps the Copy form.
61. **Add to my machines** (Frage x3wg, answer C). Given a machine row in the Connectors section and no Curvyo machine of this app bound to that connector and machine id, then the row has a button **Add to my machines** (accessible name "Add <machine> to my machines"). It is absent where such a Curvyo machine exists, and on a one-machine connector while a Curvyo machine without an id is set to it (criterion 41 gives that one the machine); it returns when the last Curvyo machine bound to that machine is deleted or bound elsewhere. A member gets it too, and so do the browser and the cloud path (Proposal). It shows for one machine or several.
62. Given that button, when it is pressed once, then one Curvyo machine appears in the Machines list: the family of the connector's machine (Laser: a laser; Mill: a CNC mill; Plotter: a cutter) with that family's generic default values, bound to that connector and machine id as in criterion 18 (cloud path: criterion 44), and named after the machine (cut to 60 characters; a taken name is numbered as `0026` criterion 3 does). No dialog, no second pairing code (criterion 40), no success toast, and the connector receives no setup request and writes nothing. Its Machine controls then drive that machine. A UI test with a recording connector covers each of the three kinds and the button leaving the row.

### Slice 3

32. Given `curvyoctl --machine <name|id> status`, then it prints that machine. Every command that acts on one machine takes `--machine`: `status`, `confirm-start`, `stop`, `unlock`, `jobs`, `points`, `goto`, `hook`, `jog`, `settings`, `tools print` and `tools apply`, `fixed`. A name matching two machines or none is refused naming the candidates. The connector commands (`identify`, `ports`, `apply-config`, `get-config`, `audit`, `pair`, `clients`, `revoke`, `reset`, `rotate`, `log verify`, `enrol`, `cloud`, `login`, `logout`, `whoami`) and the offline ones (`analyse`, `version`) refuse `--machine`. `<connector>` and `--connector` keep naming the connector; today's `settings --machine`, an alias of `--connector`, changes its meaning to the machine.
33. Given `curvyoctl status` on a connector with several machines and no `--machine`, then it prints all machines (criterion 22); other machine commands refuse with criterion 4's message.
34. Given a connector with several machines, then it advertises one mDNS service (`_curvyo-conn._tcp`), not one per machine.
35. Given Frage 554 answered A, then the TXT record stays `name`, `proto` (the connector's protocol version) and `txtvers`; no machine count, name, kind or port (the strict minimum of `0173` stays).
    - Frage jf5e A (`crx6` slice 4) adds the key `setup=open` in maintenance mode only; no machine detail is added, and with several machines a fresh connector still announces once (criterion 34).
36. Given Find connectors, then a discovered connector with several machines shows once; after adding it, its machines come from the paired connection, not from discovery.
37. Given `0173`'s Announce switch, then it applies to the connector, not to a machine.
56. Given `curvyoctl get-config` and `apply-config` with a file of several machines, then both carry the whole list. An entry matches by id, without an id by name (a one-machine file sent to a one-machine connector means that machine); an unknown id is refused as "Unknown machine". An applied file that drops a machine is a Remove and one that adds a machine is an Add, with the refusals of criteria 29, 42 and 54.
57. Given `curvyoctl tools print` and `tools apply <file>` with `--machine`, then they read and write that machine's table only; `tools apply` on B leaves A's table unchanged.

## Out of scope

- Per-machine pairing, per-machine roles or rights (Frage 555 answered A: all machines for every paired role).
- One connector driving machines on several computers; a cluster or a remote connector manager.
- The machines overview across several connectors (state, queue, time left on one page) and phone notices: the next story after this one (`docs/2026-12-06-production-gap-analysis.md`, point 2).
- Running one job split across machines; moving a job or a tool table from one machine to another.
- A universal machine abstraction: each controller kind stays behind its existing seam.
- Any new controller kind (Frage 552 default D), and any new kind in the app form (`crx6`: per family, later).
- Per-machine cloud enrolment (the connector is enrolled, never a machine; Frage 3fhf A).
- Keeping protocol 1 or older config formats alive except reading the old file (criterion 2).
- Any change of the sync server's code. The cloud's web app speaks the protocol it was built with, so the cloud image has to be redeployed with the new connectors: a customer step, listed in the PR.
- Add, rename and remove at the connector from the browser or over the cloud path (criterion 25); Add to my machines (criterion 61) changes only this app.

## Answered questions

Frage 554 (CONNECTOR-MULTI-TXT): what the mDNS record says about machines. Answered A by the customer, 2026-12-07.
- A: nothing about machines (name, proto, txtvers only)
- B: the machine count in TXT
- Reason for A: a count is harmless today, but any machine detail broadcast to the whole network is a leak we cannot take back, and the app gets the list after pairing anyway.

Frage 555 (CONNECTOR-MULTI-RIGHTS): what a member may do. Answered A by the customer, 2026-12-07.
- A: a member sees and drives all machines of the connector; only the owner adds and removes machines and pairs
- B: the owner grants a member individual machines
- Reason for A: per-machine rights double the pairing and role UI for a workshop of one to three people.

Frage n82s (PROTOCOL-BREAK): accept ADR r7rs, the new protocol major. An app and a connector of different majors cannot talk at all, not even for Stop or Pause (this sets aside `yccg` criterion 83 once; the physical stop remains). The cloud's web app must be redeployed together with new connectors, and an older connector refuses a `connector.toml` once it is written in format 12. Answered A by the customer, 2026-12-31. ADR r7rs accepted as it is.
- A: accept; app, connectors and cloud image are updated together.
- B: an app and a connector of the old major keep Stop and Pause working across the change (extra work, and the ADR changes before the merge).
- Recommendation: A (Frage 551 A: nothing is in the field).

Frage f4j7 (REMOVE-KEEPS): what Remove does with the machine's settings and tool table. Remove deletes the machine, its queue and its job log; a Reset keeps the machine config (heights, safety values) and tool table (Frage 2xpa B). Answered B by the customer, 2026-12-31. Criterion 55.
- A: Remove deletes them too, nothing is left.
- B: Remove keeps them aside on the connector's computer; no Curvyo screen uses them, a person can get them back by hand, until a Reset of the connector deletes them too (Proposal).
- C: as B, and Add machine with the same name takes them back.
- Recommendation: B (nothing measured is lost by two presses; no new UI).

Frage x3wg (ADD-MACHINE-PROFILE): a machine of the connector that has no machine in Curvyo yet. Adding "Router" in the connector's list does not make a machine in the Machines list, and only from there can a job be sent. Answered C by the customer, 2026-12-31. Criteria 61 and 62; "Add machine…" in the Machine pick stays, for a Curvyo machine that already exists.
- A: the maker makes the Curvyo machine (Add machine at the top, connector address, pick "Router"); or starts from the Curvyo machine and chooses "Add machine…" in its pick, which makes both at once.
- B: adding it in the connector's list also makes the Curvyo machine, bound to it.
- C: a machine without one shows a button "Add to my machines", one press.
- Recommendation: C.

Frage fy9f (APPLY-LOCAL, defined in `crx6`): with several machines a change that waits for the next start means stopping every job. Answered A by the customer, 2026-12-31. Criteria 48 to 50, 53 and 58 to 60; only Listen port, Reachable and Announce still wait for a restart.
- A: on this computer the form gets the same Apply as for another computer; only the changed machine reconnects.
- B: as built, the change waits for the next start.
- C: an Apply button that writes the file now; the change still waits for the next start.
- Recommendation: A (several machines at once is the point of this story).

Frage k684 (FIXED-ADD): more machines on a connector with a fixed machine. The mark was meant as "the connector stays exactly this machine" (Frage b0ym B) and moves per machine here. Answered A by the customer, 2026-12-31. Criterion 54.
- A: the mark freezes only its machine; an owner may still add others from the app.
- B: while any machine is fixed, Add machine is refused over the network (only on the connector's computer).
- C: a separate mark for the connector freezes the list of machines.
- Recommendation: A (matches the per-machine mark; a fixed laser stays fixed, a second machine at a mini PC needs no terminal).

Frage 61rc (OTHER-MACHINE-ALARM): an alarm on the machine whose page is not open. Answered A by the customer, 2026-12-31. No notice in this story; the machines overview may add one.
- A: only its state in the Machines tab turns red (its pill, and the connector's row when closed).
- B: also a notice on the canvas ("Router: Alarm: Hard limit") until it is opened or clears; for alarm, lost controller and failed job only.
- Recommendation: A in this story, B with the machines overview that follows it.

## UX notes
`ux-notes.md`: the Connectors section and machine rows, add form, Machine pick, the two-part "Connector program" form of criterion 48, "Machine removed", footer, cloud Connector pick.

## Links
Requirements: `R-MFG-011`, `R-MFG-013`  Specs: `0064-machine-connector`, `0118-machine-control`, `0127-connector-grbl-serial`, `0128-connector-api-and-ctl`, `0132-connector-job-queue`, `0169-connector-launch`, `0173-connector-network`, `0174-laser-job-quality`, `3q0n-machine-setup-and-jog`, `cac8-machine-follows-the-controller`, `crx6-connector-three-ways`, `x0k2-continue-job`, `yccg-cloud`, `zxzg-machine-maintenance`  ADRs: 0035, 0071, 0107, 0112, e7py, fv64, m3wr, x7wr, xw54, r7rs (machine list, protocol 2, state layout; accepted by the customer, Frage n82s); build notes `adrs.md`  Analysis: `docs/2026-12-06-production-gap-analysis.md`  PR: -
