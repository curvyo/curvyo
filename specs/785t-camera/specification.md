# Camera: cameras on the machine, calibrated to the bed, used to place and measure

Status: Draft (concept epic, 2026-12-14; not buildable as a whole, each slice becomes its own spec; nothing before PR #685 is merged and `1n95` slice D has made the connector standalone; Fragen arnx, bh7y, 8avz, 4paj, 7dgj open with defaults). This is the camera concept that `0121`, `0123`, `0140`, `5mrn` and `3q0n` slice 13 call "`0120` camera-calibration" and that nobody wrote; the number `0120` is not used, this folder is its home.
Priority: Should
Origin: Customer (2026-12-14, translated): "a concept for how several cameras are connected to the connector and then the images are fused or also kept separate, workpiece detection, transfer to Curvyo: that works already [as a concept]. But it is a complex topic." The slices and every figure below are **(Proposal)** until a slice is Ready.

## Problem and goal

Four accepted specs wait for a camera that does not exist: print-then-cut finds its marks in a snapshot
(`0121` slice 3), the CNC page offers a board outline as stock (`5mrn` slice 2), the machine pane reads a
ruler or a test mark from the picture instead of a caliper (`3q0n` slice 13), and the laser page wants the
job drawn over the real workpiece (`0140`, `0123`, today without a camera). Each stated what it needs and
each said "that is `0120`". Today **no camera exists anywhere in the app** except the browser camera that
takes a material photo (`0112` criterion 27), which is unrelated to the machine.

Goal: one **camera layer** that every consumer uses the same way: a camera is attached to a machine
(connector), is calibrated once, and then answers two questions: "give me the picture of the bed" and "where
is this pixel in machine millimetres, and how sure are we". Everything else (marks, stock, workpiece,
backdrop, measure) is a consumer of those two answers.

This is a concept epic: it fixes the meaning, the split of work, the data on the wire, the privacy rules and
the slice order. It builds nothing, and the connector side waits for `1n95`.

## What other tools do (from memory, **unverified**, to check before a slice is Ready)

- **LightBurn** (unverified): a Camera Control window; USB webcams and its own camera products; a
  **lens calibration** wizard (a printed checkerboard shown to the camera at several angles) and a
  **camera alignment** wizard (the laser burns marks at known positions, the maker clicks them in the
  picture, a transform is stored per machine); **Update Overlay** takes a snapshot that becomes the
  backdrop under the design; Print and Cut and "trace the workpiece" use the snapshot; both an overhead lid
  camera and a head-mounted camera are described. One camera per machine, no fusion, no stated accuracy
  figure, one plane (material thickness shifts the result, the manual tells the maker to fix the
  material height). Calibration lives on the PC, not on the machine.
- **Glowforge** (unverified): a lid camera and for some models a head camera; the picture is the placement
  surface, calibration is factory work, nothing is exposed to other programs.
- **xTool, Ortur, Epilog, Trotec** (unverified): vendor cameras with the vendor's own software; some
  stream over a network protocol; none is reachable from a third-party program in a documented way.
- **Mills and plotters** (unverified): Cricut and Silhouette read printed marks with an optical sensor in
  the carriage (no picture); CNC controllers use touch probes, camera alignment is rare.
- **What we do better:** the calibration states its accuracy in millimetres and shows when it has gone
  stale; the camera belongs to the machine at the connector, so every client (and a third-party program
  per `1n95` slice G) sees the same picture and transform; the same layer serves laser, CNC and plotter;
  nothing leaves the machine by default.

## Terms (one-line meanings, **Proposal**, to confirm)

- **Camera**: a device that gives still pictures (snapshot) of a part of a machine's work area, reached
  through its connector.
- **Calibration**: per camera, the stored numbers that turn a picture pixel into a point on the bed plane
  in machine millimetres, plus a measured accuracy.
- **Bed image**: a picture whose pixels are bed millimetres at a stated scale (undistorted and warped
  to the bed plane); from one camera or fused from several.
