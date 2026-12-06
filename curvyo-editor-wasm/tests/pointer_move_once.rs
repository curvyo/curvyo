//! `Session::pointer_move`, the host's pointer move, runs the hover once: with the modifiers the
//! session already holds it does not test the old pointer position again. Over scripted
//! gestures of the Select, Node, Rectangle and Pen tools it leaves the session as the two calls
//! it replaces do (`modifiers_changed`, then `pointer_hover`): the same frame, cursor, hints,
//! selection and undo length after every move (`docs/guides/editor-performance.md`, "Pointer
//! latency").

#![allow(clippy::unwrap_used, missing_docs)]

use std::fmt::Write as _;

use curvyo_editor_wasm::{Session, Tool};

/// Stroked closed curves in rows of ten, some filled, imported and fitted into 1 280 x 800.
fn session() -> Session {
    let mut paths = String::new();
    for i in 0..40 {
        let (x, y) = (20 + (i % 10) * 30, 20 + (i / 10) * 30);
        let fill = if i % 3 == 0 { "#c33" } else { "none" };
        write!(
            paths,
            r##"<path d="M{x} {y} c6 -8 12 -8 16 0 s-4 10 -16 8 s-4 -6 0 -8z" fill="{fill}" stroke="#000" stroke-width="0.6"/>"##
        )
        .unwrap();
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="340" height="160" viewBox="0 0 340 160">{paths}</svg>"#
    );
    let mut session = Session::new(1);
    session.resize_viewport(1280.0, 800.0);
    session.import_svg(svg.as_bytes(), "moves.svg").unwrap();
    session.fit_document();
    session.escape();
    session
}

/// One step of a gesture, in canvas pixels.
#[derive(Clone, Copy)]
enum Step {
    Tool(Tool),
    /// A move with Shift, Ctrl and Alt.
    Move(f64, f64, [bool; 3]),
    Down(f64, f64, bool),
    Up(f64, f64, [bool; 2]),
    SelectAll,
    Escape,
}

/// What the host reads after a pointer move.
fn state(session: &Session) -> impl PartialEq + std::fmt::Debug {
    (
        session.frame_draw_list(),
        session.cursor_hint(),
        session.handle_hint(),
        session.corner_hint_lines(),
        session.selected_object_count(),
        session.undo_len(),
        session.live_readout().map(|readout| readout.text),
    )
}

fn run(session: &mut Session, step: Step, once: bool) {
    let at = |session: &Session, x, y| session.screen_to_document(x, y);
    match step {
        Step::Tool(tool) => session.set_tool(tool),
        Step::Move(x, y, [shift, ctrl, alt]) => {
            let point = at(session, x, y);
            if once {
                session.pointer_move(point, shift, ctrl, alt);
            } else {
                session.modifiers_changed(shift, ctrl, alt);
                session.pointer_hover(point, shift, ctrl);
            }
        }
        Step::Down(x, y, shift) => {
            let point = at(session, x, y);
            session.modifiers_changed(shift, false, false);
            session.pointer_down(point, shift);
        }
        Step::Up(x, y, [shift, ctrl]) => {
            let point = at(session, x, y);
            session.modifiers_changed(shift, ctrl, false);
            session.pointer_up(point, shift, ctrl);
        }
        Step::SelectAll => {
            session.key_down(curvyo_editor_wasm::KeyInput {
                key: "a",
                ctrl: true,
                ..curvyo_editor_wasm::KeyInput::default()
            });
        }
        Step::Escape => {
            session.escape();
        }
    }
}

/// Moves from `from` by `step` each, with `keys(i)` held at move `i`.
fn moves(from: (f64, f64), step: (f64, f64), count: u32, keys: fn(u32) -> [bool; 3]) -> Vec<Step> {
    (1..=count)
        .map(|i| {
            Step::Move(
                from.0 + step.0 * f64::from(i),
                from.1 + step.1 * f64::from(i),
                keys(i),
            )
        })
        .collect()
}

