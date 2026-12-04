//! The outline font's mapping and layout tables (`specs/0160-embroidery` `adrs.md` EM64):
//! `cmap` (format 4, plus 12 above the BMP), pair kerning in `GPOS` and ligatures in
//! `GSUB liga`, both for the default script and Latin.

use write_fonts::tables::cmap::Cmap;
use write_fonts::tables::gpos::{
    Gpos, PairPos, PairSet, PairValueRecord, PositionLookup, ValueRecord,
};
use write_fonts::tables::gsub::{
    Gsub, Ligature, LigatureSet, LigatureSubstFormat1, SubstitutionLookup,
};
use write_fonts::tables::layout::{
    CoverageTable, Feature, FeatureList, FeatureRecord, LangSys, Lookup, LookupFlag, LookupList,
    Script, ScriptList, ScriptRecord,
};
use write_fonts::types::{GlyphId, GlyphId16, Tag};

use crate::ttf::TtfError;

/// The `cmap` of `mappings`.
///
/// # Errors
/// [`TtfError`] when a character maps to two glyphs.
pub fn cmap(mappings: &[(char, u16)]) -> Result<Cmap, TtfError> {
    Cmap::from_mappings(
        mappings
            .iter()
            .map(|&(c, g)| (c, GlyphId::new(u32::from(g)))),
    )
    .map_err(|e| TtfError::Write(e.to_string()))
}

/// One feature `tag` over lookup 0 for `DFLT` and `latn`.
fn one_feature(tag: [u8; 4]) -> (ScriptList, FeatureList) {
    let script = || Script::new(Some(LangSys::new(vec![0])), Vec::new());
    let scripts = ScriptList::new(vec![
        ScriptRecord::new(Tag::new(b"DFLT"), script()),
        ScriptRecord::new(Tag::new(b"latn"), script()),
    ]);
    let features = FeatureList::new(vec![FeatureRecord::new(
        Tag::new(&tag),
        Feature::new(None, vec![0]),
    )]);
    (scripts, features)
}

/// `GPOS` with one pair kerning lookup (format 1); `None` without kerning. A pair's value is
/// added to the first glyph's advance.
pub fn gpos(kerning: &[(u16, u16, i16)]) -> Option<Gpos> {
    if kerning.is_empty() {
        return None;
    }
    let mut firsts: Vec<u16> = kerning.iter().map(|k| k.0).collect();
    firsts.dedup();
    let sets = firsts
        .iter()
        .map(|&first| {
            PairSet::new(
                kerning
                    .iter()
                    .filter(|k| k.0 == first)
                    .map(|&(_, second, value)| {
                        PairValueRecord::new(
                            GlyphId16::new(second),
                            ValueRecord::new().with_x_advance(value),
                            ValueRecord::new(),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let coverage: CoverageTable = firsts.iter().map(|&g| GlyphId16::new(g)).collect();
    let pairs = PairPos::format_1(coverage, sets);
    let lookups = LookupList::new(vec![PositionLookup::Pair(Lookup::new(
        LookupFlag::empty(),
        vec![pairs],
    ))]);
    let (scripts, features) = one_feature(*b"kern");
    Some(Gpos::new(scripts, features, lookups))
}

/// `GSUB` with one `liga` lookup, longest ligature first per first glyph; `None` without
/// ligatures.
pub fn gsub(ligatures: &[(Vec<u16>, u16)]) -> Option<Gsub> {
    let mut sorted: Vec<&(Vec<u16>, u16)> =
        ligatures.iter().filter(|(c, _)| c.len() >= 2).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(|a, b| {
        a.0[0]
            .cmp(&b.0[0])
            .then(b.0.len().cmp(&a.0.len()))
            .then(a.0.cmp(&b.0))
    });
    let mut firsts: Vec<u16> = sorted.iter().map(|(c, _)| c[0]).collect();
    firsts.dedup();
    let sets = firsts
        .iter()
        .map(|&first| {
            LigatureSet::new(
                sorted
                    .iter()
                    .filter(|(c, _)| c[0] == first)
                    .map(|(c, glyph)| {
                        Ligature::new(
                            GlyphId16::new(*glyph),
                            c[1..].iter().map(|&g| GlyphId16::new(g)).collect(),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let coverage: CoverageTable = firsts.iter().map(|&g| GlyphId16::new(g)).collect();
    let subst = LigatureSubstFormat1::new(coverage, sets);
    let lookups = LookupList::new(vec![SubstitutionLookup::Ligature(Lookup::new(
        LookupFlag::empty(),
        vec![subst],
    ))]);
    let (scripts, features) = one_feature(*b"liga");
    Some(Gsub::new(scripts, features, lookups))
}
