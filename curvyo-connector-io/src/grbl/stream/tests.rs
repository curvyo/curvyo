use super::*;

fn lines(text: &[&str]) -> Vec<String> {
    text.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn lines_go_out_as_they_fit_and_never_while_held() {
    let long = "G1X".to_owned() + &"1".repeat(56); // 60 bytes with the newline
    let mut stream = Stream::new(vec![long.clone(), long.clone(), long], Duration::ZERO);
    let mut out = Vec::new();
    stream.fill(0, &mut out);
    assert_eq!(out.len(), 120);
    assert_eq!(stream.answer(), Some(1));
    stream.hold = Hold::Requested(Some(Duration::from_secs(2)));
    out.clear();
    stream.fill(0, &mut out);
    assert!(out.is_empty());
    stream.hold = Hold::Running;
    stream.fill(0, &mut out);
    assert_eq!(out.len(), 60);
}

#[test]
fn a_system_line_goes_alone() {
    let mut stream = Stream::new(lines(&["$H", "", "G0X0", "G1X1"]), Duration::ZERO);
    let mut out = Vec::new();
    stream.fill(0, &mut out);
    assert_eq!(out, b"$H\n");
    assert!(stream.system_in_flight());
    assert!(stream.homing());
    stream.fill(0, &mut out);
    assert_eq!(out, b"$H\n");
    assert_eq!(stream.answer(), Some(1));
    assert!(!stream.homing());
    stream.fill(0, &mut out);
    assert_eq!(out, b"$H\nG0X0\nG1X1\n");
    assert_eq!(
        stream.answered(),
        2,
        "the empty line counts once line 1 is answered"
    );
    stream.answer();
    stream.answer();
    assert_eq!(stream.answered(), 4);
    assert!(stream.all_answered());
}

#[test]
fn a_tool_change_line_goes_alone_and_holds_what_follows_until_it_is_answered() {
    let mut stream = Stream::new(lines(&["G0X1", "T2 M6", "G1X5", "M5"]), Duration::ZERO);
    let mut out = Vec::new();
    stream.fill(0, &mut out);
    assert_eq!(
        out, b"G0X1\n",
        "the change waits until the line before it is answered"
    );
    stream.answer();
    stream.fill(0, &mut out);
    assert_eq!(out, b"G0X1\nT2 M6\n");
    stream.fill(0, &mut out);
    assert_eq!(
        out, b"G0X1\nT2 M6\n",
        "nothing behind it while it is in flight"
    );
    assert!(
        !stream.system_in_flight(),
        "it is no homing: a Stop holds first"
    );
    stream.answer();
    stream.fill(0, &mut out);
    assert_eq!(out, b"G0X1\nT2 M6\nG1X5\nM5\n");
}

#[test]
fn a_lone_t_line_before_the_m6_goes_alone_too() {
    let mut stream = Stream::new(lines(&["T2", "M6", "G1X5"]), Duration::ZERO);
    let mut out = Vec::new();
    stream.fill(0, &mut out);
    assert_eq!(out, b"T2\n");
    stream.answer();
    stream.fill(0, &mut out);
    assert_eq!(out, b"T2\nM6\n");
}

#[test]
fn only_dollar_h_in_flight_is_homing() {
    let mut stream = Stream::new(lines(&["$$", "$H"]), Duration::ZERO);
    let mut out = Vec::new();
    stream.fill(0, &mut out);
    assert!(stream.system_in_flight() && !stream.homing());
    stream.answer();
    stream.fill(0, &mut out);
    assert!(stream.homing());
}

#[test]
fn a_deferred_hold_writes_nothing_and_hands_over_once_after_homing() {
    let mut stream = Stream::new(lines(&["$H", "G0X0", "G1X1"]), Duration::ZERO);
    let mut out = Vec::new();
    stream.fill(0, &mut out);
    assert!(stream.homing());
    stream.hold = Hold::Deferred;
    assert!(!stream.send_deferred_hold(), "not while `$H` is in flight");
    stream.fill(0, &mut out);
    assert_eq!(out, b"$H\n");
    assert_eq!(stream.answer(), Some(1));
    stream.fill(0, &mut out);
    assert_eq!(out, b"$H\n", "nothing while deferred");
    assert!(stream.send_deferred_hold());
    assert_eq!(stream.hold, Hold::Requested(None));
    assert!(!stream.send_deferred_hold(), "exactly once");
    stream.fill(0, &mut out);
    assert_eq!(out, b"$H\n", "nothing while the hold is requested");
}

#[test]
fn a_restart_counts_from_its_line_and_its_entry_counts_none() {
    let mut stream = Stream::new_at(
        lines(&["M5", "G1X1F3000S0"]),
        lines(&["G1X2", "G1X3"]),
        11,
        Duration::ZERO,
    );
    let mut out = Vec::new();
    stream.fill(0, &mut out);
    assert_eq!(out, b"M5\nG1X1F3000S0\nG1X2\nG1X3\n");
    assert_eq!(stream.answered(), 10);
    assert_eq!(
        stream.answer(),
        Some(11),
        "an entry line is its restart line's"
    );
    assert!(!stream.entry_answered());
    stream.answer();
    assert!(stream.entry_answered());
    assert_eq!(stream.answered(), 10);
    assert_eq!(stream.answer(), Some(11));
    assert_eq!(stream.answered(), 11);
    assert_eq!(stream.answer(), Some(12));
    assert_eq!(stream.answered(), 12);
    assert!(stream.all_answered());
}

#[test]
fn the_time_excludes_the_hold() {
    let mut stream = Stream::new(lines(&["G0"]), Duration::ZERO);
    stream.tick(Duration::from_millis(500));
    stream.hold = Hold::Held {
        spindle_stopped: false,
    };
    stream.tick(Duration::from_millis(5_500));
    stream.hold = Hold::Running;
    stream.tick(Duration::from_millis(6_000));
    assert_eq!(stream.elapsed_ms(), 1_000);
}

#[test]
fn a_tool_hold_names_the_m6_line_it_stands_at() {
    let mut stream = Stream::new(
        lines(&["G21", "T1M6", "G1X1", "M5", "T12M6", "M60", "M6"]),
        Duration::ZERO,
    );
    assert_eq!(stream.begin_tool_hold(), "Tool change: T1");
    assert_eq!(stream.begin_tool_hold(), "Tool change: T12");
    assert_eq!(
        stream.begin_tool_hold(),
        "",
        "M6 alone names no tool; M60 is no change"
    );
    assert_eq!(stream.hold, Hold::Tool);
}

#[test]
fn a_looped_frame_drops_its_answered_laps_and_counts_on() {
    let lap = lines(&["G1X1", "G1X2", "G1X3"]);
    let mut stream = Stream::new(lap.clone(), Duration::ZERO);
    let mut out = Vec::new();
    for _ in 0..100 {
        stream.fill(0, &mut out);
        assert!(stream.all_written());
        while stream.answer().is_some() {}
        stream.append(lap.clone());
    }
    assert!(
        stream.held_lines() <= 2 * lap.len(),
        "{}",
        stream.held_lines()
    );
    stream.fill(0, &mut out);
    let answered = std::iter::from_fn(|| stream.answer()).last();
    assert_eq!(answered, Some(303), "the line count runs on across laps");
    assert!(stream.all_answered());
}
