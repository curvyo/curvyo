//! Tester, bkdk slice 5 closing (S5-C3, S5-C5): the whole page export of each built-in plotter
//! machine, compared as whole text and not by hash. Where a pinned golden of `main` holds the same
//! job it is the oracle; for the other machines the expected text is written out here and read by
//! hand against the machine's syntax.
#![allow(clippy::unwrap_used, missing_docs)]

use curvyo_cutter_core::{
    BUILTINS, CutterSettings, ItemOutline, JobItem, JobOperation, OpKind, OutputFormat,
    PathOptions, build_job, plotter_job, plotter_machine,
};
use curvyo_document_core::{Point, Vec2};
use machine_formats_core::plotter as out;

fn export(id: &str) -> String {
    let b = BUILTINS.iter().find(|b| b.id == id).unwrap();
    let values = b.profile().values;
    let p = |x, y| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO);
    let cut = build_job(&[JobOperation {
        name: "Cut 1".to_owned(),
        kind: OpKind::Cut,
        settings: CutterSettings::defaults(&values),
        options: PathOptions::default(),
        items: vec![JobItem {
            outlines: vec![ItemOutline {
                anchors: vec![p(0.0, 0.0), p(50.0, 0.0), p(50.0, 50.0), p(0.0, 50.0)],
                closed: true,
            }],
            stacking: 0,
            design: 0,
        }],
        material: None,
    }]);
    let job = plotter_job(&cut, &values, values.page_size(), "page");
    let machine = plotter_machine(&values);
    match values.output_format {
        OutputFormat::DesignSpaceSvg => out::write_design_space(&job),
        OutputFormat::Hpgl => out::write_hpgl(&job, &machine),
        OutputFormat::Gpgl => out::write_gpgl(&job, &machine),
        OutputFormat::Dxf => out::write_dxf(&job),
        OutputFormat::CutcutGo => out::write_cutcutgo(&job, &machine),
    }
}

/// Pinned golden of `main`: the Cameo 4 page is byte for byte the shipped GP-GL square.
#[test]
fn s5_c3_cameo_4_page_is_the_pinned_gpgl_square() {
    assert_eq!(
        export("silhouette-cameo-4"),
        include_str!("fixtures/cutter_gpgl_square.gpgl")
    );
}

/// Each machine's whole page, as text. The three Silhouette files differ in their speed and force
/// words and in the Portrait 3's page height; the first one is the pinned square above.
#[test]
fn s5_c3_c5_every_other_builtin_machine_exports_its_whole_page() {
    assert_eq!(export("cricut-maker-3"), MAKER_3);
    assert_eq!(export("generic-hpgl-cutter"), GENERIC_HPGL);
    assert_eq!(export("silhouette-cameo-5"), CAMEO_5);
    assert_eq!(export("silhouette-portrait-3"), PORTRAIT_3);
    assert_eq!(export("graphtec-ce6000-60-plus"), CE6000);
    assert_eq!(export("brother-scanncut-sdx"), SCANNCUT);
    assert_eq!(export("cricut-maker-cutcutgo"), CUTCUTGO);
}

/// The table above misses no machine: every built-in is checked by one of the two tests.
#[test]
fn s5_c5_the_checked_machines_are_all_builtins() {
    let ids: Vec<&str> = BUILTINS.iter().map(|b| b.id).collect();
    assert_eq!(
        ids,
        [
            "cricut-maker-3",
            "generic-hpgl-cutter",
            "silhouette-cameo-4",
            "silhouette-cameo-5",
            "silhouette-portrait-3",
            "graphtec-ce6000-60-plus",
            "brother-scanncut-sdx",
            "cricut-maker-cutcutgo",
        ]
    );
}

const MAKER_3: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:inkscape=\"http://www.inkscape.org/namespaces/inkscape\" width=\"292.100mm\" height=\"292.100mm\" viewBox=\"0 0 292.100 292.100\">\n",
    "  <g id=\"Cut_1\" inkscape:label=\"Cut 1\" inkscape:groupmode=\"layer\" fill=\"none\" stroke=\"#E5352B\" stroke-width=\"0.250\">\n",
    "    <path d=\"M 0.000 0.000 L 50.000 0.000 L 50.000 50.000 L 0.000 50.000 Z\"/>\n",
    "  </g>\n",
    "</svg>\n",
    "",
);

const GENERIC_HPGL: &str = concat!(
    "IN;\n",
    "VS20;\n",
    "FS32;\n",
    "PU0,40000;\n",
    "PD2000,40000,2000,38000,0,38000,0,40000;\n",
    "PU;\n",
    "SP0;\n",
    "",
);

const CAMEO_5: &str = "FN0\u{3}\\0,0\u{3}Z6096,6096\u{3}J2\u{3}!5,2\u{3}FX14,2\u{3}FC0,1,2\u{3}M0,0\u{3}D0,1000,1000,1000,1000,0,0,0\u{3}M0,0\u{3}";

