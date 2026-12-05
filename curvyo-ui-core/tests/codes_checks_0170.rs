//! The Checks group of a QR code (`specs/0170-qr-studio` slice 4, criteria 51 and 54 to 59, ADR 0108
//! amendment A5, A6, A9): every threshold on both sides, the gradient's worst module, the ground,
//! Not available per page kind, the three statements never merged, no sentence that promises a scan,
//! and no check that changes the object.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::needless_pass_by_value
)]

use curvyo_codes_core::scan::{
    Conditions, DecoderReport, GradientInk, Ink, RAMP_LEN, Verdict, run,
};
use curvyo_document_core::{Affine, Color, Document, Fill, GeneratedRecord, NodeId, Point, Stroke};
use curvyo_extension_core::ParamValue;
use curvyo_ui_core::ExtensionSettings;
use curvyo_ui_core::code_checks::{
    CheckState, CodeChecks, CodeFacts, Placement, ScanState, checks, conditions_phrase,
};
use curvyo_ui_core::code_scan_input::{GroundSource, ground_of, ink_of, request_of};
use curvyo_ui_core::instance::{self, InstanceView};

const QR: &str = "curvyo.codes/qr";
const BLACK: Color = Color { r: 0, g: 0, b: 0 };

fn placed() -> (Document, NodeId, ExtensionSettings) {
    let document = Document::new(1);
    let settings = ExtensionSettings::default();
    let id = instance::place(&document, &settings, QR, Point::new(50.0, 40.0)).unwrap();
    (document, id, settings)
}

fn set(d: &Document, s: &ExtensionSettings, id: NodeId, key: &str, value: ParamValue) {
    instance::change_value(d, s, id, key, &value).unwrap();
}

struct Setup {
    document: Document,
    id: NodeId,
    settings: ExtensionSettings,
}

impl Setup {
    fn new() -> Self {
        let (document, id, settings) = placed();
        Self {
            document,
            id,
            settings,
        }
    }

    fn set(&self, key: &str, value: ParamValue) -> &Self {
        set(&self.document, &self.settings, self.id, key, value);
        self
    }

    fn record(&self) -> GeneratedRecord {
        self.document.generated(self.id).unwrap().record
    }

    fn view(&self) -> InstanceView {
        instance::view(&self.settings, &self.document.generated(self.id).unwrap())
    }
}

fn checks_of(
    setup: &Setup,
    ink: &Ink,
    ground: (Color, GroundSource),
    placement: Placement,
    scan: ScanState<'_>,
) -> CodeChecks {
    let (view, record) = (setup.view(), setup.record());
    checks(
        &CodeFacts {
            view: &view,
            record: &record,
            ink,
            filled: true,
            ground,
            placement,
            scan,
        },
        Conditions::default(),
    )
}

fn plain(setup: &Setup) -> CodeChecks {
    checks_of(
        setup,
        &Ink::Solid(BLACK),
        (Color::WHITE, GroundSource::Document),
        Placement::Drawing,
        ScanState::NeverRun,
    )
}

fn has(statement: &curvyo_ui_core::code_checks::Statement, id: &str) -> bool {
    statement.why.iter().any(|line| line.id == id)
}

fn text_of(statement: &curvyo_ui_core::code_checks::Statement, id: &str) -> String {
    statement
        .why
        .iter()
        .find(|line| line.id == id)
        .unwrap_or_else(|| panic!("no {id} in {:?}", statement.why))
        .text
        .clone()
}

fn mm(v: f64) -> ParamValue {
    ParamValue::Length(curvyo_document_core::Length::from_mm(v))
}

// ---- Encoding valid -------------------------------------------------------------------------------

#[test]
fn a_good_code_passes_and_names_what_was_checked() {
    let c = plain(&Setup::new());
    assert_eq!(c.encoding.state, CheckState::Passed);
    assert_eq!(c.encoding.why[0].id, "checked");
    assert!(
        c.encoding.why[0]
            .text
            .starts_with("Quiet zone 4 modules. Contrast 21 : 1 on the document background.")
    );
}

#[test]
fn encoding_valid_is_never_not_run() {
    for placement in [
        Placement::Drawing,
        Placement::Machine,
        Placement::Cnc { tool_mm: None },
    ] {
        let setup = Setup::new();
        let c = checks_of(
            &setup,
            &Ink::Solid(BLACK),
            (Color::WHITE, GroundSource::White),
            placement,
            ScanState::NeverRun,
        );
        assert_ne!(c.encoding.state, CheckState::NotRun);
    }
}

