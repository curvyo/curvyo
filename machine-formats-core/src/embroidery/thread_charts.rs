// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// The two thread charts are transliterated from pyembroidery `pyembroidery/EmbThreadJef.py` and
// `pyembroidery/EmbThreadPec.py` (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46,
// MIT, Copyright (c) 2018 the pyembroidery authors); see `NOTICE.md`.

//! The thread charts a JEF and a PES file name colours by (`specs/0160-embroidery` criteria 120,
//! 122, `adrs.md` EM35): Janome's chart and the 64 PEC colours, as data.

/// Janome's thread chart in sRGB; a colour's JEF index is its position plus one (index 0 is
/// pyembroidery's placeholder and never written).
#[rustfmt::skip]
pub(crate) const JEF_CHART: [(u8, u8, u8); 78] = [
    (0x00, 0x00, 0x00), // Black 002
    (0xFF, 0xFF, 0xFF), // White 001
    (0xFF, 0xFF, 0x17), // Yellow 204
    (0xFF, 0x66, 0x00), // Orange 203
    (0x2F, 0x59, 0x33), // Olive Green 219
    (0x23, 0x73, 0x36), // Green 226
    (0x65, 0xC2, 0xC8), // Sky 217
    (0xAB, 0x5A, 0x96), // Purple 208
    (0xF6, 0x69, 0xA0), // Pink 201
    (0xFF, 0x00, 0x00), // Red 225
    (0xB1, 0x70, 0x4E), // Brown 214
    (0x0B, 0x2F, 0x84), // Blue 207
    (0xE4, 0xC3, 0x5D), // Gold 003
    (0x48, 0x1A, 0x05), // Dark Brown 205
    (0xAC, 0x9C, 0xC7), // Pale Violet 209
    (0xFC, 0xF2, 0x94), // Pale Yellow 210
    (0xF9, 0x99, 0xB7), // Pale Pink 211
    (0xFA, 0xB3, 0x81), // Peach 212
    (0xC9, 0xA4, 0x80), // Beige 213
    (0x97, 0x05, 0x33), // Wine Red 215
    (0xA0, 0xB8, 0xCC), // Pale Sky 216
    (0x7F, 0xC2, 0x1C), // Yellow Green 218
    (0xE5, 0xE5, 0xE5), // Silver Gray 220
    (0x88, 0x9B, 0x9B), // Gray 221
    (0x98, 0xD6, 0xBD), // Pale Aqua 227
    (0xB2, 0xE1, 0xE3), // Baby Blue 228
    (0x36, 0x8B, 0xA0), // Powder Blue 229
    (0x4F, 0x83, 0xAB), // Bright Blue 230
    (0x38, 0x6A, 0x91), // Slate Blue 231
    (0x07, 0x16, 0x50), // Navy Blue 232
    (0xF9, 0x99, 0xA2), // Salmon Pink 233
    (0xF9, 0x67, 0x6B), // Coral 234
    (0xE3, 0x31, 0x1F), // Burnt Orange 235
    (0xE2, 0xA1, 0x88), // Cinnamon 236
    (0xB5, 0x94, 0x74), // Umber 237
    (0xE4, 0xCF, 0x99), // Blond 238
    (0xFF, 0xCB, 0x00), // Sunflower 239
    (0xE1, 0xAD, 0xD4), // Orchid Pink 240
    (0xC3, 0x00, 0x7E), // Peony Purple 241
    (0x80, 0x00, 0x4B), // Burgundy 242
    (0x54, 0x05, 0x71), // Royal Purple 243
    (0xB1, 0x05, 0x25), // Cardinal Red 244
    (0xCA, 0xE0, 0xC0), // Opal Green 245
    (0x89, 0x98, 0x56), // Moss Green 246
    (0x5C, 0x94, 0x1A), // Meadow Green 247
    (0x00, 0x31, 0x14), // Dark Green 248
    (0x5D, 0xAE, 0x94), // Aquamarine 249
    (0x4C, 0xBF, 0x8F), // Emerald Green 250
    (0x00, 0x77, 0x72), // Peacock Green 251
    (0x59, 0x5B, 0x61), // Dark Gray 252
    (0xFF, 0xFF, 0xF2), // Ivory White 253
    (0xB1, 0x58, 0x18), // Hazel 254
    (0xCB, 0x8A, 0x07), // Toast 255
    (0x98, 0x6C, 0x80), // Salmon 256
    (0x98, 0x69, 0x2D), // Cocoa Brown 257
    (0x4D, 0x34, 0x19), // Sienna 258
    (0x4C, 0x33, 0x0B), // Sepia 259
    (0x33, 0x20, 0x0A), // Dark Sepia 260
    (0x52, 0x3A, 0x97), // Violet Blue 261
    (0x0D, 0x21, 0x7E), // Blue Ink 262
    (0x1E, 0x77, 0xAC), // Sola Blue 263
    (0xB2, 0xDD, 0x53), // Green Dust 264
    (0xF3, 0x36, 0x89), // Crimson 265
    (0xDE, 0x64, 0x9E), // Floral Pink 266
    (0x98, 0x41, 0x61), // Wine 267
    (0x4C, 0x56, 0x12), // Olive Drab 268
    (0x4C, 0x88, 0x1F), // Meadow 269
    (0xE4, 0xDE, 0x79), // Mustard 270
    (0xCB, 0x8A, 0x1A), // Yellow Ocher 271
    (0xCB, 0xA2, 0x1C), // Old Gold 272
    (0xFF, 0x98, 0x05), // Honey Dew 273
    (0xFC, 0xB2, 0x57), // Tangerine 274
    (0xFF, 0xE5, 0x05), // Canary Yellow 275
    (0xF0, 0x33, 0x1F), // Vermilion 202
    (0x1A, 0x84, 0x2D), // Bright Green 206
    (0x38, 0x6C, 0xAE), // Ocean Blue 222
    (0xE3, 0xC4, 0xB4), // Beige Gray 223
    (0xE3, 0xAC, 0x81), // Bamboo 224
];

