//! The eyedropper over an image (the pixel under the point is taken, in the session that holds
//! the decoded pictures).

use curvyo_document_core::{ObjectSnapshot, Point};
use curvyo_ui_core::PaintTarget;

use super::Session;

const PNG: &[u8] =
    include_bytes!("../../../curvyo-image-core/tests/fixtures/images/png_rgba_8.png");

#[test]
fn a_click_on_an_image_takes_the_pixel_under_it() {
    let mut session = Session::new(1);
    session.import_begin(None);
    session.import_add(PNG, "logo.png");
    session.import_finish(false);
    let objects = session.objects();
    let Some(ObjectSnapshot::Image(image)) = objects
        .iter()
        .find(|o| matches!(o, ObjectSnapshot::Image(_)))
    else {
        panic!("the import placed no image");
    };
    let corners = image.corners();
    let centre = Point::new(
        corners.iter().map(|p| p.x).sum::<f64>() / 4.0,
        corners.iter().map(|p| p.y).sum::<f64>() / 4.0,
    );
    let working = session.working_image(&image.asset).expect("decodes");
    let [r, g, b, a] = working
        .pixel(working.width / 2, working.height / 2)
        .expect("centre pixel");
    assert!(a > 0, "the fixture's centre pixel is visible");
    session.begin_colour_pick(PaintTarget::Fill);
    session.pointer_hover(centre, false, false);
    let (hex, _) = session.colour_pick_hover().expect("the image is picked");
    assert_eq!(hex, format!("#{r:02X}{g:02X}{b:02X}{a:02X}"));
}