#[test]
fn a_content_the_generator_refused_fails_encoding_valid_with_the_fields_sentence() {
    let setup = Setup::new();
    setup.set("url_address", ParamValue::Text(String::new()));
    let c = plain(&setup);
    assert_eq!(c.encoding.state, CheckState::Failed);
    assert!(text_of(&c.encoding, "generator").starts_with("The content cannot be encoded: "));
}

#[test]
fn the_quiet_zone_warns_below_four_modules_and_fails_at_zero() {
    for (modules, state) in [
        (4, CheckState::Passed),
        (3, CheckState::Warning),
        (2, CheckState::Warning),
        (0, CheckState::Failed),
    ] {
        let setup = Setup::new();
        setup.set("quiet_zone", ParamValue::Count(modules));
        let c = plain(&setup);
        assert_eq!(c.encoding.state, state, "{modules}");
        if modules == 2 {
            assert_eq!(
                text_of(&c.encoding, "quiet_zone"),
                "Quiet zone is 2 modules; 4 is the QR standard"
            );
        }
    }
}

#[test]
fn without_a_background_the_result_depends_on_what_is_around_the_code() {
    let setup = Setup::new();
    assert!(has(&plain(&setup).encoding, "quiet_zone_around"));
    let on_background = checks_of(
        &setup,
        &Ink::Solid(BLACK),
        (Color::WHITE, GroundSource::Background),
        Placement::Drawing,
        ScanState::NeverRun,
    );
    assert!(!has(&on_background.encoding, "quiet_zone_around"));
    let inverted = Setup::new();
    inverted.set("inverted", ParamValue::Switch(true));
    assert!(!has(&plain(&inverted).encoding, "quiet_zone_around"));
}

#[test]
fn contrast_fails_below_3_warns_below_4_5_and_names_the_ground() {
    let grey = |v: u8| Ink::Solid(Color { r: v, g: v, b: v });
    let on = |ink: &Ink, source| {
        checks_of(
            &Setup::new(),
            ink,
            (Color::WHITE, source),
            Placement::Drawing,
            ScanState::NeverRun,
        )
    };
    // #949494 on white is 3.03 : 1, #959595 is 2.99 : 1, #767676 is 4.54 : 1, #777777 is 4.48 : 1
    assert_eq!(
        on(&grey(0x94), GroundSource::Document).encoding.state,
        CheckState::Warning
    );
    assert_eq!(
        on(&grey(0x95), GroundSource::Document).encoding.state,
        CheckState::Failed
    );
    assert_eq!(
        on(&grey(0x76), GroundSource::Document).encoding.state,
        CheckState::Passed
    );
    assert_eq!(
        on(&grey(0x77), GroundSource::Document).encoding.state,
        CheckState::Warning
    );
    let failed = on(&grey(0xc8), GroundSource::Background);
    assert!(
        text_of(&failed.encoding, "contrast").ends_with("on the Background, at least 3 : 1 needed")
    );
    assert!(
        text_of(&on(&grey(0xc8), GroundSource::White).encoding, "contrast")
            .contains("on white (no background)")
    );
    assert!(
        text_of(
            &on(&grey(0x77), GroundSource::Document).encoding,
            "contrast"
        )
        .ends_with("4.5 : 1 recommended")
    );
}

#[test]
fn a_gradient_is_checked_at_its_worst_module() {
    // black on the left, white at the right edge of the code: the worst dark module is the right one.
    let ramp: Vec<Color> = (0..RAMP_LEN)
        .map(|i| {
            let v = u8::try_from(i).unwrap();
            Color { r: v, g: v, b: v }
        })
        .collect();
    let setup = Setup::new();
    let width_mm = 28.0;
    let ink = Ink::Gradient(GradientInk {
        map: Affine::new(1.0 / width_mm, 0.0, 0.0, 0.0, 0.5, 0.0),
        radial: false,
        ramp,
    });
    let c = checks_of(
        &setup,
        &ink,
        (Color::WHITE, GroundSource::Document),
        Placement::Drawing,
        ScanState::NeverRun,
    );
    assert_eq!(c.encoding.state, CheckState::Failed);
    assert!(text_of(&c.encoding, "contrast").contains("at its worst module"));
}

#[test]
fn module_size_warns_below_0_25_mm_and_fails_below_0_15_mm_and_follows_the_size() {
    for (size, state) in [
        (0.3, CheckState::Passed),
        (0.25, CheckState::Passed),
        (0.2, CheckState::Warning),
        (0.15, CheckState::Warning),
        (0.1, CheckState::Failed),
    ] {
        let setup = Setup::new();
        setup.set("module_size", mm(size));
        assert_eq!(plain(&setup).encoding.state, state, "{size}");
    }
    let setup = Setup::new();
    setup.set("module_size", mm(0.2));
    assert!(
        text_of(&plain(&setup).encoding, "module_size")
            .starts_with("Modules 0.20 mm: small modules need")
    );
}

