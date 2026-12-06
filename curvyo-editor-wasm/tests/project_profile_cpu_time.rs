//! The interaction timings of a real project, one table (`docs/guides/editor-performance.md`).
//! `#[ignore]`d: it opens the `.curvyo` file named by `CURVYO_PERF_FILE`, which is never in the
//! repository. Release build, thread CPU time:
//!
//! ```text
//! CURVYO_PERF_FILE=/path/to/project.curvyo cargo test --release -p curvyo-editor-wasm --test budget project_profile_cpu_time:: -- --ignored --nocapture
//! ```
//!
//! The object regions are those of the customer's `patches.curvyo` of 2026-12-05; on another
//! file the "selected N objects" lines say what each selection caught.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::too_many_lines,
    clippy::type_complexity,
    clippy::similar_names,
    clippy::many_single_char_names,
    clippy::manual_midpoint,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{Point, unpack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_ui_core::object_bounds;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn key(k: &str, ctrl: bool) -> KeyInput<'_> {
    KeyInput {
        key: k,
        ctrl,
        ..KeyInput::default()
    }
}

fn frame(s: &mut Session) -> (Duration, usize, usize) {
    let (r, t) = cpu_time_of(|| {
        let mut l = s.frame_draw_list();
        let _ = s.frame_images(&mut l);
        (l.triangle_count(), l.layers().len())
    });
    (t, r.0, r.1)
}

#[derive(Clone, Copy, Debug)]
enum Sel {
    Small,
    Heavy,
    Region,
    All,
}

fn load() -> Vec<u8> {
    std::fs::read(std::env::var("CURVYO_PERF_FILE").unwrap()).unwrap()
}

fn opened(bytes: &[u8], zoom_out: bool) -> Session {
    let mut s = Session::open(2, bytes).unwrap();
    s.show_default_view();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 1000.0);
    if zoom_out {
        s.restore_view_text("0.45 0 190");
    }
    s
}

fn leaf_bounds(bytes: &[u8]) -> Vec<(Point, Point)> {
    let doc = unpack(99, bytes).unwrap();
    doc.object_ids()
        .into_iter()
        .map(|id| object_bounds(&doc.object(id).unwrap()))
        .collect()
}

fn select(s: &mut Session, sel: Sel, leaves: &[(Point, Point)]) -> (Point, Point) {
    let region = match sel {
        Sel::Small => (pt(-139.0, 308.0), pt(-77.0, 340.0)),
        Sel::Heavy => (pt(-366.0, 172.0), pt(-297.0, 249.0)),
        Sel::Region => (pt(-250.0, 150.0), pt(-50.0, 300.0)),
        Sel::All => (pt(-1000.0, -1000.0), pt(1000.0, 1000.0)),
    };
    if let Sel::All = sel {
        s.key_down(key("a", true));
    } else {
        let (a, b) = region;
        s.pointer_hover(a, false, false);
        s.pointer_down(a, false);
        s.pointer_hover(b, false, false);
        s.pointer_up(b, false, false);
    }
    let inside: Vec<_> = leaves
        .iter()
        .filter(|(lo, hi)| {
            lo.x >= region.0.x && lo.y >= region.0.y && hi.x <= region.1.x && hi.y <= region.1.y
        })
        .collect();
    let lo = pt(
        inside.iter().map(|b| b.0.x).fold(f64::MAX, f64::min),
        inside.iter().map(|b| b.0.y).fold(f64::MAX, f64::min),
    );
    let hi = pt(
        inside.iter().map(|b| b.1.x).fold(f64::MIN, f64::max),
        inside.iter().map(|b| b.1.y).fold(f64::MIN, f64::max),
    );
    println!(
        "  selected {} objects (leaves in region {}), box {:.0},{:.0}-{:.0},{:.0}",
        s.selected_object_count(),
        inside.len(),
        lo.x,
        lo.y,
        hi.x,
        hi.y
    );
    (lo, hi)
}

fn avg(v: &[Duration]) -> Duration {
    v.iter().sum::<Duration>() / u32::try_from(v.len()).unwrap()
}

