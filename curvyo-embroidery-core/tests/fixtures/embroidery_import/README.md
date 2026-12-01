# Third-party embroidery files (`specs/0160-embroidery` criterion 141)

Files Curvyo did not write, for the readers of `src/read/`. Each was written by **pyembroidery**
(https://github.com/EmbroidePy/pyembroidery, commit `c16d1b46390a1632ee36ff98eb8b3ec01934a8e9`,
MIT, Copyright (c) 2018 the pyembroidery authors) from its own test patterns in
`test/pattern_for_tests.py`, so their licence is MIT.

| File | Pattern | Writer settings |
|---|---|---|
| `pyembroidery_shift.{dst,jef,exp,pes,vp3,xxx,u01}` | `get_shift_pattern()` | defaults; PES `pes version` 6 |
| `pyembroidery_fractal.{dst,pes}` | `get_fractal_pattern()` | defaults; PES `pes version` 6 |

The counts the test expects (`tests/import_goldens.rs`, `THIRD_PARTY`) are what pyembroidery reads
back from each file at the same commit. Regenerate with the script below, run with `python3 -I`
and the pyembroidery checkout and this folder as its arguments:

```python
"""Writes pyembroidery's test pattern `get_shift_pattern` in each format and prints the counts
pyembroidery reads back from each file (Curvyo criterion 141)."""
import os, sys
root = sys.argv[1]
out = sys.argv[2]
sys.path.insert(0, root)
sys.path.insert(0, os.path.join(root, "test"))
import pyembroidery
from pyembroidery import *
from pattern_for_tests import get_shift_pattern, get_fractal_pattern

os.makedirs(out, exist_ok=True)
formats = ["dst", "jef", "exp", "pes", "vp3", "xxx", "u01"]
for ext in formats:
    name = "pyembroidery_shift." + ext
    path = os.path.join(out, name)
    settings = {"pes version": 6} if ext == "pes" else {}
    pyembroidery.write(get_shift_pattern(), path, settings)
for ext in ["dst", "pes"]:
    name = "pyembroidery_fractal." + ext
    pyembroidery.write(get_fractal_pattern(), os.path.join(out, name), {"pes version": 6} if ext == "pes" else {})

for name in sorted(os.listdir(out)):
    if not name.startswith("pyembroidery_"):
        continue
    p = pyembroidery.read(os.path.join(out, name))
    stitched = False
    counts = {"stitch": 0, "jump": 0, "trim": 0, "colour": 0}
    xs, ys = [], []
    for x, y, c in p.stitches:
        c &= COMMAND_MASK
        if c in (STITCH, SEQUIN_EJECT):
            counts["stitch"] += 1
            stitched = True
            xs.append(x); ys.append(-y)
        elif c == JUMP:
            counts["jump"] += 1
        elif c == TRIM:
            counts["trim"] += 1
        elif c == COLOR_CHANGE or (c in (NEEDLE_SET, STOP) and stitched and name.endswith(".u01")):
            counts["colour"] += 1
    print('    ("%s", %d, %d, %d, %d, [%.1f, %.1f, %.1f, %.1f]),' % (
        name, counts["stitch"], counts["jump"], counts["trim"], counts["colour"],
        min(xs), max(xs), min(ys), max(ys)))
```
