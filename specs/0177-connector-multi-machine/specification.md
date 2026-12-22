# Connector with several machines on one computer

Status: Draft (needs architect notes and UX notes before Ready; Fragen 554 and 555 answered A by the customer, 2026-12-07)
Priority: Should
Origin: Customer (Frage 551 CONNECTOR-MULTI, answered A on 2026-12-06 after `docs/2026-12-06-production-gap-analysis.md`): one connector serves several machines, one pairing and one port per computer. Nothing is in the field, so no compatibility is kept beyond reading an old `connector.toml`.

Update 2026-12-21: `specs/crx6-connector-three-ways` slice 1 builds the one-machine Setup form in the app that slice 2 here extends. The "format 4" in this spec is stale: the connector's `CONFIG_FORMAT` is already 9, so the architect picks the next level.

Update 2026-12-21 (crx6 slice 2): the connector config format is 10 since crx6 slice 2 (the `fixed` mark), so 0177 takes 11; `fixed` then moves per machine.

## User value

As a maker with a laser, a plotter and an embroidery machine on one workshop PC I want one connector for the whole computer, so that I pair once, see all my machines and run jobs on several of them at the same time (`R-MFG-011`, `specs/0064-machine-connector/`).

What others do: LightBurn runs one machine per window and one install per computer; OctoPrint needs one instance per printer (a farm tool on top); Mainsail/Klipper likewise. **We do better:** one process, one pairing, one port, a machine list the app manages.

## What changes in the demo

- Slice 1: the connector runs two virtual GRBL machines; the app lists them as two machine profiles on one connector; a job is started on each and both run at the same time with their own state, progress and Stop.
- Slice 2: the connector part of the Machines tab lists the connector's machines and adds, renames and removes them.
- Slice 3: `curvyoctl --machine <name|id>` and the discovery entry for a connector with several machines.

## New operations (one-line meanings, for the customer to veto)

- **Add machine** (on a connector): registers one more controller (name, kind, port or host) with the connector and gives it a stable id.
- **Rename machine**: changes only the display name; the id and the profile bindings stay.
- **Remove machine**: deletes the machine, its queue and its job log from the connector; a profile bound to it shows "Machine removed" and keeps its settings.

## Slices

1. **Several machines end to end (customer-demonstrable).** Config format 4 with a machine list, connector protocol 2 with the machine on every request and event, state, queue, job log and maintenance mode per machine, jobs on several machines at once, the app binds a profile to "connector + machine id". Demo: two virtual GRBL machines, two jobs at once from the app. Criteria 1 to 24.
2. **Manage machines from the app.** The Machines tab lists, adds, renames and removes the connector's machines (extends `0169`'s Start form, which today manages one). Criteria 25 to 31.
3. **`curvyoctl` and discovery.** `--machine`, and the mDNS entry per connector (Frage 554). Criteria 32 to 37.

## Decisions

- One pairing, the roles (owner, member) and the TLS identity belong to the connector, that is to the computer. Per-machine pairing does not exist.
- Machine id: a stable random id the connector assigns when the machine is added; never reused; the display name is free text and may change (Proposal).
- Controller kinds per machine: `grbl-serial`, `grbl-tcp`, `hpgl-serial`, `gpgl-usb`, `fake` (the same kinds as today).
- A machine's failure (alarm, lost link, controller error, panic in its controller task) stops only that machine; the others keep running (Proposal: each machine is its own task with its own channel).
- An old `connector.toml` (formats 1 to 3) is read as one machine named after the connector. The writer always writes format 4; nothing else of the old protocol is kept (client of protocol 1 gets a clear "update the app" refusal).

## Acceptance criteria

Slice 1
1. Given a `connector.toml` of format 4 with two machines ("Laser" `fake`, "Plotter" `fake`), when the connector starts, then it lists two machines with distinct ids, each with its own controller, state and queue. A core test parses and round-trips the file.
2. Given a `connector.toml` of format 1, 2 or 3, when the connector starts, then it has one machine named after the connector and behaves as before; saving writes format 4.
3. Given two machines with the same name or the same id in the file, then the connector refuses to start with an error naming the duplicate.
4. Given a request without a machine on a connector with more than one machine, then it is refused with "Name a machine"; on a connector with exactly one machine, a request without a machine addresses that one (Proposal, keeps `curvyoctl` short).
5. Given a request naming an unknown machine id, then it is refused with "Unknown machine" and nothing runs.
6. Given every request kind of protocol 1 (status, job send, start, pause, resume, stop, queue, log, maintenance mode, read settings), then protocol 2 carries the machine id in each, and each event names its machine. A test lists the kinds and fails when one lacks the field.
7. Given a job running on machine A, when a job is sent and started on machine B, then both run at the same time; each reports its own line count; neither waits for the other. A test with two virtual controllers asserts overlapping `Running` states.
8. Given two running jobs, when Stop is pressed for A, then A ends in `Done { Stopped }` and B keeps running unchanged.
9. Given two running jobs, when A's controller reports an alarm, then A is in `Alarm` and B is unaffected.
10. Given two running jobs, when A's link is lost (virtual controller closes), then A shows "Lost link" and B keeps running.
11. Given a controller task of A that panics or errors out of its loop, then A shows "Controller failed" and B and the server stay up.
12. Given the queue of `0132`, then each machine has its own queue; jobs of A never appear in B's queue; the job log is per machine and survives a restart per machine.
13. Given maintenance mode (ADR 0071), then it is set per machine; A in maintenance does not stop B.
14. Given the state folder, then each machine's queue, log and state live under its own id folder; removing machine A deletes only that folder.
15. Given a machine with a serial port that is already used by another machine of the same connector, then the connector refuses the file with an error naming both machines.
16. Given pairing, then one pairing code, one key and one TLS identity serve all machines; pairing again does not duplicate per machine. A member sees and drives all machines (Frage 555 answered A); only the owner adds and removes machines.
17. Given a protocol 1 client, then it is refused with "Update Curvyo" and no job runs.
18. Given the app, when a machine profile is bound, then the binding is "connector + machine id"; a profile stores both, and two profiles may share one connector with different machine ids.
19. Given a connector with two machines and the app connected, then the connector list in the Machines tab shows the connector once and its machines under it, each with its state pill.
20. Given two profiles bound to A and B, when a job is started from each profile's Machine controls, then each shows its own state, progress and buttons and a Stop on one does not change the other (Chrome check with two virtual GRBL machines).
21. Given the profile of a removed machine, then it shows "Machine removed" and every job button is greyed; the profile and its settings stay.
22. Given a status request for all machines, then the connector answers with one entry per machine (name, id, kind, state, running job and line count) in one reply.
23. Given the wire format, then a golden file of a two-machine status and of a started job per machine is in `tests/fixtures/` and read back by the app side.
24. Given the gate, then `curvyo-connector-core` still builds for `wasm32-unknown-unknown` and has no I/O.

