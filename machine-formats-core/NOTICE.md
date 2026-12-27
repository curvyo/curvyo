# Notice: machine-formats-core (embroidery)

The `embroidery` module is Curvyo's own code under Curvyo's licence (AGPL-3.0-or-later), with functions and tables transliterated
from **pyembroidery** (https://github.com/EmbroidePy/pyembroidery), pinned at commit
`c16d1b46390a1632ee36ff98eb8b3ec01934a8e9`, read on 2026-11-27 (DST) and 2026-12-01 (JEF, EXP,
PES, VP3, XXX, U01, the readers). The stitch list is Y up from the work-area centre, so pyembroidery's Y flip moves to the
formats that count Y down (PEC, PES).

- `src/embroidery/formats/dst/write.rs`: `encode_step` and the trim sequence from `pyembroidery/DstWriter.py`
  (`encode_record`, `write`); changed: the stitch list is Y up, so the Y flip is left out, and a
  step past 121 tenths is an error instead of an exception.
- `src/embroidery/formats/exp/write.rs`: `write_exp` from `pyembroidery/ExpWriter.py` (`write`); changed: Y up,
  unflipped.
- `src/embroidery/formats/jef/write.rs`: `write_jef` from `pyembroidery/JefWriter.py` (`write`,
  `write_hoop_edge_distance`); changed: a fixed date, trims always written (its `trims` setting),
  the extents per side from the work-area centre, colours by CIELAB instead of its non-repeat
  palette.
- `src/embroidery/formats/jef/hoops.rs`: the hoop table from `pyembroidery/JefWriter.py` (`HOOP_*`,
  `get_jef_hoop_size`); changed: the smallest hoop that holds the design.
- `src/embroidery/formats/pes/pec_write.rs`: `write_pec` from `pyembroidery/PecWriter.py` (`write_pec_header`,
  `write_pec_block`, `write_value`, `pec_encode`); changed: the label cut to 16 characters, the
  needle points' bounds, the trim code on the first jump after a trim only.
- `src/embroidery/formats/pes/pec_thumbnail.rs`: the icons from `pyembroidery/PecGraphics.py` (`blank`, `draw_scaled`,
  `graphic_mark_bit`) and `pyembroidery/PecWriter.py` (`write_pec_graphics`).
- `src/embroidery/formats/pes/write.rs`: `write_pes` from `pyembroidery/PesWriter.py` (`write_version_1`,
  `write_pes_blocks`, `write_pes_sewsegheader`, `get_as_segments_blocks`,
  `write_pes_embsewseg_segments`) and `pyembroidery/EmbPattern.py` (`get_as_command_blocks`).
- `src/embroidery/formats/vp3/write.rs`: `write_vp3` from `pyembroidery/Vp3Writer.py` (`write`, `write_file`,
  `write_design_block`, `write_vp3_colorblock`, `vp3_write_thread`, `write_stitches_block`,
  `get_as_colorblocks`); changed: the producer text passed by the caller, the thread name the operation's
  name in printable ASCII, the needle points' bounds.
- `src/embroidery/formats/xxx/write.rs`: `write_xxx` from `pyembroidery/XxxWriter.py` (`write`,
  `write_xxx_header_b`, `write_xxx_stitches`, `write_xxx_colors`); changed: Y up, unflipped, the
  needle points' bounds.
- `src/embroidery/formats/u01/write.rs`: `write_u01` from `pyembroidery/U01Writer.py` (`write`) and the needle
  numbering of `pyembroidery/EmbEncoder.py` (`build_thread_change_sequence`); changed: the needle
  points' bounds.
- `src/embroidery/thread_charts.rs`: the Janome and PEC thread charts from `pyembroidery/EmbThreadJef.py` and
  `pyembroidery/EmbThreadPec.py`.
- `src/embroidery/formats/dst/read.rs`: `decode` and the record classes from `pyembroidery/DstReader.py`
  (`decode_dx`, `decode_dy`, `dst_read_stitches`); changed: Y up, unflipped, a sequin mode record
  read as a jump and a sequin eject as a needle point.
- `src/embroidery/read/mod.rs`: `interpolate_trims` from `pyembroidery/EmbPattern.py`; changed: an inserted
  trim stands at the last needle point.
- `src/embroidery/formats/jef/read.rs`: from `pyembroidery/JefReader.py` (`read`, `read_jef_stitches`); changed: three
  zero jumps read as a trim before its 3 mm trim interpolation, an index 0 sewn on as a colour
  change.
- `src/embroidery/formats/exp/read.rs`: from `pyembroidery/ExpReader.py` (`read_exp_stitches`).
- `src/embroidery/formats/pes/read.rs`: from `pyembroidery/PesReader.py` (`read`, `read_pes_header_version_*`,
  `read_pes_thread`).
- `src/embroidery/formats/pes/pec_read.rs`: from `pyembroidery/PecReader.py` (`read_pec`, `map_pec_colors`,
  `read_pec_stitches`) and `pyembroidery/EmbPattern.py` (`interpolate_duplicate_color_as_stop`);
  changed: a stop with a repeated thread sewn on.
- `src/embroidery/formats/vp3/read.rs`: from `pyembroidery/Vp3Reader.py` (`read`, `vp3_read_colorblock`,
  `vp3_read_thread`); changed: a block's start rounded to whole tenths.
- `src/embroidery/formats/xxx/read.rs`: from `pyembroidery/XxxReader.py` (`read`).
- `src/embroidery/formats/u01/read.rs`: from `pyembroidery/U01Reader.py` (`read_u01_stitches`); changed: a needle set
  or stop after the first needle point read as a colour change.
  Every reader counts Y up and checks every read: a damaged file gives what came before the
  damage.

pyembroidery's licence:

```text
MIT License

Copyright (c) 2018

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