#[test]
fn a_logo_over_half_of_the_budget_warns_and_never_says_100_percent() {
    let setup = Setup::new();
    setup.set("logo", ParamValue::Switch(true));
    setup.set("ec", ParamValue::Choice("h".into()));
    let mut seen_pass = false;
    let mut seen_warning = false;
    for size in [5u32, 10, 15, 20, 25, 30, 35, 40] {
        setup.set(
            "logo_size",
            ParamValue::Percent(i32::try_from(size).unwrap()),
        );
        let c = plain(&setup);
        match c.encoding.state {
            CheckState::Passed => seen_pass = true,
            CheckState::Warning => {
                seen_warning = true;
                let t = text_of(&c.encoding, "logo");
                assert!(
                    t.contains("High error correction does not guarantee a read"),
                    "{t}"
                );
                assert!(!t.contains("100 %"), "{t}");
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(seen_pass && seen_warning);
}

#[test]
fn an_inverted_code_carries_the_info_and_it_does_not_change_the_state() {
    let setup = Setup::new();
    setup.set("inverted", ParamValue::Switch(true));
    let c = checks_of(
        &setup,
        &Ink::Solid(Color::WHITE),
        (BLACK, GroundSource::Document),
        Placement::Drawing,
        ScanState::NeverRun,
    );
    assert_eq!(c.encoding.state, CheckState::Passed);
    assert!(has(&c.encoding, "inverted"));
}

// ---- Fit for the chosen manufacturing ----------------------------------------------------------------

#[test]
fn the_manufacturing_statement_is_not_available_off_a_cnc_page_and_without_an_operation() {
    let setup = Setup::new();
    let on = |placement| {
        checks_of(
            &setup,
            &Ink::Solid(BLACK),
            (Color::WHITE, GroundSource::White),
            placement,
            ScanState::NeverRun,
        )
        .manufacturing
    };
    let machine = on(Placement::Machine);
    assert_eq!(machine.state, CheckState::NotAvailable);
    assert_eq!(
        machine.why[0].text,
        "No minimum size is stored for this material or machine"
    );
    let none = on(Placement::Cnc { tool_mm: None });
    assert_eq!(none.state, CheckState::NotAvailable);
    assert_eq!(none.why[0].text, "Assign the code to an operation");
    assert_eq!(on(Placement::Drawing).state, CheckState::NotAvailable);
}

#[test]
fn a_feature_narrower_than_the_tool_fails_within_1_2_times_warns_and_says_estimated() {
    // 0.5 mm modules, fill 100 %: the smallest feature is 0.5 mm
    let setup = Setup::new();
    setup.set("module_size", mm(0.5));
    let at = |tool| {
        checks_of(
            &setup,
            &Ink::Solid(BLACK),
            (Color::WHITE, GroundSource::White),
            Placement::Cnc {
                tool_mm: Some(tool),
            },
            ScanState::NeverRun,
        )
        .manufacturing
    };
    assert_eq!(at(0.6).state, CheckState::Failed);
    assert_eq!(at(0.5).state, CheckState::Warning);
    assert_eq!(at(0.45).state, CheckState::Warning);
    assert_eq!(at(0.42).state, CheckState::Warning);
    assert_eq!(at(0.4166).state, CheckState::Passed);
    assert_eq!(at(0.3).state, CheckState::Passed);
    assert!(at(0.6).why[0].text.contains("(estimated)"));
}

// ---- Decoder test ----------------------------------------------------------------------------------

fn report(verdict: Verdict, conditions: Conditions) -> DecoderReport {
    DecoderReport {
        decoder: "rqrr 0.11.0".to_owned(),
        pixels_per_module: conditions.pixels_per_module(),
        conditions,
        verdict,
    }
}

#[test]
fn the_decoder_test_reads_not_run_until_pressed_and_after_any_change() {
    let setup = Setup::new();
    let never = plain(&setup).decoder;
    assert_eq!(never.state, CheckState::NotRun);
    let stale = checks_of(
        &setup,
        &Ink::Solid(BLACK),
        (Color::WHITE, GroundSource::Document),
        Placement::Drawing,
        ScanState::Stale,
    )
    .decoder;
    assert_eq!(stale.state, CheckState::NotRun);
    assert_eq!(stale.why[0].text, "The code changed since the last test.");
}

#[test]
fn a_report_says_the_decoder_the_pixels_the_ground_and_the_conditions() {
    let setup = Setup::new();
    let conditions = Conditions {
        blur: 2,
        rotation: 15,
        ..Conditions::default()
    };
    let ok = report(Verdict::Match, conditions);
    let c = checks_of(
        &setup,
        &Ink::Solid(BLACK),
        (Color::WHITE, GroundSource::Document),
        Placement::Drawing,
        ScanState::Current(&ok),
    );
    assert_eq!(c.decoder.state, CheckState::Passed);
    assert_eq!(
        c.decoder.why[0].text,
        "Read back exactly by rqrr 0.11.0 at 10 pixels per module on the document background with rotation 15\u{b0}, blur 2 px."
    );
    assert_eq!(c.decoded.as_deref(), Some("https://example.com"));
    for (verdict, word) in [
        (Verdict::Nothing, "No code found by rqrr 0.11.0"),
        (
            Verdict::Other {
                bytes: b"x".to_vec(),
            },
            "rqrr 0.11.0 read other bytes",
        ),
    ] {
        let r = report(verdict, Conditions::default());
        let c = checks_of(
            &setup,
            &Ink::Solid(BLACK),
            (Color::WHITE, GroundSource::White),
            Placement::Drawing,
            ScanState::Current(&r),
        );
        assert_eq!(c.decoder.state, CheckState::Failed);
        assert!(
            c.decoder.why[0].text.starts_with(word),
            "{}",
            c.decoder.why[0].text
        );
        assert!(c.decoder.why[0].text.contains("on white"));
    }
}

#[test]
fn the_decoded_text_of_a_secret_is_masked() {
    let setup = Setup::new();
    setup.set("content_type", ParamValue::Choice("wifi".into()));
    setup.set("wifi_ssid", ParamValue::Text("Cafe".into()));
    setup.set("wifi_password", ParamValue::Text("hunter22hunter".into()));
    let r = report(Verdict::Match, Conditions::default());
    let c = checks_of(
        &setup,
        &Ink::Solid(BLACK),
        (Color::WHITE, GroundSource::White),
        Placement::Drawing,
        ScanState::Current(&r),
    );
    assert_eq!(
        c.decoded, None,
        "the plain text of a Wi-Fi code is never in the checks"
    );
    let _ = c.decoded_masked;
    let other = report(
        Verdict::Other {
            bytes: b"WIFI:T:WPA;S:Cafe;P:hunter22hunter;;".to_vec(),
        },
        Conditions::default(),
    );
    let c = checks_of(
        &setup,
        &Ink::Solid(BLACK),
        (Color::WHITE, GroundSource::White),
        Placement::Drawing,
        ScanState::Current(&other),
    );
    assert!(
        c.decoded_masked
            .as_deref()
            .is_some_and(|m| !m.contains("hunter22hunter"))
    );
}

// ---- the three statements, the words, the object ------------------------------------------------------

#[test]
fn the_three_statements_stay_apart_and_there_is_no_fixed_note() {
    let c = plain(&Setup::new());
    let json = serde_json::to_value(&c).unwrap();
    for key in ["encoding", "decoder", "manufacturing"] {
        assert!(json[key]["state"].is_string(), "{key}");
    }
    // Changed 2026-12-05 (customer review of #574): the fixed decoder note is removed.
    assert!(json.get("note").is_none());
    assert!(
        json.get("verdict").is_none()
            && json.get("overall").is_none()
            && json.get("state").is_none()
    );
}

#[test]
fn no_sentence_promises_a_scan() {
    const BANNED: [&str; 5] = [
        "guaranteed",
        "scans everywhere",
        "100 %",
        "verified",
        "always scan",
    ];
    let mut sentences: Vec<String> = Vec::new();
    let setups: Vec<(Setup, Placement)> = vec![
        (Setup::new(), Placement::Drawing),
        (Setup::new(), Placement::Machine),
        (Setup::new(), Placement::Cnc { tool_mm: None }),
        (Setup::new(), Placement::Cnc { tool_mm: Some(2.0) }),
    ];
    setups[0]
        .0
        .set("logo", ParamValue::Switch(true))
        .set("ec", ParamValue::Choice("h".into()))
        .set("logo_size", ParamValue::Percent(40));
    setups[0]
        .0
        .set("module_size", mm(0.1))
        .set("quiet_zone", ParamValue::Count(1));
    for (setup, placement) in &setups {
        for scan in [ScanState::NeverRun, ScanState::Stale] {
            let c = checks_of(
                setup,
                &Ink::Solid(Color {
                    r: 200,
                    g: 200,
                    b: 200,
                }),
                (Color::WHITE, GroundSource::White),
                *placement,
                scan,
            );
            for s in [&c.encoding, &c.decoder, &c.manufacturing] {
                sentences.extend(s.why.iter().map(|l| l.text.clone()));
            }
        }
        for verdict in [
            Verdict::Match,
            Verdict::Nothing,
            Verdict::Other { bytes: vec![65] },
        ] {
            let r = report(verdict, Conditions::maximum());
            let c = checks_of(
                setup,
                &Ink::Solid(BLACK),
                (Color::WHITE, GroundSource::Background),
                *placement,
                ScanState::Current(&r),
            );
            sentences.extend(c.decoder.why.iter().map(|l| l.text.clone()));
        }
    }
    sentences.push(conditions_phrase(Conditions::maximum()));
    for sentence in &sentences {
        let lower = sentence.to_lowercase();
        for word in BANNED {
            assert!(!lower.contains(word), "{sentence:?} contains {word:?}");
        }
    }
    assert!(
        sentences
            .iter()
            .any(|s| s.contains("does not guarantee a read"))
    );
}

#[test]
fn a_check_changes_neither_the_record_nor_the_document() {
    let setup = Setup::new();
    let before = (
        setup.record(),
        setup.document.generated(setup.id).unwrap().frame,
    );
    let _ = plain(&setup);
    let (ink, filled) = ink_of(
        &Fill {
            enabled: true,
            ..Fill::default()
        },
        &Stroke::default(),
        None,
        Affine::IDENTITY,
        Color::WHITE,
    );
    assert!(filled);
    let (ground, _) = ground_of(&setup.record(), None);
    let request = request_of(&setup.record(), &ink, ground, Conditions::default()).unwrap();
    let _ = run(&request);
    assert_eq!(before.0, setup.record());
    assert_eq!(before.1, setup.document.generated(setup.id).unwrap().frame);
}

#[test]
fn the_ground_is_the_background_part_else_the_document_background_else_white() {
    let setup = Setup::new();
    let record = setup.record();
    assert_eq!(
        ground_of(&record, None),
        (Color::WHITE, GroundSource::White)
    );
    let paper = Color {
        r: 240,
        g: 230,
        b: 200,
    };
    assert_eq!(
        ground_of(&record, Some(paper)),
        (paper, GroundSource::Document)
    );
    setup.set("background", ParamValue::Switch(true));
    setup.set(
        "background_colour",
        ParamValue::Colour(Color { r: 1, g: 2, b: 3 }),
    );
    assert_eq!(
        ground_of(&setup.record(), Some(paper)),
        (Color { r: 1, g: 2, b: 3 }, GroundSource::Background)
    );
}

#[test]
fn a_code_without_a_fill_is_tested_in_its_line_colour_and_a_translucent_fill_lies_over_the_ground()
{
    let off = Fill {
        enabled: false,
        ..Fill::default()
    };
    let line = Stroke {
        enabled: true,
        color: Color {
            r: 10,
            g: 20,
            b: 30,
        },
        ..Stroke::default()
    };
    let none = Stroke {
        enabled: false,
        ..Stroke::default()
    };
    assert_eq!(
        ink_of(&off, &line, None, Affine::IDENTITY, Color::WHITE),
        (
            Ink::Solid(Color {
                r: 10,
                g: 20,
                b: 30
            }),
            false
        )
    );
    assert_eq!(
        ink_of(&off, &none, None, Affine::IDENTITY, Color::WHITE),
        (Ink::Solid(Color::WHITE), false)
    );
    let half = Fill {
        enabled: true,
        opacity: curvyo_document_core::Opacity::new(0.5).unwrap(),
        ..Fill::default()
    };
    assert_eq!(
        ink_of(&half, &none, None, Affine::IDENTITY, Color::WHITE),
        (
            Ink::Solid(Color {
                r: 127,
                g: 127,
                b: 127
            }),
            true
        )
    );
}

#[test]
fn a_code_drawn_as_outlines_says_so_in_encoding_valid() {
    let setup = Setup::new();
    let (view, record) = (setup.view(), setup.record());
    let c = checks(
        &CodeFacts {
            view: &view,
            record: &record,
            ink: &Ink::Solid(BLACK),
            filled: false,
            ground: (Color::WHITE, GroundSource::Document),
            placement: Placement::Drawing,
            scan: ScanState::NeverRun,
        },
        Conditions::default(),
    );
    assert!(has(&c.encoding, "no_fill"));
    assert!(!has(&plain(&setup).encoding, "no_fill"));
}
