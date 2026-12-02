# ADR 0099: Font licences: which fonts Curvyo ships, and which a maker can add

**Status:** Proposed 2026-12-01 (architect), `needs-customer` (licence; Frage 506 EMB-FONT-LICENCE,
default A). It fills the gap in [ADR 0006](0006-license.md) §5 ("a font's own licence governs
redistribution") with a rule, and amends [ADR 0020](0020-text-nodes-text-engine-and-font-sources.md)
§4 (the shipped fonts' licences) by this note. The number comes from the machine families' range
(index: "per-family ADRs follow from 0099"). Asked by `specs/0160-embroidery` slice 14 (criterion
161; Fragen 422 C, 505).

## Context

- **ADR 0006 §5:** fonts are data with their own licence, recorded next to them. It does not say
  which licences Curvyo may ship.
- **Two lists exist today and disagree:**
  - `curvyo-text-core/tests/included_fonts.rs` (ADR 0020 §4) allows `OFL-1.1`, `Apache-2.0` and the
    Hershey notice (customer, Frage 18).
  - `curvyo-library-core/src/catalogue.rs::font_licence_is_known` (spec `0138`, the fonts of online
    templates) allows `OFL-1.1`, `OFL-1.1-RFN`, `Apache-2.0`, `MIT`, `CC0-1.0`, `Unlicense` and
    `Ubuntu-font-1.0`.
- **Slice 14 of `0160`** ships a starter set of Ink/Stitch fonts and lets a maker add Ink/Stitch
  font folders.
- **The Ink/Stitch fonts:** at Ink/Stitch `42e771e9` they are the submodule
  `inkstitch/embroidery-fonts` at `084eac03`, 140 folders. Their `font.json` field `font_license`
  reads:

  | Licence | Folders |
  |---|---|
  | SIL OFL 1.1 | 101 |
  | CC-BY-SA 4.0 | 25 |
  | CC-BY-NC-SA 4.0 | 8 |
  | public domain | 3 |
  | CC-BY-SA 2.5 (Hershey-based) | 2 |
  | CC-BY-ND 4.0 | 1 |

  One folder has no `LICENSE`.
- **Two layers:** many `LICENSE` files name a second layer, the licence of the underlying font the
  embroidery font was made from. Some of those are freeware "free for personal and commercial
  use", or a permission mailed to the Ink/Stitch team only. A first pass over both layers leaves
  about 108 folders clean, 265 MB of SVG.
- **The customer's answers:** Curvyo stays AGPL-3.0-or-later, commercial use included (Frage
  430 A). A maker's TrueType fonts are never refused for their licence; only embedding into a
  document follows `fsType` (ADR 0047 §7).

## Options considered

| Option | Shipped (starter set, bundled fonts) | Added by the maker | Starter set |
|---|---|---|---|
| **A. One accept list for both (criterion 161 as written)** | the list below, both layers | the same list; anything else refused with "This font's licence does not allow it in Curvyo." | about 108 |
| **B. Accept list for shipping; the maker adds freely** | the list below, both layers | any folder with a licence file, kept and shown with the font, as TrueType fonts are | about 108 |
| C. Permissive only (no share-alike, no GPL) | OFL, Apache, MIT, CC0, public domain | as A | about 97 |
| D. OFL only | OFL-1.1 | as A | about 94 |

**The accept list (A and B).** A font passes only when its own licence and, where its licence file
names one, its underlying font's licence are both on the list:
- **Permissive:** `OFL-1.1` (with or without RFN), `Apache-2.0`, `MIT`, `BSD-2-Clause`,
  `BSD-3-Clause`, `Zlib`, `Ubuntu-font-1.0`, `Bitstream-Vera`.
- **Public domain:** `CC0-1.0`, `Unlicense`, an explicit public domain dedication
  (`LicenseRef-public-domain`), and the Hershey notice (`LicenseRef-Hershey`).
- **Credit required:** `CC-BY-3.0` and `CC-BY-4.0`.
- **Share-alike:** `CC-BY-SA-2.5`, `CC-BY-SA-3.0`, `CC-BY-SA-4.0`, `GPL-2.0-or-later`,
  `GPL-3.0-only` and `GPL-3.0-or-later`, with or without the font exception.

**Always out:**
- **Non-commercial (NC) and personal-use-only licences:** Frage 430 A includes commercial use.
- **No-derivatives (ND):** the app scales, re-routes and converts glyphs.
- **Freeware notes without an explicit right to modify and redistribute.**
- **Permissions granted to another project only,** such as "you may use it in Ink/Stitch": they
  do not reach Curvyo.
- **A folder with no licence, or a licence not on the list.**

**Why the others lose.**
- **C and D** drop the CC-BY-SA fonts. Those are much of Ink/Stitch's own digitising, and they
  cost Curvyo nothing: the font data stays under its own licence (ADR 0006 §5, aggregation, not a
  derivative of the app), and the credit lives in the Licences view.
- **A against B:**
  - A refuses fonts a maker already uses with Ink/Stitch at home (NC alphabets are common). That
    is a refusal for something Curvyo does not redistribute: a maker's library syncs only to the
    maker's own devices, and E14 never puts a stitch font into a project.
  - B treats Ink/Stitch fonts as TrueType fonts are treated today.
  - A is the criterion as written and the cautious default.

## Decision (recommendation B, default A while Frage 506 is open)

1. **One list, in one place.** `curvyo-library-core/src/font_licence.rs` (new, pure) holds the
   accept list above, each entry with two flags: `credit` (CC-BY variants) and `share_alike`
   (CC-BY-SA, GPL).
   - It replaces both existing lists.
   - A third flag, `template`, marks exactly today's seven template ids (`OFL-1.1`,
     `OFL-1.1-RFN`, `Apache-2.0`, `MIT`, `CC0-1.0`, `Unlicense`, `Ubuntu-font-1.0`).
     `catalogue.rs` uses only those, so `0138`'s behaviour does not change; a wider template list
     is that spec's decision.
   - `included_fonts.rs` and the starter set use the whole list.
