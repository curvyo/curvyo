# Adding to the project file: features, not a version number

ADR [dqvc](../adr/dqvc-project-file-features-instead-of-a-version-per-change.md). `format_version` is frozen
(110) and is not raised for a story any more; content that older builds do not know is a **feature** in
`curvyo-document-core/src/features.rs` (`REGISTRY`).

## Adding a feature

1. Choose the **level** by what an older build would do wrong with the data:
   - `Optional` when it can ignore the data and everything it draws, cuts and burns stays right. Build the
     data so that this is true: next to a value that depends on older data, store a **fingerprint of that
     data** (the RGB a thread link was made for) and use the value only while the fingerprint still matches.
   - `Readonly` when an older build could show the file but would damage it by editing (a new operation kind
     it would skip). The older build opens it, saving is off.
   - `Required` when an older build would draw, cut or burn wrongly and cannot show it safely. It refuses.
2. Add a `Feature { name: "<area>.<thing>", v: 1, level, since: "<release>", used: fn(&Document) -> bool }`.
   `used` is true only when the document really holds the content, so a file without it lists nothing and
   stays readable by every build.
3. Write the keys only when they differ from the default a missing key reads as. Never change what an existing
   key means: that is a new feature (or a new key).
4. A golden named by the feature, `tests/fixtures/<area>_<thing>_v1.curvyo`, and a test that an older reading
   (the key removed) opens it.
5. A change of the feature's own format raises its `v` (with a migration from the earlier `v` and a golden);
   a higher `v` than a build knows is handled by the feature's level.

## At a release

Copy the registry's `name: v` pairs into `curvyo-document-core/features.released.json`. The test
`the_registry_keeps_every_released_feature` then keeps them. The cut of the preview files (raise the oldest
readable `format_version`, delete the migrations below it) is its own change at that moment.

## What older builds keep without being asked

Unknown Loro keys, unknown manifest fields, unknown feature entries and unknown zip members are written back
as they were (`container_passthrough.rs`). A name is derived (rebuilt on save) only when it is listed in
`OWN_MEMBERS` there.

## What view only does in code

A `readonly` feature of a newer build (or a shared join that carries one) sets the document's read-only
notice (`Document::read_only_notice`, `set_read_only_notice`). While it is set: no history step is committed
(core `commit_*` withholds history steps only; the recovery, relay and window-link guards live in `curvyo-editor-wasm`: `recovery.rs`, `sync_events.rs`, `sync_records.rs`, `window_link.rs`), Undo/Redo, presses and the tools do nothing (the tool stays Select), the project is never
dirty, no recovery delta is produced, no relay or window-link update leaves, Save and Save as are refused, and
Export job file and Send are off (`hand_out`, `export_job`, `send_job`). Export SVG stays on. An unknown node
kind is kept as an opaque node (no snapshot, not drawn) when the file lists an unknown non-required feature; otherwise the file is Damaged. Frage h62s (view only, A) and Frage c53f (output, B)
stand as defaults until the customer answers.

## UX notes: view only and refusal