- **View**: one named picture source the maker can show: one camera's bed image or the fused one.
- **Detection**: a pure function from a bed image to shapes in bed millimetres (marks, an outline).

## Camera kinds

| Kind | Sees | Reached by | Notes (Proposal) |
|---|---|---|---|
| Overhead bed camera (lid or frame) | the whole bed or a large part | UVC on the connector's host | The common case; fixed; one calibration holds until it is bumped. Pixel size is the limit (see Accuracy). |
| Head-mounted camera | a small patch under the head | UVC or the controller's own link | Moves with the head; the picture has meaning only with the head position at capture; high resolution per mm, small field. |
| USB/UVC (webcam, endoscope) | depends on the mount | v4l2 on Linux hosts; the connector also runs on a small board next to the machine | The transport of the first two rows. |
| Network camera (RTSP or HTTP snapshot) | any mount | URL set by the owner | Also an IP camera over the bed; latency and credentials are the owner's problem. |
| Vendor built-in camera | as the vendor mounted it | the vendor's protocol, in a machine family's connector driver | One vendor and family at a time (`CLAUDE.md` §6); needs a documented protocol; not first. |

A camera is a fact of one machine, not of a project: it is **not** stored in the `.curvyo` file.

## What lives where (target, **Proposal**; the split rule of `1n95` applies)

