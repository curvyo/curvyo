//! The dialect table's spellings against `specs/t049-cnc-controllers` (criteria 3, 17, 18, 20, 21, 26).

use super::super::rules::{ArcWords, ChangeStyle, CommentStyle, DwellUnit};
use super::*;

#[test]
fn bkdk_keys_are_the_prefix_and_a_name_and_parse_back() {
    let keys: Vec<&str> = Dialect::ALL.iter().map(|d| d.key()).collect();
    assert_eq!(
        keys,
        [
            "mill-grbl",
            "mill-grblm3",
            "mill-grblhal",
            "mill-grblstm",
            "mill-mach3",
            "mill-mach4",
            "mill-linuxcnc",
            "mill-uccnc",
            "mill-masso",
            "mill-smoothie",
            "mill-duet",
            "mill-generic"
        ]
    );
    for d in Dialect::ALL {
        assert!(d.key().starts_with(KEY_PREFIX));
        assert_eq!(Dialect::parse(d.key()), Some(d));
    }
    assert!(Dialect::parse("mill-fanuc").is_none());
    assert!(Dialect::parse("grbl").is_none());
}

#[test]
fn c25_the_probe_follows_the_change_style() {
    let probe: Vec<&str> = Dialect::ALL
        .iter()
        .filter(|d| d.probe())
        .map(|d| d.key())
        .collect();
    assert_eq!(
        probe,
        ["mill-grbl", "mill-grblm3", "mill-grblstm", "mill-smoothie"]
    );
}

#[test]
fn c3_the_grbl_twins_share_grbls_rules() {
    for twin in [Dialect::GrblM3, Dialect::GrblStm] {
        assert_eq!(twin.rules(), Dialect::Grbl.rules(), "{twin:?}");
    }
}

#[test]
fn c17_c18_c20_c21_c26_the_new_words_of_each_controller() {
    let rules = |d: Dialect| d.rules();
    for d in [Dialect::Smoothie, Dialect::Duet] {
        assert_eq!(rules(d).comment, CommentStyle::Semicolon, "{d:?}");
        assert!(rules(d).end.is_empty(), "{d:?}: M30 deletes a file there");
        assert!(matches!(
            rules(d).change,
            ChangeStyle::ManualPause { stop, .. } if stop != "M0" && stop != "M30"
        ));
    }
    assert_eq!(rules(Dialect::Duet).dwell, DwellUnit::Milliseconds);
    assert_eq!(rules(Dialect::Duet).preamble[0], "M453");
    assert_eq!(rules(Dialect::Smoothie).dwell, DwellUnit::SecondsWord);
    for d in [Dialect::Masso, Dialect::Uccnc] {
        assert_eq!(rules(d).dwell, DwellUnit::Milliseconds, "{d:?}");
    }
    for d in Dialect::ALL {
        let chords = rules(d).arcs == ArcWords::Chords;
        assert_eq!(chords, d == Dialect::Generic, "{d:?}");
    }
    assert!(matches!(
        rules(Dialect::Generic).change,
        ChangeStyle::ManualPause {
            stop: "M0",
            probe: false
        }
    ));
}