fn gesture(bytes: &[u8], leaves: &[(Point, Point)], sel: Sel, zoom_out: bool, g: &str) {
    let mut s = opened(bytes, zoom_out);
    let (lo, hi) = select(&mut s, sel, leaves);
    let k = s.view().scale();
    let centre = pt((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
    let (rest, tris, layers) = frame(&mut s);
    let (rest2, ..) = frame(&mut s);
    let (from, delta): (Point, Box<dyn Fn(f64) -> Point>) = match g {
        "move" => (
            centre,
            Box::new(move |t| pt(centre.x + 12.0 * t, centre.y + 7.0 * t)),
        ),
        "scale" => (hi, Box::new(move |t| pt(hi.x + 15.0 * t, hi.y + 9.0 * t))),
        "rotate" => {
            let d = 32.0 / std::f64::consts::SQRT_2 / k;
            let f = pt(hi.x + d, hi.y + d);
            (f, Box::new(move |t| pt(f.x + 25.0 * t, f.y - 10.0 * t)))
        }
        _ => (centre, Box::new(move |_| centre)),
    };
    let mut row = (
        Duration::ZERO,
        Vec::new(),
        Vec::new(),
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
    );
    if g == "nudge" {
        let (_, t_key) = cpu_time_of(|| s.key_down(key("ArrowRight", false)));
        let (t_frame, ..) = frame(&mut s);
        let (t_frame2, ..) = frame(&mut s);
        let (_, t_undo) = cpu_time_of(|| s.undo());
        let (t_after_undo, ..) = frame(&mut s);
        println!(
            "{sel:?} zoom_out={zoom_out} nudge: rest {:.1}/{:.1} ms ({tris} tri, {layers} layers) | key {:.1} | frame after {:.1} | 2nd {:.1} | undo {:.1} | frame after undo {:.1}",
            ms(rest),
            ms(rest2),
            ms(t_key),
            ms(t_frame),
            ms(t_frame2),
            ms(t_undo),
            ms(t_after_undo)
        );
        return;
    }
    s.pointer_hover(from, false, false);
    let cursor = s.cursor_hint();
    let ((), t_down) = cpu_time_of(|| s.pointer_down(from, false));
    row.3 = t_down;
    let mut tri_drag = 0;
    for i in 1..=8 {
        let to = delta(f64::from(i));
        let ((), th) = cpu_time_of(|| s.pointer_hover(to, false, false));
        let (tf, tr, _) = frame(&mut s);
        tri_drag = tr;
        row.1.push(th);
        row.2.push(tf);
    }
    let to = delta(8.0);
    let ((), t_up) = cpu_time_of(|| s.pointer_up(to, false, false));
    row.4 = t_up;
    let (t_after, ..) = frame(&mut s);
    let (t_after2, ..) = frame(&mut s);
    let (_, t_undo) = cpu_time_of(|| s.undo());
    let (t_after_undo, ..) = frame(&mut s);
    println!(
        "{sel:?} zoom_out={zoom_out} {g} [{cursor}]: rest {:.1}/{:.1} ({tris} tri,{layers} lay) | down {:.1} | hover {:.1} | drag frame {:.1} ({tri_drag} tri) | up {:.1} | frame after up {:.1}/{:.1} | undo {:.1} + frame {:.1} | undo_len {}",
        ms(rest),
        ms(rest2),
        ms(row.3),
        ms(avg(&row.1)),
        ms(avg(&row.2)),
        ms(row.4),
        ms(t_after),
        ms(t_after2),
        ms(t_undo),
        ms(t_after_undo),
        s.undo_len()
    );
}

#[test]
#[ignore = "needs CURVYO_PERF_FILE"]
fn interactions() {
    let bytes = load();
    let leaves = leaf_bounds(&bytes);
    for zoom_out in [false, true] {
        for sel in [Sel::Small, Sel::Heavy, Sel::Region, Sel::All] {
            for g in ["move", "scale", "rotate", "nudge"] {
                gesture(&bytes, &leaves, sel, zoom_out, g);
            }
        }
    }
}

/// `steps` pointer moves from `from` by `step` each, a frame after each: the average CPU time
/// of the move and of the frame, and the last frame's triangles.
fn follow(s: &mut Session, from: Point, step: (f64, f64), steps: u32) -> (f64, f64, usize) {
    let (mut moves, mut frames, mut tris) = (Duration::ZERO, Duration::ZERO, 0);
    for i in 1..=steps {
        let to = pt(
            from.x + step.0 * f64::from(i),
            from.y + step.1 * f64::from(i),
        );
        let ((), t) = cpu_time_of(|| s.pointer_hover(to, false, false));
        let (f, tr, _) = frame(s);
        moves += t;
        frames += f;
        tris = tr;
    }
    (ms(moves / steps), ms(frames / steps), tris)
}

/// Everything that follows the pointer, per pointer move and frame: hover, drag, marquee, pan,
/// the Node tool's hover and node drag (`docs/guides/editor-performance.md`, "Pointer latency").
#[test]
#[ignore = "needs CURVYO_PERF_FILE"]
fn pointer_following() {
    let bytes = load();
    let leaves = leaf_bounds(&bytes);
    let steps: u32 = std::env::var("CURVYO_PERF_STEPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let only = std::env::var("CURVYO_PERF_ONLY").unwrap_or_default();
    let run = |name: &str| only.is_empty() || only == name;
    // `CURVYO_PERF_SEL=Heavy` keeps one selection, `CURVYO_PERF_ZOOM=out` (or `in`) one zoom.
    let only_sel = std::env::var("CURVYO_PERF_SEL").unwrap_or_default();
    let with_sel = |sel: Sel| only_sel.is_empty() || only_sel == format!("{sel:?}");
    let only_zoom = std::env::var("CURVYO_PERF_ZOOM").unwrap_or_default();
    let line = |name: &str, zoom_out: bool, r: (f64, f64, usize)| {
        println!(
            "{name} zoom_out={zoom_out}: move {:.2} ms | frame {:.2} ms | {} tri",
            r.0, r.1, r.2
        );
    };
    // The outline with the most nodes and one of its nodes.
    let doc = unpack(98, &bytes).unwrap();
    let heavy = doc
        .object_ids()
        .into_iter()
        .filter_map(|id| match doc.object(id).unwrap() {
            curvyo_document_core::ObjectSnapshot::Path(path) => Some(path),
            _ => None,
        })
        .max_by_key(|path| path.anchors.len())
        .unwrap();
    let node = heavy.anchors[0].point;
    println!("heaviest path: {} nodes", heavy.anchors.len());
    for zoom_out in [false, true] {
        if !only_zoom.is_empty() && (only_zoom == "out") != zoom_out {
            continue;
        }
        let k = opened(&bytes, zoom_out).view().scale();
        let px = 1.0 / k;
        if run("hover") {
            let mut s = opened(&bytes, zoom_out);
            let _ = frame(&mut s);
            let from = s.screen_to_document(300.0, 300.0);
            line(
                "hover, nothing selected",
                zoom_out,
                follow(&mut s, from, (9.0 * px, 5.0 * px), steps),
            );
        }
        if run("hover-selected") {
            let mut s = opened(&bytes, zoom_out);
            select(&mut s, Sel::Heavy, &leaves);
            let _ = frame(&mut s);
            let from = s.screen_to_document(300.0, 300.0);
            line(
                "hover, heavy selected",
                zoom_out,
                follow(&mut s, from, (9.0 * px, 5.0 * px), steps),
            );
        }
        if run("hover-all") {
            let mut s = opened(&bytes, zoom_out);
            select(&mut s, Sel::All, &leaves);
            let _ = frame(&mut s);
            let from = s.screen_to_document(300.0, 300.0);
            line(
                "hover, everything selected",
                zoom_out,
                follow(&mut s, from, (9.0 * px, 5.0 * px), steps),
            );
        }
        // A press and a release in place (a click on the selection), again and again.
        for sel in [Sel::Small, Sel::Heavy, Sel::All] {
            if !run("press") || !with_sel(sel) {
                continue;
            }
            let mut s = opened(&bytes, zoom_out);
            let (lo, hi) = select(&mut s, sel, &leaves);
            let _ = frame(&mut s);
            let centre = pt((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
            s.pointer_hover(centre, false, false);
            let (mut downs, mut firsts) = (Duration::ZERO, Duration::ZERO);
            for _ in 0..steps {
                let ((), down) = cpu_time_of(|| s.pointer_down(centre, false));
                // The first move past the dead zone, where the drag starts to snap.
                let to = pt(centre.x + 8.0 * px, centre.y + 6.0 * px);
                let ((), first) = cpu_time_of(|| {
                    s.pointer_hover(to, false, false);
                    let _ = frame(&mut s);
                });
                s.escape();
                s.pointer_up(to, false, false);
                s.pointer_hover(centre, false, false);
                let _ = frame(&mut s);
                downs += down;
                firsts += first;
            }
            println!(
                "press {sel:?} zoom_out={zoom_out}: down {:.2} ms | first move and frame {:.2} ms",
                ms(downs / steps),
                ms(firsts / steps)
            );
        }
        for sel in [Sel::Small, Sel::Heavy, Sel::All] {
            if !run("move") || !with_sel(sel) {
                continue;
            }
            let mut s = opened(&bytes, zoom_out);
            let (lo, hi) = select(&mut s, sel, &leaves);
            let _ = frame(&mut s);
            let centre = pt((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
            s.pointer_hover(centre, false, false);
            let ((), down) = cpu_time_of(|| s.pointer_down(centre, false));
            let r = follow(&mut s, centre, (3.0 * px, 2.0 * px), steps);
            println!("  down {:.1} ms, cursor {}", ms(down), s.cursor_hint());
            line(&format!("move {sel:?}"), zoom_out, r);
            let end = pt(
                centre.x + 3.0 * px * f64::from(steps),
                centre.y + 2.0 * px * f64::from(steps),
            );
            let ((), up) = cpu_time_of(|| s.pointer_up(end, false, false));
            println!("  up {:.1} ms, undo_len {}", ms(up), s.undo_len());
        }
        if run("scale") {
            let mut s = opened(&bytes, zoom_out);
            let (_, hi) = select(&mut s, Sel::Heavy, &leaves);
            let _ = frame(&mut s);
            s.pointer_hover(hi, false, false);
            s.pointer_down(hi, false);
            line(
                "scale Heavy",
                zoom_out,
                follow(&mut s, hi, (3.0 * px, 2.0 * px), steps),
            );
            s.escape();
        }
        if run("marquee") {
            let mut s = opened(&bytes, zoom_out);
            let _ = frame(&mut s);
            let from = s.screen_to_document(5.0, 5.0);
            s.pointer_hover(from, false, false);
            s.pointer_down(from, false);
            line(
                "marquee",
                zoom_out,
                follow(&mut s, from, (20.0 * px, 12.0 * px), steps),
            );
            s.escape();
        }
        if run("pan") {
            let mut s = opened(&bytes, zoom_out);
            let _ = frame(&mut s);
            s.begin_pan(800.0, 500.0);
            let (mut moves, mut frames, mut tris) = (Duration::ZERO, Duration::ZERO, 0);
            for i in 1..=steps {
                let ((), t) = cpu_time_of(|| {
                    s.pan_to(800.0 + 4.0 * f64::from(i), 500.0 + 2.0 * f64::from(i));
                });
                let (f, tr, _) = frame(&mut s);
                moves += t;
                frames += f;
                tris = tr;
            }
            s.end_pan();
            line(
                "pan",
                zoom_out,
                (ms(moves / steps), ms(frames / steps), tris),
            );
        }
        if run("node") {
            let mut s = opened(&bytes, zoom_out);
            select(&mut s, Sel::Heavy, &leaves);
            s.set_tool(Tool::Node);
            let _ = frame(&mut s);
            let from = pt(node.x + 30.0 * px, node.y + 30.0 * px);
            line(
                "node tool hover",
                zoom_out,
                follow(&mut s, from, (3.0 * px, 2.0 * px), steps),
            );
            s.pointer_hover(node, false, false);
            let ((), down) = cpu_time_of(|| s.pointer_down(node, false));
            let r = follow(&mut s, node, (2.0 * px, 1.0 * px), steps);
            println!("  down {:.1} ms", ms(down));
            line("node drag", zoom_out, r);
            let end = pt(
                node.x + 2.0 * px * f64::from(steps),
                node.y + px * f64::from(steps),
            );
            let ((), up) = cpu_time_of(|| s.pointer_up(end, false, false));
            println!("  up {:.1} ms, undo_len {}", ms(up), s.undo_len());
        }
    }
}
