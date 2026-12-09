# ADR 92ty: A thread link on a paint

**Status:** Proposed 2026-12-09 (architect); `needs-customer` (document model). It realises the
customer's answer Frage 6 B (an object applied from a palette entry keeps its thread: maker and code) with
the default of Frage 57md A (any other change of that paint's RGB drops the link) of
`specs/0022-color-management`, slice R9 (criteria 77 to 82). Accepted with that story's PR. Choices
marked **(Proposal)** are the architect's.

Relation to earlier ADRs:

- Adds two style registers to the object style of `specs/0007` and [ADR 0002](0002-document-model-units-and-svg-round-trip.md);
  shares one `format_version` bump with [ADR pbzb](pbzb-project-colour-history-and-palette-copies-in-the-project-file.md).
- The registers are style keys, so [ADR 0015](0015-node-references-and-ancestor-resolved-state.md) (a
  linked clone reads its original's style), [ADR 0016](0016-clone-overrides.md) (`own_style` carries the
  style keys) and [ADR 0113](0113-one-in-app-clipboard-for-objects-and-nodes-with-a-marker-on-the-system-clipboard.md)
  (copies carry the style) take them along with no rule of their own (criterion 80).
- Adds two attributes to the `curvyo:` profile of the SVG writer and reader of
  [ADR 0018](0018-svg-import-crate-parser-and-limits.md); merge per register as
  [ADR 0009](0009-concurrent-editing-semantics.md).
- The maker and code come from entries of [ADR 1v1w](1v1w-palette-store-as-gpl-text-with-curvyo-comment-lines.md)
  and [ADR r5pn](r5pn-palettes-provided-by-extensions.md); the embroidery job of
  [ADR 0097](0097-cutting-plotter-embroidery-and-cnc-families.md) reads the thread list.

## Context

The link must ride with the colour through undo, copies and clones, must vanish when the colour changes
by another route, and must survive a merge where one member applies a thread while another edits the
colour. Stroke and fill colour are separate LWW registers (`stroke`, `fill`); a link in a third register
can merge against a colour it was not written with.

### Options considered

- **A. One atomic register per paint, `stroke_thread` and `fill_thread`, holding maker, code, name,
  palette and the RGB it was applied with; a link is in effect only while its paint is Solid with exactly
  that RGB (chosen).** A merge that pairs a link with another colour, or any writer that forgets to drop
  it, leaves a link that reads as absent. Every reader applies one rule.
- **B. The same register without the RGB.** Correct only if every writer of a colour drops the link and
  no merge interleaves; a concurrent edit would list a thread the object does not show.
- **C. A link per object.** Stroke and fill can be different threads (criterion 77 says per paint).
- **D. Only a palette id and entry index.** Breaks when the palette is edited, deleted or absent
  (criterion 82 keeps maker, code and name).

## Decision

1. **Registers** `stroke_thread` and `fill_thread` in the object's style map, each an atomic map value
   (written whole): `maker` (1 to 40 characters), `code` (1 to 24), `name` (0 to 40, absent when the entry
   has none), `palette` (the entry's palette id, a UUID or `<extension id>/<palette id>`, at most 80
   bytes), `rgb` (`#RRGGBB`). A value that breaks these rules reads as no link, silently, and is never
   rewritten on read.
2. **In effect** only when that paint is Solid and its RGB equals `rgb`; otherwise it is absent for every
   reader (panel, thread list, SVG export, copies). The paint's opacity and its on/off state do not matter
   (threads have no alpha, criterion 78).
3. **Writers** (session, one commit and one undo step with the colour, criterion 77 to 79). Applying an
   entry that has a maker and a code writes colour and link on each selected object's paint. Every other
   colour commit of the colour block that changes that paint's RGB (picker, hex, eyedropper, history, an
   entry without maker and code, a model field of R10) deletes the register in the same commit, so a stale
   link never waits to revive. The "old" button restores the colour together with the link the session
   captured with it. Paint kind changes (Solid to gradient or pattern) delete it too.
4. **Merge.** Per register, last writer wins (ADR 0009). With decision 2 a concurrent picker edit and a
   thread apply end either with the thread's colour and link, or with the edited colour and no link in
   effect. **Accepted residue (Proposal):** if a member later sets exactly the link's RGB by another route
   on a merged state that still holds the register, the link is in effect again; it then names a thread
   of exactly that colour.
5. **Thread list** (criterion 81), `curvyo-document-core`, module `thread_uses.rs`:
   `thread_uses(document, objects) -> ThreadUses` over the objects given (the whole document, or a job's
   members), reading each object's resolved style (clones through their original): per distinct
   (maker, code) the name (the first one met) and the number of objects; for Solid paints that are on and
   have no link in effect, each distinct RGB with its number of objects. Paints that are off are not
   counted **(Proposal)**. It lives in document-core because `curvyo-embroidery-core` may not depend on
   `curvyo-ui-core` (ADR 0034 §2); the job's presentation is the embroidery story's.
6. **SVG** (criterion 82). The writer adds `curvyo:stroke-thread` and `curvyo:fill-thread` to an element
   whose link is in effect, value `maker=…;code=…;name=…;palette=…` percent-encoded for `%`, `;`, `=` and
   control characters (the encoding of ADR 1v1w). `curvyo-svg-core` carries the value as an opaque
   string; `curvyo-ui-core`'s mapping encodes and decodes it. On import the link is kept when the paint is
   Solid, with `rgb` taken from the imported paint. `CURVYO_FORMAT` stays `1` **(Proposal)**: an older
   reader ignores the attributes and keeps the colour, which is what a plain SVG gives (R-SYS-006).
7. **Format.** The bump of ADR pbzb decision 7 covers the two registers. A file below it has no links.
8. **Crates.** `curvyo-document-core`: `thread_link.rs` (the value, its codec and the in-effect rule) and
   `thread_uses.rs`; the two keys join the style key list (`style_codec.rs`) and with it `own_style` and
   the copy paths. `curvyo-svg-core`: two opaque attributes. `curvyo-ui-core`: SVG mapping, the entry to
   link conversion. `curvyo-editor-wasm`: the writers of decision 3. No new crate, no new dependency.

## Consequences

- Goldens: a project with linked stroke and fill, one with a stale link (RGB differs) and one with a
  damaged link value; an SVG with both attributes and its Curvyo round trip; the same SVG read as plain
  SVG keeps only the colours.
- Tests: link survives move, resize, rotate, width and opacity edits, undo and redo; dropped by every
  route of decision 3; carried by duplicate, copy and paste, and a clone; `thread_uses` counts on a
  fixture with clones, off paints and stale links.
- The link is a copy (maker, code, name), not a reference: a later edit of the palette entry does not
  change objects already applied, and a deleted palette leaves every link readable (criterion 82).

## Amendment 2026-12-09 (architect review of the R1 to R9 build): no link on a paint that is off

Decision 6 is narrowed: the writer adds `curvyo:stroke-thread` / `curvyo:fill-thread` only where the
link is in effect **and the paint is drawn** (stroke on; fill on and Solid). A paint that is off is
`none` in SVG and has no colour to pair the link with, and the importer keeps a link only on a Solid
paint that is on, so writing it would be dropped on the way back in. An SVG round trip therefore loses
the link of an off paint together with that paint's colour, as it already loses the colour. Decision 2
is unchanged inside the project file (an off paint keeps its link there). When strokes are exported as
paths, the outlined stroke carries no thread attribute (Proposal; the embroidery job reads the
document, not the SVG).