| Part | Holds | Does not hold |
|---|---|---|
| **Machine database** (`5wxg`) | per machine: "has a built-in camera of kind K", usual mount, nominal field of view, vendor stream address pattern; data only, each with a source | calibration values, anything per unit |
| **Connector** (`connector-core`, `-io`) | the list of cameras and their settings (exposure, focus, resolution), capture of a snapshot, optionally frames, the **stored calibration per camera** with its date and accuracy, who may see it | the document, detection, the consumers' logic |
| **A new pure crate** (name and layout: architect; ADR; `forbid(unsafe_code)`, builds for wasm32) | undistort, plane homography, calibration solve and accuracy statistics, fusion, detection of marks and outlines; no I/O | capture, files, network |
| **App** | the camera pane, the calibration assistant (steps, the maker's clicks), the backdrop and consumers' buttons | image math (it calls the crate), the camera device |

Why calibration sits at the connector: it describes one physical unit mounted on one machine; a second
computer or a third-party client must not recalibrate it. Why the maths is in a pure crate: the same function
runs in the browser, in tests with synthetic images and in the connector for its own checks (as the planner
of `1n95` slice E). No OpenCV (a C++ dependency that does not build for wasm32): the maths needed is small
(Proposal; the architect decides, `cargo deny` applies).

## Calibration, per camera

1. **Lens distortion** (Proposal): the pinhole model with radial and tangential terms; a fisheye model for
   wide-angle lids. Shown to the maker with a printed or on-screen checkerboard held in front of the lens
   in 6 to 10 poses; the app shows the residual in pixels and rejects a bad pose. Skippable when the lens
   is nearly rectilinear (a long focal length); then the accuracy figure says so.
2. **Image to bed** (Proposal): a plane homography from at least 4 pixel to millimetre pairs; better 9 or
   more. Sources of the points: (a) a **printed target** with known mark spacing laid on the bed (ArUco or
   dots; no machine motion), (b) **marks the machine makes itself** (the laser burns, the plotter draws, a
   mill scribes a grid at known positions; the maker clicks or the detection finds them; the slow but
   most honest way, as LightBurn does), (c) the head position when a head-mounted camera sees a mark. The
   machine-made grid has an error budget of the machine's own accuracy and says so.
3. **Height and focus** (Proposal): the transform is true for **one plane** (the calibration plane,
   usually the spoilboard or the honeycomb). A workpiece of thickness t is nearer the lens and appears
   larger; an overhead camera at height H mis-places an edge at the top face by about t/H of its distance
   from the optical axis. The calibration stores the plane height and an estimated camera height;
   consumers pass the workpiece thickness and the function corrects it, or the app shows "valid for
   the bed plane; the top of a 10 mm board is off by up to x mm". Focus and exposure are **fixed during
   a measure** (needs of `0121`), set by the owner, never auto during calibration or detection.
4. **Accuracy statement** (Proposal): after the solve the app measures, on points **not used** for the
   fit, the error in bed millimetres: mean, maximum, and the pixel size on the bed (mm per pixel). It
   shows one line "Accuracy 0.4 mm (max 0.9 mm), 0.31 mm per pixel, plane Z 0, calibrated 2026-12-14" and
   stores it. Print and cut needs at most **0.3 mm** (`0121`), stock outline **0.5 mm** (`5mrn` criterion
   16); a consumer greys its button with the reason when the stored accuracy is worse than it needs.
5. **Staleness** (Proposal): the stored calibration carries one or more **reference marks** (fixed points
   on the frame, an ArUco tag or a printed dot) whose pixel positions are remembered. A cheap check on each
   snapshot compares them; if they moved more than a threshold the camera is marked "moved: calibrate
   again" and no consumer silently uses the old transform.

**Resolution is the honest limit.** A 1920 x 1080 picture over a 600 x 400 mm bed is about 0.31 mm per pixel
(600 / 1920); the best detection of a round mark gets perhaps a tenth of a pixel, so 0.3 mm is reachable
only with sharp marks, good light and a good lens, and not for edges of a rough board. This is why the
concept also covers fusion of several cameras (more pixels per mm) and a head-mounted camera (the best
accuracy per mm, the smallest field).

## Several cameras, fusion or separate views

**Connectors and cameras.** One connector may carry several cameras (a lid camera and a head camera, or
four cameras over a large bed); a camera belongs to exactly one connector and one machine. Several
connectors each have their own cameras; the app shows the cameras of the machine currently chosen
(`3q0n`), never mixed across machines. A camera has a stable id and a maker's name ("Lid", "Head", "Left").

**Separate views** (no fusion): the maker picks a camera in the camera pane; each view is a bed image of
its own region with its own accuracy. Right when the cameras do not overlap (a head camera next to a lid
camera), when one wants the best accuracy only in one region, or when the cameras differ in kind. Always
available, needs no extra maths.

**Fused bed image** (Proposal): the bed images of cameras that overlap (or tile) the bed are warped to
the common bed plane and joined into one picture, with a feathered seam and a per-pixel record of which camera
supplied it. Right for a big bed and several overhead cameras; gives one backdrop and one detection run
over the whole bed, and more pixels per mm. The fused image's accuracy is the **worst** of the cameras
contributing to the region, shown as a map; two cameras that disagree about a mark in the overlap by
more than the stated accuracy mark "calibration inconsistent". No fusion of different planes (a head camera
and a lid camera are not fused; the head camera adds detail through a **mosaic**, below).

**Mosaic by moving the head** (later, Proposal): the head camera is moved over a grid of positions by the
connector's jog (`0118`), a snapshot at each, joined into a high-resolution bed image of the area asked
for; accuracy then also depends on the machine's positioning. Never while a job runs.

**Where fusion runs** (Frage bh7y): in the app's pure crate (Proposal, default) or in the connector. In the app
the connector stays a pipe for "snapshot and calibration" and a third-party client is not forced to
accept our fusion; in the connector one fused picture is sent, less to move over a slow link.

## Snapshot and live view

- **Snapshot** (first): on demand a still of one camera at the camera's resolution, as JPEG, with a
  timestamp and the exposure settings; also the head position and the plane height if known. This is
  all that print and cut, stock and the backdrop need.
- **Live view** (later, Frage 8avz): a stream of frames from the connector, limited to a frame rate and a
  size the connector and the link agree (Proposal: 5 frames per second, longest side 1280 pixels,
  JPEG per frame, over the existing WebSocket as separate binary messages that can be dropped under load).
  Live view is for placing the workpiece by eye and for the head camera; it must never take bandwidth
  from the status stream or a running job (`0064` safety; the connector drops frames, never job lines).
- Neither the stream nor a snapshot changes machine state; a camera that stalls never stops a job.

## What crosses the wire from the connector to Curvyo

All additive and optional per `1n95` slice B and ADR e7py: the client says in `Hello` which protocol
minor it speaks; a connector without cameras answers `UnknownType`; capabilities list `cameras` (Proposal).

| Message (Proposal, names for the ADR) | Carries |
|---|---|
| `ListCameras` / `Cameras` | per camera: id, name, kind, resolution, can-live, has-calibration, accuracy, calibrated-on, moved flag, visible-to-members, relay flag |
| `Snapshot { camera, max_side? }` / `SnapshotTaken` | JPEG bytes (binary frame), pixel size, timestamp, exposure, head position (head cameras) |
| `GetCalibration { camera }` / `Calibration` | lens model and numbers, homography, plane height, camera height, reference marks, accuracy block (small JSON) |
| `SetCalibration`, `SetCameraSettings`, `RemoveCamera` | owner only (`OwnerRequired` as in `3q0n`); the solve itself is done in the app and sent as numbers, the connector stores it |
| `StartLive` / `Frame` / `StopLive` | live view (later), binary frames, droppable |

- **Size**: a 1080p JPEG at quality 85 is about 200 to 500 KB; a snapshot is one request, not a
  stream. The 5 frames per second live view is about 1 to 2 MB per second on the LAN, which a relay should not carry.
- **Not on the wire**: detection results. The pictures come to the app and the app detects, so no
  results have to be trusted from a remote computer and the conformance tests of `1n95` slice B need
  no vision code.
- The **machine database** download carries no pictures; the project file carries no camera data
  except what a consumer deliberately saves (the numbers of a fit: `0121`; an optional **backdrop**, see below).
- A third-party client (`1n95` slice G) sees the same messages; its role is checked as for every
  message; the connector's conformance cases get two cases for `Snapshot` (member allowed, no camera error).

## Privacy and who may see (concerns `CLAUDE.md` §3: data leaving the machine)

- **Local by default**: capture, calibration, fusion and detection run on the maker's own computers;
  a picture never goes to a Curvyo service, a cloud account or telemetry (R-SYS-007, `0112` criterion 33,
  `5mrn` criterion 15). Detection is a local function in the app, not an online service.
- **A camera sees the room**: faces, papers, a workshop. Hence: no picture is written to disk by
  default (session memory only); no recording; no "save the stream"; a saved backdrop (below) is an
  explicit action with a warning like the one of `0058` about EXIF and content.
- **Relay and cloud path** (Frage 4paj): the connector can be reached through the sync service's relay
  (ADR 0035, ADR 0004 §5). Proposal: **snapshots over the relay are off until the owner switches them on per
  camera**, end-to-end under the connector's session key (the relay sees bytes it cannot read), live view
  never over the relay, a size cap per snapshot; and the camera list says "reachable only on the local
  network" otherwise.
- **Who may see** (Frage 7dgj; roles as in `0118` and `3q0n`): the **owner** sets up, calibrates,
  changes settings, removes, and decides per camera whether **members** may view; a member never changes
  a camera (as "only an owner can change anything about the machine", `3q0n`); a viewer of a camera
  sees what the owner allowed; a camera that is not shown to members is not listed to them; the
  audit log of the connector (`curvyoctl audit`) records a snapshot with the client's name.

## What each consumer needs

| Consumer | Needs from the camera layer | Slice here |
|---|---|---|
| `0121` print and cut, slice 3 | a snapshot; image-to-bed with stated accuracy (at most 0.3 mm); a pure "pixel to machine mm" function so marks' pixel positions become measured positions with **no new fit code** (ADR 0081); fixed exposure and focus during a measure; marks found by click, then automatically | 3 and 4 |
| `5mrn` slice 2, Detect stock | the same snapshot and map on a CNC page; closed outline of at least 10 x 10 mm; thickness not measured; local; 0.5 mm on a 300 x 200 board in a synthetic test | 5 |
| `3q0n` slice 13, camera as measuring source | the same pure function; the maker clicks two ticks of a ruler in the snapshot (slice 11) or the first mark of a power ramp (slice 12); Frage py0y A rules: Curvyo measures and **proposes**, the maker confirms, no live adjustment during a job (slice 14 rules) | 3 |
| `0140` laser positioning | a backdrop under the frame preview so the maker sees the frame on the workpiece; later "place the job here" by picking a point in the picture (camera alignment is out of `0140` today) | 2, 6 |
| `0123` raster engraving | needs nothing today; a backdrop makes placing a photo on a real item possible | 2 |
| `0102` fixtures, `0161` CNC | stock, fixtures and a clamp seen on the bed as a check against the drawn layout (later; a "layout differs" hint) | 5, later |

The camera layer **offers** these functions; each consumer's own spec keeps its own criteria and calls the
same two answers (picture, pixel to mm with accuracy). If a consumer needs something not listed here the
change goes first into this concept.

## Seams

- **`1n95` (open machine connector)**: the camera belongs to slice D's standalone connector and to B's
  versioned protocol (messages above are additive; a client says its minor; no camera message without the
  `cameras` capability). The camera capture dependency (v4l2/UVC, RTSP client, JPEG encoder) is platform I/O
  in the connector's `-io` crate; ADR 72h7 (own repository `curvyo/connector`) means a camera feature is a change
  in that repository's protocol spec (CC0, e7py); the conformance cases are added there. The
  machine database (`5wxg`) gets fields for "built-in camera of kind K" (data only) in a database release,
  not code. **Nothing here starts before `1n95` slice D**; until then a camera may be tried only in an
  experiment that does not enter the connector.
- **`3q0n` (machine setup and jog)**: the camera pane is a **tab or section of the Machine pane**, the Setup
  assistant gets a "Camera" step at the end (Proposal), slice 13 plugs the pure function in, owner and
  member rules are the ones of `3q0n` (a member cannot calibrate). Slice 13 stays "Not Ready before this
  concept's slices 1 to 3 are Done".
- **`0121`/`5mrn`**: both name `0120`; after the customer accepts this concept the owners of those
  specs change that name to `785t` (not done here; this concept does not edit other specs).
- **`0064`/`0118`**: the job and jog paths are unchanged; a camera never sends a motion command; the head
  position for a head camera is read, not set; the mosaic uses the existing jog with the owner's confirmation.

## Slices (ordered, each its own spec later; each ends with something the customer can try)

1. **Camera on the connector, snapshot** (needs `1n95` D): list cameras, take a still, show it in a
   camera pane; first kind per Frage arnx. Demo: the picture of the bed in the app, uncalibrated.
2. **Calibration for one overhead camera, bed backdrop**: lens model, plane homography, accuracy line,
   reference marks and the moved check; the picture drawn aligned under the page as backdrop (session
   state, not saved). This is the `0120` the others named. Demo: draw a square, burn it, see it over the
   picture at the right place; the app says "Accuracy x mm".
3. **The pure function for consumers**: `pixel to machine mm` (with plane height), exposed to `3q0n`
   slice 13 and `0121` slice 3; ticks clicked in the snapshot.
4. **Mark detection and print-then-cut** (`0121` slice 3): marks found in the snapshot, fit as today.
5. **Workpiece and stock detection** (`5mrn` slice 2 and the laser's workpiece outline).
6. **Live view** (Frage 8avz): droppable frames, head camera placing, "place job here".
7. **Several cameras as separate views**: camera list, picker, per-region accuracy.
8. **Fused bed image** (Frage bh7y): joined overlap, consistency check, accuracy map.
9. **Head camera and mosaic**: head offset calibration, snapshots with position, mosaic by jog.
10. **Network (RTSP/HTTP) cameras**, then **vendor built-in cameras**, one family at a time.
11. **Snapshots over the relay** (Frage 4paj), owner switch per camera.
12. **Saved backdrop and thickness correction of the top face**: backdrop in the project (its own feature
    level; `format_version` is frozen, ADR dqvc), material height input.

Order rule: 1 to 3 give the measuring path the three waiting specs need; 4 and 5 unblock them; 7 to 12 widen it.

## Acceptance (this concept)

The customer signs off the meanings (Camera, Calibration, Bed image, View, Detection), the split of work
(connector stores and serves, pure crate computes, app drives), the privacy rules, the order of slices, and the
five Fragen, or leaves the defaults. Criteria per slice are written when that slice moves to Ready, with
the first checks already known here: a synthetic target image with a known homography reproduces the
mm positions within 0.05 mm (calibration test, no hardware); the accuracy statement uses held-out points; the
fused-image seam of two synthetic cameras is within the worse accuracy; a snapshot over a member role
works only if the owner allowed it; no picture is written to disk or sent beyond the LAN in a default session.

## Out of scope (whole epic)

- A camera inside the browser as machine camera (`getUserMedia` of a PC is the material photo of `0112`,
  not this); a phone as camera; AI vision, object recognition beyond marks and outlines; recording video.
- Live correction of a running job (`3q0n` slice 14 rules); a camera that moves the head or sets power.
- Measuring thickness, depth or Z by camera (a probe is `3q0n` slice 16).
- Cloud storage of pictures, accounts, any telemetry, a camera store.
- Non-planar bed correction (a rotary, a curved surface), 3D reconstruction.
- Writing the connector or the crate: this is a concept; the ADRs (crate layout, wire messages, capture
  dependency) are the architect's, per slice.

## Questions for the customer (batched, none blocks)

Frage arnx (CAM-FIRST): Which camera kind first?
- A: **USB/UVC overhead camera** on the connector's host (slices 1 to 5).
- B: A vendor built-in camera of one machine (needs that vendor's documented protocol; the customer names the machine).
- C: Network camera (RTSP or HTTP snapshot) first.
- Recommendation: A (the most common aftermarket camera, no vendor lock, testable with a fixture image). Default if unanswered: A.

Frage bh7y (CAM-FUSION): Where does fusion of several cameras run, and when is it built?
- A: In the app's pure crate; connector sends separate pictures and calibrations; built as slice 8, after separate views.
- B: In the connector; it sends one fused picture.
- C: No fusion at all; separate views only.
- Recommendation: A (the connector stays a pipe, a third-party client is not forced to take our fusion, tests need no hardware). Default if unanswered: A.

Frage 8avz (CAM-LIVE): Is live view part of the first slices?
- A: No; snapshots only until slice 6.
- B: Yes, with slice 1 (5 frames per second, droppable).
- C: Never; snapshots only.
- Recommendation: A (snapshots are all that print and cut, stock and measure need; live view adds bandwidth and relay questions). Default if unanswered: A.

Frage 4paj (CAM-RELAY): May camera snapshots go through the sync service's relay?
- A: Not at first; later, only when the owner switches it on per camera, end-to-end encrypted, never live (slice 11).
- B: Never; cameras work on the local network only.
- C: Yes by default like other connector traffic.
- Recommendation: A. Default if unanswered: A (a camera can see people; leaving the machine needs an explicit owner act).

Frage 7dgj (CAM-VIEWERS): Who may view a camera?
- A: Owner always; members only for cameras the owner marks visible, default visible on the local network.
- B: Owner only.
- C: Every paired client.
- Recommendation: A (members can already run jobs, so seeing the bed is normal; hiding is one switch). Default if unanswered: A.

## Links

Requirements: R-MFG-011 (connector), R-MFG-LASER-002, -003, -006, -007, R-MFG-CNC-004; camera has no requirement row yet (R-MFG-CAM-001 to be added by the product owner when the customer accepts the concept, Proposal).
Builds on / waits for: `1n95` (slices B, D, G; ADRs 72h7, 5wxg, e7py), PR #685, `3q0n` (slice 13, Frage py0y), `0064`, `0118`, ADR 0035, 0071, 0081.
Consumers: `0121` slice 3, `5mrn` slice 2 (Frage kt2m), `0140`, `0123`, `0112` criterion 33.
PR: none (concept).
