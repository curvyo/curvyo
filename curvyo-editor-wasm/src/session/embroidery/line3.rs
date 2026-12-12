//! The third line of an embroidery operation's row (`specs/0160-embroidery` UX 5.2, 18.4, 19.4,
//! 20.5, 21.3, 21.4): each kind's numbers in a few words.

use curvyo_embroidery_core::{
    ContourStrategy, EmbroiderySettings, Field, LetteringTrim, OpKind, RippleDirection, StitchSide,
};

/// A length without trailing zeros ("2.5 mm", "3 mm").
pub(super) fn mm(value: f64) -> String {
    format!("{} mm", (value * 100.0).round() / 100.0)
}

/// The row's third line (UX 5.2), with ", underlay" while a fill's underlay is on (`ux-notes.md`
/// 21.3).
pub(super) fn line3(kind: OpKind, s: EmbroiderySettings) -> String {
    let mut text = own_line3(kind, s);
    if matches!(
        kind,
        OpKind::Tatami | OpKind::Contour | OpKind::Guided | OpKind::Meander | OpKind::Circular
    ) && s.underlay_on()
    {
        text.push_str(", underlay");
    }
    text
}

/// The third line with " typed" after each value the operation typed against its page's fabric
/// (`ux-notes.md` 22.4: "0°, 0.3 mm typed, 3 mm").
pub(super) fn line3_typed(kind: OpKind, s: EmbroiderySettings, typed: &[Field]) -> String {
    let line = line3(kind, s);
    let mut parts: Vec<String> = line.split(", ").map(str::to_owned).collect();
    for &field in typed {
        let at = match (kind, field) {
            (OpKind::Contour | OpKind::Circular, Field::RowSpacing)
            | (OpKind::Satin | OpKind::SatinColumn, Field::ZigzagSpacing) => Some(0),
            (OpKind::Tatami | OpKind::Guided | OpKind::Gradient, Field::RowSpacing)
            | (OpKind::SatinColumn, Field::PullCompensation) => Some(1),
            _ => None,
        };
        if let Some(part) = at.and_then(|at| parts.get_mut(at)) {
            part.push_str(" typed");
        }
    }
    parts.join(", ")
}