2. **Shipped fonts** keep ADR 0020 §4's record: each `font.toml` names the font's SPDX id and,
   where its licence names one, the underlying font's id. The test fails on any id not on the list.
   - **Unmodified:** fonts are shipped exactly as the source has them.
   - **Reserved Font Names:** an OFL font that Ink/Stitch modified ships under the name upstream
     gave it. The plan's per-font table records each OFL folder's Reserved Font Name, if any, and
     excludes a folder whose upstream name uses one.
   - **Relicensed OFL:** an OFL-based font that upstream relabels CC-BY-SA is excluded.
3. **The starter set** is every folder of `embroidery-fonts` `084eac03` that passes rule 2. The
   plan's first E14 task writes the per-font table (folder, both licences, reason if excluded), and
   the Licences view lists every shipped font.
4. **Added fonts** follow Frage 506:
   - **A:** the list, with criterion 161's refusal message.
   - **B:** any folder with a licence file is kept with that file and shown in the font library.
   - Under either, `font.json`'s `font_license` is read through an alias table for upstream's
     spellings ("SCC-BY-SA 4.0", "Mublic Domain"), and a missing licence file is refused.
5. **Projects:** no stitch font data goes into a project in E14 (`specs/0160-embroidery/adrs.md`
   EM56). A later embedding of fonts into shared projects applies this list, as ADR 0047 §7
   applies `fsType`.

This is a decision about project intent, not legal advice (as ADR 0006).

## Consequences

- The starter set is about 108 fonts, 265 MB of SVG before compression. It is reported in
  `docs/technical-debt.md`, not capped (the customer's rule on sizes).
- **Share-alike fonts** (CC-BY-SA, GPL) stay under their licence inside the AGPL app. Copying the
  font passes that licence on. The Licences view credits each one.
- **Designs:** whether a sewn design made with such a font carries the font's terms is the
  maker's concern. The font library shows the licence.
- **Ten folders lose:** the eight NC fonts, the ND font and the folder without a licence. A permission
  granted to Ink/Stitch alone excludes several more until their authors grant it to everyone.
- With B, a maker's own fonts behave the same for TrueType and Ink/Stitch.

## Note 2026-12-02 (architect)

Decision 1 in the build (`specs/0160-embroidery/adrs.md` EM61):
- **The font list only.** `font_licence.rs` replaces `catalogue.rs::font_licence_is_known` and
  the set in `included_fonts.rs`. `catalogue.rs::needs_credit` stays: it covers template licences,
  not fonts.
- **The alias table** for `font.json` spellings lives in `font_licence.rs` as well, not in
  text-core.
- **Decision 4 A, added fonts:** the check reads `font.json`'s licence and requires a `LICENSE`
  file. The underlying font's licence, named only in that file's prose, is checked for shipped
  fonts (per-font table, rule 2), not machine-read at Add.