Slice 2
25. Given the Machines tab with a paired connector, then its connector part lists the connector's machines, each with name, kind and state, and an Add machine button.
26. Given Add machine, when name, controller kind and its port or host are filled and confirmed, then the machine appears in the list and in the connector's `connector.toml` (format 4); no success toast.
27. Given a machine row, when its name is edited inline, then only the display name changes; the id and every bound profile stay.
28. Given a machine row, when the trash is pressed, then the row turns soft red and a second press removes it (inline delete confirm, no dialog).
29. Given a machine that has a job running or queued, when Remove is pressed twice, then it is refused with "A job is running on this machine" and nothing is removed (Proposal).
30. Given a connector with one machine, then removing it leaves a connector with no machines (allowed; the list is empty with an Add machine button).
31. Given the Start form of `0169`, then it starts a connector with one machine named after the connector by default and further machines are added through criteria 25 and 26; the form shows no hint labels.

Slice 3
32. Given `curvyoctl --machine <name|id> status`, then it prints that machine; every command of `curvyoctl` takes `--machine`; a name matching two machines or none is refused naming the candidates.
33. Given `curvyoctl status` on a connector with several machines and no `--machine`, then it prints all machines (criterion 22); other commands refuse with criterion 4's message.
34. Given a connector with several machines, then it advertises one mDNS service (`_curvyo-conn._tcp`), not one per machine.
35. Given Frage 554 answered A, then the TXT record stays `name`, `proto` (now 2) and `txtvers`; no machine count, name, kind or port (the strict minimum of `0173` stays).
    - *2026-12-22: Frage jf5e A (`specs/crx6-connector-three-ways` slice 4) adds the key `setup=open` in maintenance mode only; no machine detail is added, and with several machines a fresh connector still announces once (criterion 34).*
36. Given Find connectors, then a discovered connector with several machines shows once; after adding it, its machines come from the paired connection, not from discovery.
37. Given `0173`'s Announce switch, then it applies to the connector, not to a machine.

## Out of scope

- Per-machine pairing, per-machine roles or rights (Frage 555 answered A: all machines for every paired role).
- One connector driving machines on several computers; a cluster or a remote connector manager.
- The machines overview across several connectors (state, queue, time left on one page) and phone notices: the next story after this one (`docs/2026-12-06-production-gap-analysis.md`, point 2).
- Running one job split across machines.
- A universal machine abstraction: each controller kind stays behind its existing seam.
- Any new controller kind (Frage 552 default D).
- Keeping protocol 1 or formats 1 to 3 alive except reading the old file (criterion 2).

## Answered questions

Frage 554 (CONNECTOR-MULTI-TXT): what the mDNS record says about machines. Answered A by the customer, 2026-12-07.
- A: nothing about machines (name, proto, txtvers only)
- B: the machine count in TXT
- Reason for A: a count is harmless today, but any machine detail broadcast to the whole network is a leak we cannot take back, and the app gets the list after pairing anyway.

Frage 555 (CONNECTOR-MULTI-RIGHTS): what a member may do. Answered A by the customer, 2026-12-07.
- A: a member sees and drives all machines of the connector; only the owner adds and removes machines and pairs
- B: the owner grants a member individual machines
- Reason for A: per-machine rights double the pairing and role UI for a workshop of one to three people.

## UX notes
(filled in by ux-engineer before Ready; the connector part of the Machines tab, the machine row, the "Machine removed" profile state)

## Links
Requirements: `R-MFG-011`  Specs: `0064-machine-connector`, `0118-machine-control`, `0127-connector-grbl-serial`, `0132-connector-job-queue`, `0169-connector-launch`, `0173-connector-network`, `0174-laser-job-quality`  ADRs: 0035, 0071, 0112 (a new ADR for protocol 2 and format 4 by the architect)  Analysis: `docs/2026-12-06-production-gap-analysis.md`  PR: -
