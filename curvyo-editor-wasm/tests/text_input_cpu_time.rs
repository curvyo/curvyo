//! What one typed character costs the session, per phase, in thread CPU time
//! (`docs/guides/editor-performance.md`, "Text input"): the sink's message, the reads the host
//! makes after every key, and the frame that draws the character. The budgets run with the
//! nightly budget binary; the table is `#[ignore]`d and prints every case:
//!
//! ```text
//! cargo test --release -p curvyo-editor-wasm --test budget text_input_cpu_time:: -- --ignored --nocapture
//! ```
//!
//! `CURVYO_PERF_FILE` adds a row typed into that project.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    missing_docs
)]

mod cpu_time;

use std::path::PathBuf;
use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{FontKind, Point};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_ui_core::{FontBlock, TextInput};

const fn budget(native_us: u64) -> Duration {
    Duration::from_micros(if cfg!(debug_assertions) {
        12 * native_us
    } else {
        native_us
    })
}

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts")
}

/// The included faces as the host lists them.
fn included_faces() -> Vec<(String, String, String, u32, FontKind)> {
    let index: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fonts_dir().join("index.json")).unwrap())
            .unwrap();
    index["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let kind = if f["kind"] == "single_line" {
                FontKind::SingleLine
            } else {
                FontKind::Outline
            };
            (
                f["file"].as_str().unwrap().to_owned(),
                f["family"].as_str().unwrap().to_owned(),
                f["style"].as_str().unwrap().to_owned(),
                0,
                kind,
            )
        })
        .collect()
}

/// Hands in every face the session asks for.
fn load(session: &mut Session) {
    for file in session.wanted_font_files() {
        if let Ok(bytes) = std::fs::read(fonts_dir().join(&file)) {
            let _ = session.add_font_file(&file, &bytes);
        }
    }
}

/// The lists a desktop host hands in: the included faces and `system` system faces, never loaded.
fn with_fonts(mut session: Session, system: u32) -> Session {
    session.resize_viewport(1600.0, 1000.0);
    session.set_font_list_with_kinds(FontBlock::Included, included_faces(), Vec::new());
    let listed = (0..system)
        .map(|n| {
            (
                format!("/usr/share/fonts/family-{}/face-{n}.ttf", n / 4),
                format!("System Family {}", n / 4),
                ["Regular", "Italic", "Bold", "Bold Italic"][n as usize % 4].to_owned(),
                0,
            )
        })
        .collect();
    session.set_font_list(FontBlock::System, listed, Vec::new());
    load(&mut session);
    session
}

/// A project file opened as the app opens it, with the host's font lists.
fn opened(bytes: &[u8], system: u32) -> Session {
    let mut session = Session::open(2, bytes).unwrap();
    session.show_default_view();
    with_fonts(session, system)
}

fn click(session: &mut Session, at: Point) {
    session.pointer_hover(at, false, false);
    session.pointer_down(at, false);
    session.pointer_up(at, false, false);
}