Owner: ux-engineer, 2026-12-12. Authority: ADR dqvc decision 3 and the customer's word (a `readonly` feature
opens with saving and autosave off; a `required` one is refused, naming the feature; the same on a sync join).
Reuses existing patterns only: the Document preview pause (`docs/design-system.md`, "A preview is never a
commit", "Pen window states"), the canvas notice slot, `ui-elements.md` States, §16 and §19. `<feature>` is the
dotted name as the file has it (`cnc.pocket_clearing`): an older build has no label for it. It is set in the line's
own type, no quotes. `<since>` comes from the file and may be missing.

**1. View only, not "editable but unsaveable" (Proposal, Frage h62s).** A `readonly` document opens view only.
Edits that can never be saved are lost work by design. In a shared session they would also reach newer peers over
the relay, which is the damage the level exists to prevent. Without edits there is no committed step, so no
recovery copy is written (`0136` writes only after a step). The document never turns dirty, so the
unsaved-changes check never offers a Save that would fail. Core backstop for the implementer: while
`read_only_notice()` is set, the session refuses every history step and sends no relay update. Today only
`pack_for_save` and `Members::Save` refuse; `pack_recovery` and relay snapshots still pack. The implementer
draws the exact line for reserved commits.

**2. Notice.** This is the persistent line of the canvas notice slot, the Document preview banner without its frame
and without a button: `role="status"`, announced once on open, never focused, shown until the document closes.
- File: "Made with a newer Curvyo (uses `<feature>`, new in Curvyo `<since>`). Editing and saving are off so
  nothing is lost." Without `<since>`, the parentheses read "(uses `<feature>`)". This replaces the ADR's draft
  sentence, because editing is off too. The customer signs off the wording.
- Shared join: "Shared from a newer Curvyo (uses `<feature>`, new in Curvyo `<since>`). Editing is off so nothing
  is lost."
- A Document preview (a History row) takes the slot's persistent line while the preview lasts. The view-only line
  comes back when the preview ends (Proposal).
- The File tab project block's status line reads "View only" in place of "No changes since the last save". The
  window title becomes "Poster.curvyo (view only) — Curvyo".

**3. What is off, and how it looks.**
- *Edit surfaces:* the tool rail and the contextual bars are at 40 % and `inert`. So are the editing controls of
  the Style, Document and Layers tabs. This is the pause pattern of "Pen window states". Canvas presses do not move,
  draw or nudge anything.
- *Still on:* pan, zoom and hover. The tool is forced to Select. Selection draws the box only, with no handles, as
  under a shape tool, and keeps the size and position readouts. The rulers stay on. The History list stays readable
  and its rows open a Document preview; its revert and restore actions are inert.
- *Output (Frage c53f, default B):*
  - Export SVG stays on.
  - Job output and Send are off while view only: `aria-disabled` with the same reason line. A page that uses
    content this build cannot interpret (the ADR's example is an unknown operation kind) would be cut or burned
    without it.
  - The ADR's draft allows both. The customer decides.
- *Save and Save as… (Save a copy):* off. Core refuses both: Save as goes through the same `pack_for_save`. Allowing
  them would not help. A copy written by this build carries the same unknown features, so it would open view only
  again. Writing it without them would damage the content.
- *How Save and Save as… look:* both stay in place, so the 100 px block does not move. Each has `aria-disabled="true"`,
  is at 40 %, and stays a Tab stop. The tooltip is "Save (Ctrl+S)" with the muted reason line "Made with a newer
  Curvyo. Saving is off." This amends the File tab rule "Never dimmed or hidden by project state" for this one state
  (Proposal). Removing the two buttons, as the panel rule would have it, would hide the reason the maker is looking
  for.
- *Keys:* Ctrl+S, Shift+Ctrl+S and every editing key or chord (Delete, nudge, paste, undo) show a refusal in the slot:
  validation chip look, `role="alert"`, 8 s. The text is "View only: made with a newer Curvyo." The next refusal
  replaces it. `SaveError::ReadOnlyNewer` never reaches the error dialog. If it does anyway: "Can't save project" /
  "This project uses `<feature>` of a newer Curvyo. Nothing was written."

**4. Refusal (`required`).** The existing `ErrorDialog` (§19) shows the title "Can't open file" and one primary OK.
- With `<since>`: "This file uses `<feature>`, which needs Curvyo `<since>` or later. Update the app to open it."
- Without `<since>`: "This file uses `<feature>` of a newer Curvyo. Update the app to open it."
- `map_open_error` becomes a function that returns a `String` (today it is a `const fn`). The open project stays as
  it was.
- One line for each of the other places: the workspace tree row shows "Cannot be read: needs Curvyo `<since>`." or
  "Cannot be read: needs a newer Curvyo.". The recovery row gets the same text.

**5. Sync join (Share tab join block, `0095` §8).**
- A `required` feature in the shared registry is refused in the join block's `AlertLine` (`role="alert"`,
  `TriangleAlert`): "This shared document uses `<feature>`, which needs Curvyo `<since>` or later. Nothing was
  joined."
- With a `readonly` feature, the join proceeds view only (§2 shared text). Updates arrive live and none are sent.
- A peer that adds such a feature during a running session is detected (built, ADR dqvc option A): its
  presence and snapshot carry its feature list. An unknown `required` or `readonly` feature switches the running
  session to view only; the notice line reads "A collaborator now uses `<feature>`, which needs Curvyo `<since>`
  or later. This document is view only for the rest of the session." (without `<since>`: "... uses `<feature>` of
  a newer Curvyo. ..."). Unsaved local edits stay in memory and the next save is refused as in §2.

**6. Keyboard and a11y.**
- `inert` takes the paused rail and bars out of the Tab order. The File and Share tabs and the panel tab keys work
  as usual.
- Focus after open: the canvas.
- The status line and the banner are not live-repeated.
- All the text uses the existing chip and dialog tokens (12 px `--toolbar-icon` on `--toolbar-bg`), so no new
  contrast pair is introduced.

**Frage h62s (for the customer):** should a newer file be **A** view only (recommended, §1), **B** editable with
saving off (your changes are lost on close), or **C** editable with only Save a copy allowed (against ADR dqvc 3)?
Default if unanswered: A.

**Frage c53f (for the customer):** what may a view-only file produce? The options:
- **A** Export and Send on, with a notice naming `<feature>`.
- **B** Export SVG on; job output and Send off (recommended, §3: a wrong cut is worse than none).
- **C** Everything on, as the ADR draft says.

Default if unanswered: B.
