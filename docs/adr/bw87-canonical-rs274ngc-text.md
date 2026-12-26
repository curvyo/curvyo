# ADR bw87: Canonical RS274/NGC text, its grammar and its goldens

**Status:** Proposed (architect, 2026-12-23). The customer has already decided two things: input
blocks with declared extensions (Frage j9h1 A), and canonical text as the one job format on the wire
for G-code machines (Frage mhd0 B, 2026-12-17). The grammar below is **(Proposal)**. Once the first
Curvyo release that takes it has shipped, it is a published interface, so later changes follow
decision 6. Spec [`bkdk`](../../specs/bkdk-canonical-machine-interface/specification.md) ("The
canonical form", "Numbers", "The subset", E1 to E5). Feature notes C2 and C11 are in its `adrs.md`.
The code lives in `machine-formats-core::gcode` (ADR g155).

## Context

The spec lists the words, but it leaves five things open that a third party needs before writing a
file:
- the lexical rules;
- what one block is;
- how blocks are numbered on the wire;
- where the once-per-program words may stand;
- exactly which words are refused.

The spike parsed the program of every golden job back to the same program, but it used its own
ad-hoc rules.

Options for numbering the blocks on the wire:
- **A. A block is named by the canonical line its instruction starts on (chosen).**
  - A foreign program knows its own lines, and refusals already say "Line n".
  - The app gets the same number from its writer, because the writer is deterministic.
- B. A 0-based instruction index. Lost: a foreign program would first have to count the way our
  parser counts. Comments, blank lines and raster lines make that count differ from its lines.

## Decision

1. **Lexical rules.**
   - Bytes: printable ASCII and LF. CR LF is read as LF.
   - Lines: at most 255 bytes, as in LinuxCNC.
   - A word is a letter followed by a number. Lower-case letters and missing spaces are read;
     the writer writes upper case with one space between words.
   - Number: `[+-]digits[.digits]`, with no exponent.
   - Comments: a `( ... )` comment is kept, and nested parentheses are refused. A `;` comment is
     read and dropped.
   - Also read and dropped: `N` words, and a `%` line at the start or the end.
   - Refused: `/` (block delete).
2. **E1 comes first.** The first line that is not blank and not `%` must be
   `(curvyo canonical <v> <laser|spindle>)`.
   - If it is missing: "Line 1: the job mode is missing".
   - A `<v>` above the reader's: "Line 1: canonical <v> needs a newer connector", or "... a newer
     Curvyo" in the app.
   - The mode is a field of `Program`. It is never inferred from the words.
3. **Blocks.**
   - One instruction is one line, except a raster line (E5): its marker and its N stretch lines are
     one instruction.
   - A block is named by the line number its instruction starts on, counted from 1 over the whole
     text, E1 included. The writer returns this number for every instruction (`Program::line_of`).
   - A comment-only line is a `Comment` instruction, so its line names a block too.
4. **The words.** Anything not listed below is refused with "Line n: <word> is not taken in a
   canonical job".
   - **Motion:** `G0` and `G1` with X, Y and Z, and `G2` and `G3` with X Y, optional Z, and I J.
     `G17` only, with I and J relative (`G91.1`).
     - `F` and, in laser mode, `S` are modal and written only when they change.
     - Every motion block carries its motion word.
   - **Dwell:** `G4 P<seconds>`.
   - **Drilling:** `G98 G81 X Y Z R [F]` and `G98 G83 X Y Z R Q [F]`.
     - The holes that follow carry X Y only.
     - The next `G0` or `G1` ends the cycle. A `G80` is read and dropped.
     - `G98` returns to the Z the tool stood at before the first hole, or to R if that is higher.
   - **Spindle and laser:** `M3`, `M4` and `M5`. In spindle mode, `M3`/`M4` take `S` in rpm. In
     laser mode, `M3 S0`/`M4 S0` arm the laser (E2).
   - **Coolant:** `M7`, `M8` and `M9`. In laser mode `M7` is refused.
   - **Tool change:** `T<n> M6` with n from 1 to 9999 (E4).
   - **Outputs:** `M62` to `M65 P<n>`, and `M67`/`M68 E<n> Q<value>` (E3). They are parsed in
     slice 1. Translation refuses "Line n: output <n> is not mapped on this machine" until slice 2
     brings the map.
   - **Pause and end:** `M0`. `M2` and `M30` both read as End, and the writer writes `M2`. After
     the End only comments and blank lines may follow.
   - **Add-on marker:** `(curvyo addon <id> <value>)`, today's marker (ADR gy9m), read in both
     modes.
   - **Once per program:** `G21`, `G90` or `G91`, `G17`, `G94`, `G91.1` and `G54`. They may stand
     only before the first motion block. A later one is refused with "Line n: <word> after the
     first move is not taken in a canonical job".
     - The canonical preamble is `G21 G90 G17 G94`.
     - A `G54` is a field of `Program` and is written into the dialect text.
   - **Read and dropped, with a warning naming line and word:** `G40`, `G43 [H]`, `G49`,
     `G64 [P]` and `G80`.
   - **Refused by name**, so the refusal is clear:
     - `G38.2` and `G10 L20`: they belong to the change strategy;
     - `G20`, `G55` to `G59`, `G53`, `G92`, `G28`, `G30`, `G18`, `G19`, `G93`, `M1`, `M66`;
     - `$` lines, O-words, `#` parameters, `[` expressions, and `M100` to `M199`.
   - **Unknown extensions:** any `(curvyo ...)` comment other than the E1 line, `(curvyo raster N)`
     and `(curvyo addon <id> <value>)` is refused with "Line n: (curvyo ...) is not a canonical
     extension" (R1).
5. **Numbers.**
   - Lengths are whole micrometres in `Program`. The writer writes millimetres with at most three
     decimals, no trailing zeros, no `+` and no `-0`, and keeps the leading `0` (`0.5`).
   - Feeds are on the same 0.001 grid. Laser `S` is whole per mille. A dwell is seconds with at most
     three decimals.
   - A foreign value off the grid is rounded half away from zero to the grid once, on the way in:
     `1.0004` becomes `1` and `1.0005` becomes `1.001`.
   - A written program parses back equal with no tolerance.
6. **E5, the raster line.** `(curvyo raster <N>)`, N ≥ 1, is followed by exactly N lines
   `G1 X Y S`, and only the first may carry `F`.
   - Every stretch end lies within 1 µm of the straight line from the head's position to the last
     end, and the distance along that line grows at every stretch.
   - Refusals, at the marker's line:
     - "the raster line is not straight";
     - "the raster line goes back";
     - "the raster line has <k> blocks, the marker says <N>";
     - "<word> in a raster line".
7. **Versions.** The `<v>` of E1 is 1. It rises when an instruction, an extension or a meaning is
   added. A reader reads every version up to its own. Meanings are never changed in place.
8. **Goldens.** In `machine-formats-core/tests/fixtures/` (they move with the crate):
   - `canonical/<case>.ngc`, with one output per dialect key, `<case>.<key>.<ext>`, and a line map
     `<case>.<key>.map` (one line per output line: the block line, or `-`). Where the `S` maximum
     matters, the output name carries it: `<case>.<key>.s<max>.<ext>`.
   - The cases named by the spec: `all_words` (S1-C10), `hello_mill`, the only copy in slice 1
     (S1-C18), `raster_line` with `s255` and `s1000` (S1-C15), `raster_grey_m4` and its twin
     `raster_grey_m3` (S1-C16), `raster_unmarked` (S1-C17).
   - `refuse/<case>.ngc` with `refuse/<case>.txt`: the expected first refusal, one case per row of
     decision 9.

   The round trip of S1-C6 needs the generators, so it is a test of `curvyo-cnc-core` and
   `curvyo-laser-core` over their own fixtures. It keeps no copy of the canonical text and stays in
   Curvyo after the cut. Curvyo also keeps its end-to-end fixtures (ADR g155, decision 8).
9. **Refusals.** A parse refusal is `JobRejected { reason: NotCanonical, detail { line, word,
   text } }` (ADR 3vpj). The text below is `detail.text`, and the app shows the same words. "n" is
   the 1-based line, and the first refusal in the file wins.

   | Case | Text |
   |---|---|
   | no E1 line first, an E1 line with an unknown mode or a bad version | "Line 1: the job mode is missing" (always line 1, also after blank or `%` lines; the mode is never guessed) |
   | `(curvyo canonical ...)` again after the first line | "Line n: (curvyo canonical 1 laser) is given twice" |
   | E1 version above the reader's | "Line 1: canonical 2 needs a newer connector" (app: "... a newer Curvyo") |
   | a line over 255 bytes | "Line n: the line is longer than 255 bytes" |
   | a comment inside a comment | "Line n: a comment inside a comment is not taken" |
   | `/` at the start of a line | "Line n: / (block delete) is not taken in a canonical job" |
   | a number with an exponent or a missing digit | "Line n: 1e3 is not a number" |
   | a letter with no number | "Line n: X has no number" |
   | a comment that is not closed | "Line n: a comment is not closed" |
   | a word not in decision 4, or refused by name | "Line n: G20 is not taken in a canonical job" |
   | `M7` in a laser job; `G81` or `G83`, `T<n> M6` in a laser job | "Line n: M7 is not taken in a laser job" |
   | two `M` words on one line | "Line n: one M word per line" |
   | a second `G0` to `G3` word on one line | "Line n: G1 is a second motion on this line" |
   | `X`, `Y` or `Z` without a motion word (and no cycle active) | "Line n: X1 needs G0, G1, G2 or G3 on the same line" |
   | `S` on a spindle `G1` | "Line n: S500 needs M3 or M4 on the same line" |
   | `G98` without `G81` or `G83` | "Line n: G98 needs G81 or G83 on the same line" |
   | `M3` or `M4` without an `S` in a spindle job | "Line n: M3 needs S" |
   | `M6` without `T` | "Line n: M6 needs T" |
   | `T` outside 1 to 9999 | "Line n: T10000 is outside 1 to 9999" |
   | a laser `S` above 1000 per mille, on a `G1` or in a raster line | "Line n: S1001 is outside 0 to 1000" |
   | `G81` or `G83` with `R` at or below `Z` | "Line n: G81 needs R above Z" |
   | a once-per-program word given twice | "Line n: G21 is given twice" |
   | a once-per-program word after the first move | "Line n: G91 after the first move is not taken in a canonical job" |
   | `T` without `M6` on its line | "Line n: T2 needs M6 on the same line" |
   | `G81` or `G83` without `R`, `G83` without `Q` | "Line n: G83 needs R"; "Line n: G83 needs Q" |
   | `G2` or `G3` without `I` or `J` | "Line n: G2 needs I and J" |
   | a block after `M2` or `M30` | "Line n: G1 after the program end is not taken" |
   | `(curvyo raster 0)` | "Line n: the raster line needs at least 1 block" |
   | an unknown `(curvyo ...)` comment | "Line n: (curvyo foo) is not a canonical extension" |
   | E5 rules (decision 6) | "Line n: the raster line is not straight", "... goes back", "... has 5 blocks, the marker says 6", "... F in a raster line" |

   Refusals of the translation to a dialect (not of the parse), worded `Line n: <what> cannot be
   translated yet` for what a writer cannot say yet, with these exceptions:
   "Line n: F60000 is outside 1 to 50000 mm/min", "Line n: R8 above the safe height cannot be
   translated yet", "Line n: output 3 is not mapped on this machine", "Line n: add-on air is not
   mapped on this machine". More words of the translation, all of the "cannot be translated yet"
   form (2026-12-24, architect's review of step 4):
   - "Line n: G81 below the safe height", "... R8 above the safe height" (a hole needs the head at
     or above the safe height, and `R` not above it), "... a drill cycle before the first Z move".
   - "Line n: a tool change below the safe height", "... a program without a G0 Z lift", "... a
     first G0 Z at or below Z0" (the safe height is the Z of the first `G0 Z`, above Z0).
   - "Line n: M4 right after a tool change" and the same for `M0`, `M3`, `M5`, `G4`, "M7, M8 or M9":
     the writer puts a word before the next move, so after a change it would land before it.
     "Line n: M0 before the spindle start" likewise, for each of those words.
   - "Line n: an arc whose end is not on its circle": the end radius differs from the start radius
     by more than 5 micrometres (the tolerance of two points rounded to micrometres).
   - A mismatch of the caller's, not of the file, has no line: "the dialect mill-foo is not known
     here" and "laser-grbl is not a dialect for a spindle job". The connector answers a key it does
     not know with "This machine needs a newer connector" (C18) and checks the key against the job's
     mode first; these two are for a direct caller of `write_dialect`.
   - Expanded `G83` pecks (a dialect without canned cycles) are multiples of `Q` below Z 0, not
     below the retract plane `R`: the generator's own pecks, so a foreign hole with `R` other than
     0 pecks at other depths than a controller's own `G83` does (known difference, not a refusal).
   Slice 1 sends the air pump's flow as `(curvyo addon air <percent>)`,
   whatever the machine's drive (Proposal; the outputs map it in slice 2).

   A byte outside printable ASCII and LF is not a parse refusal: intake answers `NotAscii` before
   parsing, as today (`assembly.rs`: CR LF is taken, a lone CR is `NotAscii`). CR LF is read as LF.

## Consequences

- After the cut (its own `chore/` PR, ADR g155 decision 6) the `canonical/` and `refuse/` goldens
  live in `curvyo/machine-formats`. The tests of S1-C6 and S1-C19 stay in the family crates, and
  the connector's test of S1-C23 gets its own copy of `hello_mill.ngc` and its two
  goldens in that PR.
- A third party can write a file from this ADR and the spec's E1 to E5 alone. The protocol spec of
  ADR e7py quotes this grammar when it is published.
- The parser is strict on purpose. Refusing a word costs a maker one edit; dropping one silently
  could damage a machine.
- `G53`, `G28` and `G30` are refused in programs. A machine move in machine coordinates is written
  only by the change strategy, from the machine config.

## Note, 2026-12-26: canonical 2, extensions E6 to E8 (Frage r4q1; ADR x7wr decision 10)

Frage r4q1 was answered "no fallback, extensions" (customer, 2026-12-26). Three job data that a moved machine's job
carried only in dialect text get an extension each. Where each datum lives, and why it is the job's and not the
config's, is ADR x7wr decisions 9 to 11. Everything here is **(Proposal)**.

- **Version.** The `<v>` of E1 becomes 2 for these three extensions (decision 7). No meaning of version 1 changes.
  - The writer writes the lowest version that holds the program: `canonical 1` unless one of E6 to E8 is in it, so every
    existing golden keeps its bytes.
  - `VERSION` is 2, and the connector's `CANONICAL_VERSIONS` is `[1, 2]`.
  - A reader of version 1 refuses a version-2 file with decision 2's words, by name, and drops nothing.
  - An E6 to E8 line in a `canonical 1` file is refused, so version 1 stays as published.
- **Form.** Each extension stands alone on a comment-only line, as E5 and the add-on marker do. Numbers follow decision
  5: mm with at most three decimals, rounded once to the micrometre grid on the way in.
- **Place of E7 and E8.** The writer puts them after the header comments, directly before the first word line, because
  an extension line ends the header: the title (`program.header`) and a laser job's notes stay what they are today. A
  comment a foreign file puts after them is a body comment.
- **E6 `(curvyo change_safe_z <z>)`**, spindle jobs only. It is the changer's safe Z, in machine Z, for the change of
  the `T<n> M6` on the next line that is not blank. That `T<n> M6` is not the program's first.
  - The extension's line names no block. The change keeps its `T<n> M6` line, so 3vpj's `changes`, the line map and
    the guide do not change.
  - The changer is raised for that change as ADR x7wr decision 10 says: the safe Z becomes z and the probe's travel
    grows by as much.
  - Typed: `Instruction::ToolChange { tool: ToolNo, safe_z: Option<Length> }`.
- **E7 `(curvyo stock_centre <x> <y>)`**, spindle jobs only, once, before the first motion block. It gives the centre
  of the stock top in work X and Y. Typed: `Program.stock_centre: Option<[Length; 2]>`.
- **E8 `(curvyo home)`**, laser jobs only, once, before the first motion block. It means the controller's homing cycle
  first. It is not `G28`, which stays refused. Typed: `Program.home_first: bool`.
- **Parse refusals** (`NotCanonical`, decision 9's form):

  | Case | Text |
  |---|---|
  | E6, E7 or E8 in a `canonical 1` file | "Line n: (curvyo home) needs canonical 2" |
  | E6 or E7 in a laser job, E8 in a spindle job | "Line n: (curvyo home) is not taken in a spindle job" |
  | E7 or E8 given twice | "Line n: (curvyo home) is given twice" |
  | E7 or E8 after the first motion block | "Line n: (curvyo home) after the first move is not taken in a canonical job" |
  | E6 whose next line that is not blank holds no `T<n> M6` | "Line n: (curvyo change_safe_z) needs T<n> M6 on the next line" |
  | E6 before the program's first `T<n> M6` | "Line n: (curvyo change_safe_z) before the first tool is not taken" |
  | E6 or E7 with a missing or extra number, or a number that is not one; E8 with a number | "Line n: (curvyo home 1) is not a canonical extension" (R1) |

  The translation's refusals of E6 and E7 against the config are in ADR x7wr decision 10 and the feature's C18.
- **Goldens** (decision 8). Each is equal to the dialect golden of the same job that the app writes today:
  - `canonical/change_raised.ngc`: two changes, the second raised, a changer with written moves, on `mill-grbl` (the
    virtual GRBL's key);
  - `canonical/stock_centre.ngc`: scenario D without a stored touch point, two tools;
  - `canonical/laser_home.ngc`, on `laser-grbl`;
  - one `refuse/` golden per row of the table above.