const NONE: fn(u32) -> [bool; 3] = |_| [false; 3];

fn script() -> Vec<Step> {
    // The first path's first node is at (20, 20) of 340 x 160, fitted into 1 280 x 800.
    let mut steps = vec![Step::Tool(Tool::Select)];
    // A hover across the rows, Shift and Alt coming and going.
    steps.extend(moves((60.0, 150.0), (23.0, 9.0), 40, |i| {
        [i % 7 == 3, i % 11 == 5, i % 13 == 6]
    }));
    // A press on a filled path, a move drag with Ctrl (copy) and Shift (axis lock) changing.
    steps.extend(moves((100.0, 140.0), (3.0, 2.0), 30, NONE));
    for (x, y) in [
        (190.0, 205.0),
        (200.0, 200.0),
        (420.0, 210.0),
        (640.0, 400.0),
    ] {
        steps.push(Step::Move(x, y, [false; 3]));
        steps.push(Step::Down(x, y, false));
        steps.extend(moves((x, y), (4.0, 3.0), 14, |i| {
            [i > 9, i % 5 == 4, false]
        }));
        steps.push(Step::Up(x + 56.0, y + 42.0, [false, false]));
        // The hover after the release: handles of the selection, the box, the rows again.
        steps.extend(moves((x + 56.0, y + 42.0), (-9.0, -5.0), 16, NONE));
    }
    // A marquee from the empty corner, Shift held half the way.
    steps.push(Step::Escape);
    steps.push(Step::Move(8.0, 8.0, [false; 3]));
    steps.push(Step::Down(8.0, 8.0, false));
    steps.extend(moves((8.0, 8.0), (30.0, 18.0), 20, |i| {
        [i > 10, false, false]
    }));
    steps.push(Step::Up(608.0, 368.0, [true, false]));
    // Everything selected: the group box and its handles under the pointer.
    steps.push(Step::SelectAll);
    steps.extend(moves((20.0, 20.0), (31.0, 19.0), 40, |i| {
        [i % 9 == 4, false, false]
    }));
    // The Node tool over the selection, then a rectangle drag with Shift and Ctrl, then the Pen.
    steps.push(Step::Tool(Tool::Node));
    steps.extend(moves((180.0, 190.0), (5.0, 3.0), 25, |i| {
        [i % 6 == 2, false, false]
    }));
    steps.push(Step::Tool(Tool::Rectangle));
    steps.push(Step::Move(700.0, 500.0, [false; 3]));
    steps.push(Step::Down(700.0, 500.0, false));
    steps.extend(moves((700.0, 500.0), (6.0, 4.0), 12, |i| {
        [i % 4 == 1, i > 6, false]
    }));
    steps.push(Step::Up(772.0, 548.0, [false, true]));
    steps.push(Step::Tool(Tool::Pen));
    steps.push(Step::Move(900.0, 600.0, [false; 3]));
    steps.push(Step::Down(900.0, 600.0, false));
    steps.push(Step::Up(900.0, 600.0, [false, false]));
    steps.extend(moves((900.0, 600.0), (7.0, -5.0), 12, |i| {
        [false, i % 3 == 0, false]
    }));
    steps.push(Step::Escape);
    steps
}

#[test]
fn a_pointer_move_leaves_the_session_as_modifiers_then_hover_do() {
    let (mut once, mut twice) = (session(), session());
    let mut moved = 0;
    for (index, step) in script().into_iter().enumerate() {
        run(&mut once, step, true);
        run(&mut twice, step, false);
        if matches!(step, Step::Move(..)) {
            moved += 1;
            assert_eq!(state(&once), state(&twice), "after step {index}");
        }
    }
    assert!(moved > 200);
    // The script changed the document: drags and created shapes are steps of the history.
    assert!(once.undo_len() >= 3, "undo length {}", once.undo_len());
    assert_eq!(state(&once), state(&twice));
}
