# Production gap analysis, 2026-12-06

Lead's notes after the customer's first productive laser job (Ortur LM3) and his question: what
is still missing in manufacturing so that LightBurn, PewPew Studio and similar tools look old.
Everything here is a **(Proposal)**; nothing is scope until the customer picks it. I know
LightBurn's feature set well; I do not know PewPew Studio's in detail and make no claims about it.

## Where Curvyo already stands apart

- One drawing drives laser, plotter, embroidery and CNC pages. No competitor does all four.
- The connector is a paired network service next to the machine, with a job queue (`0132`),
  machine control (`0118`), a virtual GRBL for tests (`0161`) and now discovery (`0173`).
  LightBurn is one desktop program holding one serial port.
- Fixtures and stored origins on the work area, material test grids with picks (`0028`, `0146`),
  synced libraries, QR series (`0170`).
- `curvyoctl analyse` (`0174`): we can measure a job. Nobody else shows this.

## Where we are behind today (table stakes)

1. **Motion quality.** The customer's job has 6 times more non-burning than burning distance and
   36,848 reversals; LightBurn runs the same machine more smoothly. `0174` slices 3 to 5
   (Optimise, common scan grid, overscan from acceleration, honest estimate) close this. Until
   this lands nothing else matters.
2. **Controller breadth.** LightBurn's moat is Ruida (most CO2 lasers), galvo and fibre (EZCAD
   class), Marlin, Smoothieware. We speak GRBL, grblHAL, HPGL, GP-GL.
3. **Camera.** Lens calibration, bed overlay, placing a design on a photographed workpiece.
4. **Rotary**, **print and cut marks** (`R-MFG-CUT-002`, Could), **kerf compensation** as a
   measured machine and material value.
5. **Daily editing speed** (`0175`, `0176`): copy, duplicate, lag while moving.

## What would make the others look old

Ordered by leverage, each builds on what exists.

1. **The planner wins on numbers.** After `0174`: per operation show "burn 23.7 m, travel 9 m,
   12 min 10 s" before the start, computed with the machine's real acceleration read from the
   controller. Add a preflight that names what the machine cannot do ("runs under 55 mm never
   reach 20000 mm/min"). A published `analyse` comparison of the same design from Curvyo and
   from LightBurn is the strongest argument we can make.
2. **The workshop, not the desktop.** One connector per computer that serves **several
   machines** (the customer's point, Frage 551). On top of it: a machines overview on any device
   (state, running job, time left, queue per machine), a notice on the phone when a job ends or
   stops, and a job history that keeps the exact job, settings and material so "run again"
   is one press. LightBurn cannot do this by design.
3. **Settings that learn.** A test grid already writes its pick into the material library. Next:
   a kerf test and a focus or interval test of the same kind, stored per machine, material and
   thickness, and used automatically (kerf offset on cut-outs, box generators of `0141`/`0147`
   taking the measured kerf). The maker never types a number twice.
4. **Repeat production.** Jigs exist as fixtures. Add: a part count per page ("make 40"), the
   connector counting done pieces across runs, serial data from `0170` advancing per run, and
   pause for reload between sheets. This is where small-series makers lose time today.
5. **Positioning without a camera first.** Frame loop with nudging (`R-MFG-LASER-006`), stored
   reference points (`R-MFG-LASER-007`), then print and cut marks found with the laser's red dot.
   A camera comes after that and can live on the connector (a webcam next to the machine),
   which also gives remote viewing for free.
6. **Controller breadth, one family at a time** (Frage 552), each behind the connector's
   existing controller seam and a virtual controller for tests.

## Several machines on one computer (customer, 2026-12-06)

Today: one connector process holds one controller, one listen port, one state folder; the app's
Start form manages exactly one. A second machine on the same PC needs a hand-made second
instance.

- **A: one connector, many machines.** `connector.toml` gets a list of machines, each with its
  controller; one port, one pairing, one mDNS entry; every request names its machine; queue, log
  and state per machine. Cost: connector protocol 2 and config format 4, hub and server become
  per machine, the app's Machines tab binds a profile to "connector + machine". Nothing is in
  the field, so the break is free now and expensive later.
- **B: one connector per machine, managed.** The app starts one instance per local machine, each
  with its own port, state folder and pairing; mDNS already tells them apart. Cheap, but N
  pairings and N open ports per computer, and no shared view of the computer's machines.

Recommendation A. It is the base of point 2 above.

## Questions

Frage 551 (CONNECTOR-MULTI): several machines on one computer (answered A by the customer, 2026-12-06; specified in `specs/0177-connector-multi-machine/`)
- A: one connector serves several machines (protocol 2, one pairing per computer)
- B: one managed connector instance per machine
- Recommendation A. Default if unanswered: A, specified and designed first, built after `0174`.

Frage 552 (CONTROLLER-NEXT): the next controller family after GRBL (answered D by the customer, 2026-12-06: no further controller family for now)
- A: Ruida (CO2 lasers)  B: galvo and fibre  C: Marlin and Smoothieware  D: none for now
- Recommendation D until a machine is at hand to test; golden files and a virtual controller
  alone are not enough for a first laser dialect. Default D.

Frage 553 (PRODUCTION-NEXT): what follows `0174` in manufacturing (answered by the customer, 2026-12-06: A, then C, then B; workshop first, then repeat production, then settings that learn)
- A: the workshop (multi-machine connector, overview, job history, phone notice)
- B: settings that learn (kerf and focus tests, automatic use)
- C: repeat production (part count, counters, reload pause)
- Recommendation A, then C, then B. Default A.