/// The face named `family` picked for the next text.
fn pick(session: &mut Session, family: &str) {
    let tab: serde_json::Value = serde_json::from_str(&session.fonts_tab_json()).unwrap();
    let index = tab["faces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["family"] == family && f["style"] == "Regular")
        .or_else(|| {
            tab["faces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["family"] == family)
        })
        .and_then(|f| f["index"].as_u64())
        .unwrap_or_else(|| panic!("{family} is listed"));
    session.pick_font(usize::try_from(index).unwrap());
    load(session);
}

/// One frame as the host draws it.
fn frame(session: &mut Session) -> usize {
    let mut list = session.frame_draw_list();
    let _ = session.frame_images(&mut list);
    list.triangle_count()
}

/// The reads `useText` makes after every message of the sink, and the one read of the editor's
/// sync that walks the document (the Parameters row of a sketch clone).
fn host_sync(session: &Session) -> usize {
    let row = session.sketch_instance_json().len();
    let wanted = session.wanted_font_files().len();
    let bar = session.text_bar();
    let tab = session.fonts_tab_json().len();
    let subject = session.glyph_subject_json().len();
    let marks = session.missing_font_marks().len();
    let caret = usize::from(session.text_caret_screen_point().is_some());
    let sink = session.text_sink_state().map_or(0, |(s, ..)| s.len());
    row + wanted + bar.sample.len() + tab + subject + marks + caret + sink
}

/// The CPU time of the three phases of one key, summed over the typed characters.
#[derive(Default, Clone, Copy)]
struct Phases {
    input: Duration,
    sync: Duration,
    frame: Duration,
    worst: Duration,
    keys: u32,
}

impl Phases {
    fn per_key(&self) -> (Duration, Duration, Duration) {
        (
            self.input / self.keys,
            self.sync / self.keys,
            self.frame / self.keys,
        )
    }

    fn mean(&self) -> Duration {
        (self.input + self.sync + self.frame) / self.keys
    }
}

/// Types `typed` into the text in edit mode, a key at a time, as the host does.
fn type_keys(session: &mut Session, typed: &str) -> Phases {
    assert!(session.text_editing(), "a text is in edit mode");
    let _ = host_sync(session);
    let _ = frame(session);
    let mut phases = Phases::default();
    for c in typed.chars() {
        let ((), input) = cpu_time_of(|| {
            session.text_input(TextInput::Insert(c.to_string()));
        });
        let (_, sync) = cpu_time_of(|| host_sync(session));
        let (triangles, drawn) = cpu_time_of(|| frame(session));
        assert!(triangles > 0);
        phases.input += input;
        phases.sync += sync;
        phases.frame += drawn;
        phases.worst = phases.worst.max(input + sync + drawn);
        phases.keys += 1;
    }
    phases
}

const TYPED: &str = "The quick brown fox jumps over.";
const LINE: &str = "AVATAR Toffee: the office waffle flavour fits five fine fjords. ";

/// A new text of `string` in `family`, in edit mode with the caret at its end.
fn editing(session: &mut Session, family: &str, string: &str, at: Point) {
    pick(session, family);
    session.set_tool(Tool::Text);
    click(session, at);
    if !string.is_empty() {
        session.text_input(TextInput::Insert(string.to_owned()));
    }
    load(session);
}

fn long(chars: usize) -> String {
    LINE.chars().cycle().take(chars).collect()
}

fn lines(count: usize) -> String {
    (0..count)
        .map(|n| format!("Line {n} of the patch list"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text typed in `scene`, committed, put on a circle and opened again.
fn on_a_path(session: &mut Session, string: &str) {
    session.set_tool(Tool::Ellipse);
    session.pointer_hover(Point::new(50.0, 50.0), false, false);
    session.pointer_down(Point::new(50.0, 50.0), false);
    session.pointer_hover(Point::new(150.0, 150.0), false, false);
    session.pointer_up(Point::new(150.0, 150.0), false, false);
    editing(session, "Source Sans 3", string, Point::new(100.0, 260.0));
    session.escape();
    session.set_tool(Tool::Select);
    click(session, Point::new(105.0, 257.0));
    assert_eq!(session.selected_object_count(), 1, "the text is selected");
    let _ = session.text_path_press();
    session.pointer_hover(Point::new(150.0, 100.0), false, false);
    click(session, Point::new(150.0, 100.0));
    assert_eq!(
        session.text_path_view().on_path,
        1,
        "the text is on the path"
    );
    session.key_down(KeyInput {
        key: "Enter",
        ..KeyInput::default()
    });
    load(session);
}

fn row(name: &str, phases: &Phases) {
    let (input, sync, drawn) = phases.per_key();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    println!(
        "| {name} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
        ms(input),
        ms(sync),
        ms(drawn),
        ms(phases.mean()),
        ms(phases.worst),
    );
}

/// The table of the guide: every case, per phase.
#[test]
#[ignore = "prints the table of docs/guides/editor-performance.md, Text input"]
fn text_input_table() {
    println!("| Case | Message | Host reads | Frame | Key, mean | Key, worst |");
    println!("|---|---|---|---|---|---|");
    let texts: [(&str, String); 4] = [
        ("new text", String::new()),
        ("250 characters, one line", long(250)),
        ("500 characters, one line", long(500)),
        ("40 lines, 1 000 characters", lines(40)),
    ];
    for family in ["Source Sans 3", "Great Vibes", "EMS Readability"] {
        for (name, string) in &texts {
            let mut session = with_fonts(Session::new(1), 0);
            editing(&mut session, family, string, Point::new(10.0, 20.0));
            row(
                &format!("{family}, {name}"),
                &type_keys(&mut session, TYPED),
            );
        }
    }
    let mut session = with_fonts(Session::new(1), 2_000);
    editing(
        &mut session,
        "Source Sans 3",
        &long(250),
        Point::new(10.0, 20.0),
    );
    row(
        "Source Sans 3, 250 characters, 2 000 system faces listed",
        &type_keys(&mut session, TYPED),
    );
    let mut session = with_fonts(Session::new(1), 0);
    on_a_path(&mut session, &long(120));
    row(
        "Source Sans 3, 120 characters on a circle",
        &type_keys(&mut session, TYPED),
    );
    let mut session = opened(&super::large_project_cpu_time::project_filled(), 0);
    editing(
        &mut session,
        "Source Sans 3",
        &long(250),
        Point::new(30.0, 60.0),
    );
    row(
        "Source Sans 3, 250 characters, generated large project",
        &type_keys(&mut session, TYPED),
    );
    if let Ok(file) = std::env::var("CURVYO_PERF_FILE") {
        let mut session = opened(&std::fs::read(file).unwrap(), 2_000);
        let centre = session.view().screen_to_document(800.0, 500.0);
        editing(&mut session, "Source Sans 3", &long(250), centre);
        row(
            "Source Sans 3, 250 characters, CURVYO_PERF_FILE, 2 000 system faces",
            &type_keys(&mut session, TYPED),
        );
    }
}

/// One case typed for a long time, for stack sampling: `CURVYO_PERF_FILE` (else the generated
/// large project), `CURVYO_PERF_STEPS` keys (default 300).
#[test]
#[ignore = "a long run of one case for stack sampling"]
fn text_input_long_run() {
    let bytes = std::env::var("CURVYO_PERF_FILE").map_or_else(
        |_| super::large_project_cpu_time::project_filled(),
        |file| std::fs::read(file).unwrap(),
    );
    let steps: usize = std::env::var("CURVYO_PERF_STEPS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    let mut session = opened(&bytes, 2_000);
    let centre = session.view().screen_to_document(800.0, 500.0);
    editing(&mut session, "Source Sans 3", &long(250), centre);
    let typed: String = TYPED.chars().cycle().take(steps).collect();
    row("long run", &type_keys(&mut session, &typed));
}

/// Prints one measurement and notes it when it is over its budget.
fn report(over: &mut Vec<String>, name: &str, took: Duration, limit: Duration) {
    println!("{name}: {took:?} (budget {limit:?})");
    if took > limit {
        over.push(format!("{name} took {took:?}, the budget is {limit:?}"));
    }
}

/// A typed character, its host reads and its frame, mean of 31 keys (native release; measured
/// 2026-12-06 without LTO: 2.3 ms on 250 characters, 0.9 ms of host reads with 2 000 system
/// faces listed where it was 6 ms, 5 ms in the generated large project, of which 0.4 ms of host
/// reads where a read of every object made it 10 ms and more).
#[test]
fn a_typed_character_stays_within_its_budget() {
    let mut over = Vec::new();

    let mut session = with_fonts(Session::new(1), 0);
    editing(
        &mut session,
        "Source Sans 3",
        &long(250),
        Point::new(10.0, 20.0),
    );
    let phases = type_keys(&mut session, TYPED);
    report(
        &mut over,
        "a key on 250 characters",
        phases.mean(),
        budget(10_000),
    );

    let mut session = with_fonts(Session::new(1), 2_000);
    editing(
        &mut session,
        "Source Sans 3",
        &long(250),
        Point::new(10.0, 20.0),
    );
    let phases = type_keys(&mut session, TYPED);
    report(
        &mut over,
        "the host reads of a key, 2 000 system faces listed",
        phases.per_key().1,
        budget(3_000),
    );

    let mut session = opened(&super::large_project_cpu_time::project_filled(), 0);
    editing(
        &mut session,
        "Source Sans 3",
        &long(250),
        Point::new(30.0, 60.0),
    );
    let phases = type_keys(&mut session, TYPED);
    report(
        &mut over,
        "the host reads of a key in the generated large project",
        phases.per_key().1,
        budget(2_000),
    );
    report(
        &mut over,
        "a key on 250 characters in the generated large project",
        phases.mean(),
        budget(25_000),
    );

    assert!(over.is_empty(), "{}", over.join("; "));
}