const PORTRAIT_3: &str = "FN0\u{3}\\0,0\u{3}Z6096,4064\u{3}J1\u{3}!7,1\u{3}FX14,1\u{3}FC0,1,1\u{3}M0,0\u{3}D0,1000,1000,1000,1000,0,0,0\u{3}M0,0\u{3}";

const CE6000: &str = "FN0\u{3}\\0,0\u{3}Z10000,5840\u{3}J1\u{3}!2,1\u{3}FX16,1\u{3}FC0,1,1\u{3}M0,0\u{3}D0,500,500,500,500,0,0,0\u{3}M0,0\u{3}";

const SCANNCUT: &str = concat!(
    "  0\r\n",
    "SECTION\r\n",
    "  2\r\n",
    "HEADER\r\n",
    "  9\r\n",
    "$ACADVER\r\n",
    "  1\r\n",
    "AC1009\r\n",
    "  9\r\n",
    "$EXTMIN\r\n",
    " 10\r\n",
    "0.000\r\n",
    " 20\r\n",
    "0.000\r\n",
    " 30\r\n",
    "0.000\r\n",
    "  9\r\n",
    "$EXTMAX\r\n",
    " 10\r\n",
    "296.000\r\n",
    " 20\r\n",
    "296.000\r\n",
    " 30\r\n",
    "0.000\r\n",
    "  0\r\n",
    "ENDSEC\r\n",
    "  0\r\n",
    "SECTION\r\n",
    "  2\r\n",
    "TABLES\r\n",
    "  0\r\n",
    "TABLE\r\n",
    "  2\r\n",
    "LTYPE\r\n",
    " 70\r\n",
    "1\r\n",
    "  0\r\n",
    "LTYPE\r\n",
    "  2\r\n",
    "CONTINUOUS\r\n",
    " 70\r\n",
    "0\r\n",
    "  3\r\n",
    "Solid line\r\n",
    " 72\r\n",
    "65\r\n",
    " 73\r\n",
    "0\r\n",
    " 40\r\n",
    "0.0\r\n",
    "  0\r\n",
    "ENDTAB\r\n",
    "  0\r\n",
    "TABLE\r\n",
    "  2\r\n",
    "LAYER\r\n",
    " 70\r\n",
    "1\r\n",
    "  0\r\n",
    "LAYER\r\n",
    "  2\r\n",
    "Cut_1\r\n",
    " 70\r\n",
    "0\r\n",
    " 62\r\n",
    "1\r\n",
    "  6\r\n",
    "CONTINUOUS\r\n",
    "  0\r\n",
    "ENDTAB\r\n",
    "  0\r\n",
    "ENDSEC\r\n",
    "  0\r\n",
    "SECTION\r\n",
    "  2\r\n",
    "ENTITIES\r\n",
    "  0\r\n",
    "POLYLINE\r\n",
    "  8\r\n",
    "Cut_1\r\n",
    " 66\r\n",
    "1\r\n",
    " 70\r\n",
    "1\r\n",
    " 10\r\n",
    "0.000\r\n",
    " 20\r\n",
    "0.000\r\n",
    " 30\r\n",
    "0.000\r\n",
    "  0\r\n",
    "VERTEX\r\n",
    "  8\r\n",
    "Cut_1\r\n",
    " 10\r\n",
    "0.000\r\n",
    " 20\r\n",
    "296.000\r\n",
    " 30\r\n",
    "0.000\r\n",
    "  0\r\n",
    "VERTEX\r\n",
    "  8\r\n",
    "Cut_1\r\n",
    " 10\r\n",
    "50.000\r\n",
    " 20\r\n",
    "296.000\r\n",
    " 30\r\n",
    "0.000\r\n",
    "  0\r\n",
    "VERTEX\r\n",
    "  8\r\n",
    "Cut_1\r\n",
    " 10\r\n",
    "50.000\r\n",
    " 20\r\n",
    "246.000\r\n",
    " 30\r\n",
    "0.000\r\n",
    "  0\r\n",
    "VERTEX\r\n",
    "  8\r\n",
    "Cut_1\r\n",
    " 10\r\n",
    "0.000\r\n",
    " 20\r\n",
    "246.000\r\n",
    " 30\r\n",
    "0.000\r\n",
    "  0\r\n",
    "SEQEND\r\n",
    "  8\r\n",
    "Cut_1\r\n",
    "  0\r\n",
    "ENDSEC\r\n",
    "  0\r\n",
    "EOF\r\n",
    "",
);

const CUTCUTGO: &str = concat!(
    "(Curvyo CutcutGo job: page)\n",
    "(Cricut Maker _CutcutGo_)\n",
    "G21 G90\n",
    "G1 Z0 F10\n",
    "(Cut 1)\n",
    "T1\n",
    "G0 X40 Y0\n",
    "G1 Z-10 F10\n",
    "G1 X90 Y0 F1500\n",
    "G1 X90 Y-50\n",
    "G1 X40 Y-50\n",
    "G1 X40 Y0\n",
    "G1 Z0 F10\n",
    "G0 X0 Y0\n",
    "M30\n",
    "",
);
