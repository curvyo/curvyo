//! `specs/0169` criteria 6, 8, 13, 14, 23 and 24: the `connector.toml` the app writes for each
//! combination of settings (goldens in `fixtures/config/launch_0169/`, shared with the frontend's
//! browser template) and what the settings refuse.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_connector_core::{LocalSettings, SettingsIssue};
use curvyo_connector_io::config_file;

/// The name the goldens give a fresh file.
const PROFILE_NAME: &str = "Diode laser";

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config/launch_0169")
}

fn cases() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".settings.json").map(str::to_owned))
        .collect();
    names.sort();
    names
}

fn settings(case: &str) -> LocalSettings {
    let text = std::fs::read_to_string(dir().join(format!("{case}.settings.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn each_settings_combination_writes_its_golden_file() {
    let names: Vec<String> = cases()
        .into_iter()
        .filter(|n| !n.starts_with("bad_"))
        .collect();
    assert!(names.len() >= 4, "{names:?}");
    for case in names {
        let s = settings(&case);
        assert_eq!(s.issue(), None, "{case}");
        let config = s.apply(None, PROFILE_NAME);
        let text = config_file::to_text(&config);
        let golden = std::fs::read_to_string(dir().join(format!("{case}.toml"))).unwrap();
        assert_eq!(text, golden, "{case}");
        // The connector's own reader takes what the app wrote, and gives the settings back.
        let read = config_file::parse(&text).unwrap();
        assert_eq!(LocalSettings::from_config(&read), s, "{case}");
    }
}

#[test]
fn a_refused_setting_has_its_issue_and_words() {
    let mut seen = 0;
    for case in cases().into_iter().filter(|n| n.starts_with("bad_")) {
        let s = settings(&case);
        let expected = std::fs::read_to_string(dir().join(format!("{case}.issue.txt"))).unwrap();
        let issue = s
            .issue()
            .unwrap_or_else(|| panic!("{case}: nothing refused"));
        assert_eq!(
            format!(
                "{issue:?}: {} / {}",
                issue.range_text(),
                issue.start_cause()
            ),
            expected.trim_end(),
            "{case}"
        );
        seen += 1;
    }
    assert!(seen >= 4);
    assert_eq!(
        LocalSettings::default().issue(),
        None::<SettingsIssue>,
        "the defaults are fine"
    );
}