/// The 64 colours of the PEC palette in sRGB; a colour's PEC index is its position plus one (index
/// 0 is pyembroidery's placeholder and never written).
#[rustfmt::skip]
pub(crate) const PEC_CHART: [(u8, u8, u8); 64] = [
    (14, 31, 124), // Prussian Blue 1
    (10, 85, 163), // Blue 2
    (0, 135, 119), // Teal Green 3
    (75, 107, 175), // Cornflower Blue 4
    (237, 23, 31), // Red 5
    (209, 92, 0), // Reddish Brown 6
    (145, 54, 151), // Magenta 7
    (228, 154, 203), // Light Lilac 8
    (145, 95, 172), // Lilac 9
    (158, 214, 125), // Mint Green 10
    (232, 169, 0), // Deep Gold 11
    (254, 186, 53), // Orange 12
    (255, 255, 0), // Yellow 13
    (112, 188, 31), // Lime Green 14
    (186, 152, 0), // Brass 15
    (168, 168, 168), // Silver 16
    (125, 111, 0), // Russet Brown 17
    (255, 255, 179), // Cream Brown 18
    (79, 85, 86), // Pewter 19
    (0, 0, 0), // Black 20
    (11, 61, 145), // Ultramarine 21
    (119, 1, 118), // Royal Purple 22
    (41, 49, 51), // Dark Gray 23
    (42, 19, 1), // Dark Brown 24
    (246, 74, 138), // Deep Rose 25
    (178, 118, 36), // Light Brown 26
    (252, 187, 197), // Salmon Pink 27
    (254, 55, 15), // Vermilion 28
    (240, 240, 240), // White 29
    (106, 28, 138), // Violet 30
    (168, 221, 196), // Seacrest 31
    (37, 132, 187), // Sky Blue 32
    (254, 179, 67), // Pumpkin 33
    (255, 243, 107), // Cream Yellow 34
    (208, 166, 96), // Khaki 35
    (209, 84, 0), // Clay Brown 36
    (102, 186, 73), // Leaf Green 37
    (19, 74, 70), // Peacock Blue 38
    (135, 135, 135), // Gray 39
    (216, 204, 198), // Warm Gray 40
    (67, 86, 7), // Dark Olive 41
    (253, 217, 222), // Flesh Pink 42
    (249, 147, 188), // Pink 43
    (0, 56, 34), // Deep Green 44
    (178, 175, 212), // Lavender 45
    (104, 106, 176), // Wisteria Violet 46
    (239, 227, 185), // Beige 47
    (247, 56, 102), // Carmine 48
    (181, 75, 100), // Amber Red 49
    (19, 43, 26), // Olive Green 50
    (199, 1, 86), // Dark Fuchsia 51
    (254, 158, 50), // Tangerine 52
    (168, 222, 235), // Light Blue 53
    (0, 103, 62), // Emerald Green 54
    (78, 41, 144), // Purple 55
    (47, 126, 32), // Moss Green 56
    (255, 204, 204), // Flesh Pink 57
    (255, 217, 17), // Harvest Gold 58
    (9, 91, 166), // Electric Blue 59
    (240, 249, 112), // Lemon Yellow 60
    (227, 243, 91), // Fresh Green 61
    (255, 153, 0), // Orange 62
    (255, 240, 141), // Cream Yellow 63
    (255, 200, 200), // Applique 64
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Criterion 140: an imported chart colour matches back to its own index only if no two
    /// entries of a chart share an RGB value.
    #[test]
    fn criterion_140_every_chart_colour_is_distinct() {
        for chart in [&JEF_CHART[..], &PEC_CHART[..]] {
            for (i, a) in chart.iter().enumerate() {
                assert!(!chart[i + 1..].contains(a), "{a:?} twice");
            }
        }
    }
}
