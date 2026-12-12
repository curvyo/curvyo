//! The chip symbol of each family kind (`0159` 19.1, 20.1, `0160` 2, `0161` 2, 18.1): the
//! kind table the Operations view's chips read.

use curvyo_document_core::OperationSnapshot;
use curvyo_render_core::Glyph;

use super::super::cnc::CncPage;
use super::super::embroidery::EmbroideryPage;
use super::super::output_page::FamilyPage;
use super::super::plotter::PlotterPage;

/// The chip symbol of family operation `op`, `None` for a kind the family does not know.
pub(super) fn family_glyph(family: &FamilyPage, op: &OperationSnapshot) -> Option<Glyph> {
    match family {
        FamilyPage::Plotter(_) => PlotterPage::look_kind_of(op).map(|kind| match kind {
            curvyo_cutter_core::OpKind::Cut => Glyph::Cut,
            curvyo_cutter_core::OpKind::Perforate => Glyph::Perforate,
            curvyo_cutter_core::OpKind::Score => Glyph::Score,
            curvyo_cutter_core::OpKind::Draw => Glyph::Draw,
            curvyo_cutter_core::OpKind::Wavy => Glyph::Wavy,
            curvyo_cutter_core::OpKind::Deboss => Glyph::Deboss,
            curvyo_cutter_core::OpKind::EngraveLine => Glyph::EngraveLine,
            curvyo_cutter_core::OpKind::Foil => Glyph::Foil,
        }),
        FamilyPage::Embroidery(_) => EmbroideryPage::kind_of(op).map(|kind| match kind {
            curvyo_embroidery_core::OpKind::Running => Glyph::RunningStitch,
            curvyo_embroidery_core::OpKind::Tatami => Glyph::TatamiFill,
            curvyo_embroidery_core::OpKind::Satin => Glyph::Satin,
            curvyo_embroidery_core::OpKind::Bean => Glyph::BeanStitch,
            curvyo_embroidery_core::OpKind::Manual => Glyph::ManualStitch,
            curvyo_embroidery_core::OpKind::Zigzag => Glyph::ZigzagStitch,
            curvyo_embroidery_core::OpKind::EStitch => Glyph::EStitch,
            curvyo_embroidery_core::OpKind::Ripple => Glyph::Ripple,
            curvyo_embroidery_core::OpKind::SatinColumn => Glyph::SatinColumn,
            curvyo_embroidery_core::OpKind::Contour => Glyph::Contour,
            curvyo_embroidery_core::OpKind::Guided => Glyph::Guided,
            curvyo_embroidery_core::OpKind::Meander => Glyph::Meander,
            curvyo_embroidery_core::OpKind::Circular => Glyph::Circular,
            curvyo_embroidery_core::OpKind::Gradient => Glyph::Gradient,
            curvyo_embroidery_core::OpKind::PatternStitch => Glyph::PatternStitch,
            curvyo_embroidery_core::OpKind::CrossStitch => Glyph::CrossStitch,
            curvyo_embroidery_core::OpKind::Tartan => Glyph::Tartan,
            curvyo_embroidery_core::OpKind::Lettering => Glyph::Lettering,
        }),
        FamilyPage::Cnc(page) => CncPage::kind_of(op).map(|kind| match kind {
            curvyo_cnc_core::OpKind::Pocket => Glyph::Pocket,
            curvyo_cnc_core::OpKind::Drill => Glyph::Drill,
            curvyo_cnc_core::OpKind::VCarve => Glyph::VCarve,
            curvyo_cnc_core::OpKind::Face => Glyph::Face,
            curvyo_cnc_core::OpKind::Bore => Glyph::Bore,
            curvyo_cnc_core::OpKind::Chamfer => Glyph::Chamfer,
            curvyo_cnc_core::OpKind::Dogbone => Glyph::Dogbone,
            curvyo_cnc_core::OpKind::Profile => match page.settings_of(op).0.side {
                curvyo_cnc_core::Side::Outside => Glyph::ProfileOutside,
                curvyo_cnc_core::Side::Inside => Glyph::ProfileInside,
                curvyo_cnc_core::Side::OnLine => Glyph::ProfileOnLine,
            },
        }),
    }
}
