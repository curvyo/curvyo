//! Acceptance tests of story s3ax "same bytes everywhere", written by the tester from
//! `specs/s3ax-same-bytes-everywhere/specification.md` before the implementation was read.
//! They check what the spec states about the repository: the platform skips are gone, the
//! float guard names the forbidden functions with their libm replacement, no step allow is left,
//! and the docs carry the rule.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(rel: &str) -> String {
    fs::read_to_string(repo_root().join(rel)).unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
}

/// Lines of a file that carry a platform skip: a `cfg`/`cfg_attr` line that also says `ignore`.
fn platform_skip_lines(src: &str) -> Vec<String> {
    src.lines()
        .filter(|l| l.contains("cfg") && l.contains("ignore"))
        .map(|l| l.trim().to_string())
        .collect()
}

/// Criterion 1: `svg_export_golden` runs on Windows, so no test in it carries a cfg skip.
#[test]
fn ac1_svg_export_golden_has_no_platform_skip() {
    let skips = platform_skip_lines(&read("curvyo-editor-wasm/tests/svg_export_golden.rs"));
    assert!(
        skips.is_empty(),
        "svg_export_golden still skips on a platform: {skips:?}"
    );
}

/// Criterion 2: `catalogue_e15` runs on Windows, so no test in it carries a cfg skip.
#[test]
fn ac2_catalogue_e15_has_no_platform_skip() {
    let skips = platform_skip_lines(&read("curvyo-stitchfonts-ctl/tests/catalogue_e15.rs"));
    assert!(
        skips.is_empty(),
        "catalogue_e15 still skips on a platform: {skips:?}"
    );
}

/// Criterion 3: the three goldens skipped on macOS run now. The skip sits on the test function
/// (the attribute lines above `fn <name>`), so the function is looked up by name.
#[test]
fn ac3_macos_goldens_have_no_skip() {
    let src = read("curvyo-document-core/src/sketch_fixtures.rs");
    for name in [
        "sketch_current_format_goldens",
        "slot_and_converted_goldens",
    ] {
        let lines: Vec<&str> = src.lines().collect();
        let Some(at) = lines
            .iter()
            .position(|l| l.contains(&format!("fn {name}(")))
        else {
            panic!("sketch_fixtures.rs has no fn {name}; the criterion names it, so it must exist");
        };
        let above = &lines[at.saturating_sub(4)..at];
        assert!(
            !above.iter().any(|l| l.contains("ignore")),
            "{name} still carries a skip above it: {above:?}"
        );
    }
    let mut generator_skips = Vec::new();
    for entry in fs::read_dir(repo_root().join("curvyo-generators-core/tests")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            for l in text.lines() {
                if l.contains("\"macos\"") {
                    generator_skips.push(format!("{}: {}", path.display(), l.trim()));
                }
            }
        }
    }
    assert!(
        generator_skips.is_empty(),
        "macOS skip left in generators-core: {generator_skips:?}"
    );
}

/// Criterion 5 (the list): the guard names every forbidden function of the spec and says where
/// its libm replacement is. A call of one of these in any crate fails clippy (run by hand).
#[test]
fn ac5_clippy_guard_names_every_forbidden_function_with_libm() {
    let toml = read("clippy.toml");
    let forbidden = [
        "f64::sin",
        "f64::cos",
        "f64::tan",
        "f64::asin",
        "f64::acos",
        "f64::atan",
        "f64::atan2",
        "f64::sinh",
        "f64::cosh",
        "f64::tanh",
        "f64::exp",
        "f64::ln",
        "f64::log",
        "f64::log2",
        "f64::log10",
        "f64::powf",
        "f64::powi",
        "f64::cbrt",
        "f64::hypot",
        "f64::to_degrees",
        "f64::to_radians",
    ];
    let mut problems = Vec::new();
    for f in forbidden {
        let needle = format!("\"{f}\"");
        let Some(at) = toml.find(&needle) else {
            problems.push(format!("not forbidden: {f}"));
            continue;
        };
        // The entry's reason is on the same entry: look at the text up to the next entry.
        let rest = &toml[at..];
        let entry_end = rest
            .find("path =")
            .and_then(|_| rest[1..].find("path =").map(|p| p + 1));
        let entry = &rest[..entry_end.unwrap_or(rest.len()).min(400)];
        // Degrees and radians have no libm function: their replacement is plain arithmetic.
        let arithmetic = f.ends_with("to_degrees") || f.ends_with("to_radians");
        let named = if arithmetic {
            entry.contains("ADR vtqk")
        } else {
            entry.contains("libm")
        };
        if !named {
            problems.push(format!(
                "no replacement named: {f} -> {}",
                entry.lines().next().unwrap_or("")
            ));
        }
    }
    assert!(problems.is_empty(), "guard problems: {problems:#?}");
}

/// Criterion 7: no step allow is left in any crate root once the story is done.
#[test]
fn ac7_no_s3ax_step_allow_remains_in_crate_roots() {
    let mut left = Vec::new();
    for entry in fs::read_dir(repo_root()).unwrap() {
        let dir = entry.unwrap().path();
        for root in ["src/lib.rs", "src/main.rs"] {
            let p = dir.join(root);
            if p.is_file() {
                let text = fs::read_to_string(&p).unwrap();
                if text.contains("s3ax step") {
                    left.push(p.display().to_string());
                }
            }
        }
    }
    assert!(left.is_empty(), "an s3ax step allow is still in: {left:?}");
}

/// Criterion 16: the technical-debt skip section no longer lists the cause's goldens.
#[test]
fn ac16_technical_debt_no_longer_lists_the_skips() {
    let debt = read("docs/technical-debt.md");
    let heading = "Nightly: tests skipped on macOS";
    let start = debt
        .find(heading)
        .expect("the skip section heading is gone; decide whether it was removed");
    let section = &debt[start..];
    let end = section[heading.len()..]
        .find("\n## ")
        .map_or(section.len(), |p| p + heading.len());
    let section = &section[..end];
    for name in [
        "sketch_fixtures",
        "sketch_current_format_goldens",
        "slot_and_converted_goldens",
        "svg_export_golden",
        "catalogue_e15",
    ] {
        assert!(
            !section.contains(name),
            "technical-debt skip section still lists {name}"
        );
    }
}

/// Criterion 16: the test guide names the rule, and CLAUDE.md section 5 points to ADR vtqk.
#[test]
fn ac16_docs_name_the_rule() {
    let guide = read("docs/guides/test-suite.md").to_lowercase();
    assert!(
        guide.contains("no platform maths in stored or exported values"),
        "docs/guides/test-suite.md does not name the rule"
    );
    let claude = read("CLAUDE.md");
    let section5 = claude.find("## 5.").expect("CLAUDE.md has no section 5");
    let section6 = claude[section5..]
        .find("## 6.")
        .map_or(claude.len(), |p| p + section5);
    assert!(
        claude[section5..section6].contains("vtqk"),
        "CLAUDE.md section 5 does not point to ADR vtqk"
    );
}
