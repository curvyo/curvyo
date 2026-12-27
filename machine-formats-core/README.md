# machine-formats-core

The machine writers of Curvyo: a typed job in, the file or text of one machine's format out. Pure Rust, no filesystem, network,
clock or Curvyo dependency, builds for `wasm32-unknown-unknown` (ADR g155). It is a workspace member of the Curvyo repository
for now; a later `chore/` PR cuts it to `curvyo/machine-formats` under `MIT OR Apache-2.0` (see `docs/technical-debt.md`,
"Before the cut"). The licence field still reads the workspace's until then.

| Module | Holds | Job type |
|---|---|---|
| `gcode` | CNC G-code dialects and canonical RS274/NGC text, its translation per controller | `Program` |
| `laser` | laser G-code, dialect rows (GRBL, Smoothie, FluidNC, Marlin) | `LaserProgram` |
| `plotter` | HPGL, GP-GL, CutcutGo G-code, DXF R12 and Design Space SVG | `PlotterJob`, `PlotterMachine` |
| `embroidery` | DST, JEF, EXP, PES, VP3, XXX and U01, writers and readers, thread charts | `StitchJob` |

Generators (the toolpath, knife path and stitch planner) stay in the Curvyo crates and end in these job types.

**Not built:** Ruida, Epilog and xTool writers. No code exists; they are slices H to J of
`specs/1n95-open-machine-connector`, with their own criteria.

Goldens are in `tests/fixtures/`; the pyembroidery notices are in `NOTICE.md`.
