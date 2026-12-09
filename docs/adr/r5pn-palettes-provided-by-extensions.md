# ADR r5pn: Palettes provided by extensions

**Status:** Proposed 2026-12-09 (architect); `needs-customer` (plugin model). It realises the customer's
answer Frage 4 B (extensions can install palettes; the embroidery extension provides thread palettes)
with the default of Frage f6mp A (no maker's chart ships until its licence is checked) of
`specs/0022-color-management`, slice R8 (criteria 73 to 76). Accepted with that story's PR. Choices
marked **(Proposal)** are the architect's.

Relation to earlier ADRs:

- Extends the compiled-in contract of [ADR 0034](0034-extension-contract-compiled-in.md) §4 and the
  `Extension` trait of [ADR 0080](0080-generated-objects-extension-trait-and-parametric-instances.md) §1 by
  one method; `curvyo-extension-core`'s `CHANGELOG.md` records it (0034 §5, the contract is `0.x`).
- Enable and disable stay [ADR 0034](0034-extension-contract-compiled-in.md) §6 (`extensions.toml`).
- Entries follow the limits of [ADR 1v1w](1v1w-palette-store-as-gpl-text-with-curvyo-comment-lines.md);
  projects keep copies of used provided palettes ([ADR pbzb](pbzb-project-colour-history-and-palette-copies-in-the-project-file.md));
  entries with maker and code feed the thread link ([ADR 92ty](92ty-thread-link-on-a-paint.md)).

## Context

The contract has six implementors of `Extension` (laser, cutter, embroidery, CNC, generators, codes). The
customer wants palettes from extensions; under Frage f6mp A no extension ships one in this story, so the
only producer is a test extension (criterion 76). CLAUDE.md §5 forbids speculative interfaces; this one is
the customer's explicit decision (Frage 4 B), not ours, and the method is tested with a used test double.
`Extension::manifest` is called on every id lookup and its value is serialised to the front end; a chart
of 400 entries does not belong in it.

### Options considered

- **A. A trait method `palettes()` returning static data, default empty (chosen).** No cost for the five
  extensions without palettes, no change to the manifest JSON, the data is `'static` and never copied
  until a palette is listed.
- **B. A `Contribution::Palette` in the manifest.** Rebuilt and serialised on every `manifest()` call;
  the front end does not need the entries there (the session lists palettes).
- **C. `.gpl` files shipped beside the binary.** A second install path, file I/O for the browser build,
  and no compile-time check of the data. Deferred to the wasm plugin route (ADR 0005).

## Decision

1. **Contract** (`curvyo-extension-core/src/palette.rs`):
   `ProvidedPalette { id: &'static str, name: &'static str, maker: Option<&'static str>, entries: &'static [ProvidedEntry] }`
   and `ProvidedEntry { rgba: [u8; 4], name: Option<&'static str>, code: Option<&'static str> }`. The
   trait gains `fn palettes(&self) -> &'static [ProvidedPalette] { &[] }`. An entry's maker is its
   palette's.
2. **Identity.** The full id is `<extension id>/<palette id>` (`curvyo.embroidery/madeira-polyneon`); it is
   stored in thread links and project copies, so it never changes: renaming one is a format change for the
   extension, as a parameter key is (0034 §5).
3. **Rules** (the store rules of ADR 1v1w at the provided limits): 1 to 1024 entries, names and codes in
   range, no two entries equal in RGBA, maker and code. A test in `curvyo-ui-core` runs every compiled-in
   extension's palettes through them, so a bad chart fails CI, never a start.
4. **Listing** (`curvyo-ui-core/src/extensions.rs`): `provided_palettes(settings)` returns the palettes of
   enabled extensions in list order, each with its extension's name for the lock tooltip ("Provided by
   Embroidery", criterion 73). Read-only: no edit returns a host write for them. Copy palette, Export,
   apply and Add to my palettes work (criterion 74; Copy keeps the first 512, ADR 1v1w decision 2). Not in
   the library, not synced, not counted toward the 100 (ADR 09q8 decision 2). A disabled extension's
   palettes leave the chooser; links and project copies stay (criterion 75).
5. **Licence** (Frage f6mp A, criterion 76). A maker's chart enters an extension crate only with its
   licence checked for compiled-in distribution **and** for copies in project files and exports (ADR
   pbzb), recorded in `NOTICE.md` and the PR, as the JEF and PEC charts of `thread_charts.rs` are. This
   story ships none; the contract is tested with a palette defined in a test-only extension.

## Consequences

- One method more on the trait; the five other implementors change nothing.
- The front end learns the provided palettes from the session, as it learns user palettes; the
  manifest stays the size it is.
- When the wasm plugin route of ADR 0005 comes, a provided palette becomes data in its manifest file;
  the types here are what that format mirrors.