/// The kind's own part of the third line.
fn own_line3(kind: OpKind, s: EmbroiderySettings) -> String {
    match kind {
        OpKind::Running => format!("{}, {} ×", mm(s.stitch_length().get()), s.repeats()),
        OpKind::Tatami => format!(
            "{}°, {}, {}",
            s.angle_degrees(),
            mm(s.row_spacing().get()),
            mm(s.max_stitch().get())
        ),
        OpKind::Satin => mm(s.zigzag_spacing().get()),
        // `ux-notes.md` 21.4: "Copy, 0.25 mm, 3 mm", "hexagonal lattice, 100 %, 0°",
        // "0.25 mm, 2.5 mm" and "0°, 0.25 mm, 100 % to 0 %".
        OpKind::Guided => format!(
            "{}, {}, {}",
            if s.guided_copy() {
                "Copy"
            } else {
                "Parallel offset"
            },
            mm(s.row_spacing().get()),
            mm(s.max_stitch().get())
        ),
        OpKind::Meander => format!(
            "{}, {} %, {}°",
            curvyo_embroidery_core::meander_tiles()
                .get(s.pattern())
                .map_or("", |t| t.name),
            s.scale_pct(),
            s.angle_degrees()
        ),
        OpKind::Circular => format!(
            "{}, {}",
            mm(s.row_spacing().get()),
            mm(s.stitch_length().get())
        ),
        OpKind::Gradient => {
            let (from, to) = s.from_to();
            format!(
                "{}°, {}, {from} % to {to} %",
                s.angle_degrees(),
                mm(s.row_spacing().get())
            )
        }
        // `ux-notes.md` 21.4: "0.25 mm, 2.5 mm, Inner to outer".
        OpKind::Contour => format!(
            "{}, {}, {}",
            mm(s.row_spacing().get()),
            mm(s.stitch_length().get()),
            match s.contour().strategy {
                ContourStrategy::InnerToOuter => "Inner to outer",
                ContourStrategy::SingleSpiral => "Single spiral",
                ContourStrategy::DoubleSpiral => "Double spiral",
            }
        ),
        // `ux-notes.md` 18.4: Bean "2.5 mm, 1 ×", Manual none, Zigzag width and spacing.
        OpKind::Bean => format!("{}, {} ×", mm(s.stitch_length().get()), s.bean_repeats()),
        OpKind::Manual => String::new(),
        OpKind::Zigzag => format!("{}, {}", mm(s.width().get()), mm(s.spacing().get())),
        // `ux-notes.md` 19.4: "2.5 mm, 2 mm, Inside" and "5 lines, 2 mm, Inward, 2.5 mm".
        OpKind::EStitch => format!(
            "{}, {}, {}",
            mm(s.e_stitch_spacing().get()),
            mm(s.e_stitch_width().get()),
            match s.side() {
                StitchSide::Inside => "Inside",
                StitchSide::Outside => "Outside",
            }
        ),
        OpKind::Ripple => format!(
            "{} lines, {}, {}, {}",
            s.lines(),
            mm(s.ripple_spacing().get()),
            match s.direction() {
                RippleDirection::Inward => "Inward",
                RippleDirection::Outward => "Outward",
            },
            mm(s.stitch_length().get())
        ),
        OpKind::PatternStitch | OpKind::CrossStitch | OpKind::Tartan => pattern_line3(kind, s),
        // `ux-notes.md` 30.2: the Trim, "trim between words" (the row puts the look first).
        OpKind::Lettering => match s.lettering_trim() {
            LetteringTrim::BetweenWords => "trim between words".to_owned(),
            LetteringTrim::BetweenLetters => "trim between letters".to_owned(),
            LetteringTrim::Never => "no trims".to_owned(),
        },
        // `ux-notes.md` 20.5: "0.4 mm, 0.2 mm, Walk + Contour + Zigzag".
        OpKind::SatinColumn => {
            let mut text = format!(
                "{}, {}",
                mm(s.zigzag_spacing().get()),
                mm(s.pull_compensation().get())
            );
            let on: Vec<&str> = ["Walk", "Contour", "Zigzag"]
                .into_iter()
                .zip(s.underlays())
                .filter_map(|(name, on)| on.then_some(name))
                .collect();
            if !on.is_empty() {
                text.push_str(", ");
                text.push_str(&on.join(" + "));
            }
            text
        }
    }
}

/// The pattern kinds' part of the third line (`ux-notes.md` 26.4, 26.6, 26.7): "4 mm, 100 %,
/// 2.5 mm", "3 mm, Full X, 50 %" and "0°, 0.6 mm" (Tartan's colour count is put first by the
/// row, which reads its sett).
fn pattern_line3(kind: OpKind, s: EmbroiderySettings) -> String {
    match kind {
        OpKind::PatternStitch => format!(
            "{}, {} %, {}",
            s.repeat_length()
                .map_or_else(|| "motif length".to_owned(), |r| mm(r.get())),
            (s.width_factor() * 100.0).round(),
            mm(s.stitch_length().get())
        ),
        OpKind::CrossStitch => {
            let c = s.cross_stitch(kurbo::Point::ORIGIN);
            format!(
                "{}, {}, {} %",
                mm(c.cell.get()),
                match c.method {
                    curvyo_embroidery_core::CrossMethod::Full => "Full X",
                    curvyo_embroidery_core::CrossMethod::Half => "Half",
                    curvyo_embroidery_core::CrossMethod::Upright => "Upright",
                },
                c.coverage
            )
        }
        OpKind::Tartan => format!(
            "{}°, {}",
            s.angle_degrees(),
            mm(s.tartan_row_spacing().get())
        ),
        _ => String::new(),
    }
}
