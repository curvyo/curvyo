//! Guards of the machine type extension points (ADR g7d3, `docs/guides/adding-a-machine-type.md`
//! section 4): table tests over the registries of the G-code dialects, the embroidery file formats
//! and the connector dialects, and source scans that keep a member's name inside its registry.
//! The scans follow `curvyo-ui-core/tests/acceptance_0093_tester.rs`
//! `ac15_the_extension_crates_have_no_io_network_or_gcode`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::{Path, PathBuf};

use curvyo_cnc_core::OutputFormat as Dialect;
use curvyo_connector_core::Dialect as WireDialect;
use curvyo_embroidery_core::OutputFormat as FileFormat;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// ---- source scans -------------------------------------------------------------------------

/// The production lines of every `.rs` file under `crate_dir/src`, as `(path relative to the
/// repository, line number, line)`: no file of tests, no inline `#[cfg(test)]` module (by the
/// convention that it ends the file) and no comment line.
fn production_lines(crate_dir: &str) -> Vec<(String, usize, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "tests") {
                    walk(&path, out);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&root().join(crate_dir).join("src"), &mut files);
    files.sort();
    let mut lines = Vec::new();
    for file in files {
        let name = file.file_name().unwrap().to_str().unwrap().to_owned();
        if name.ends_with("_tests.rs") || name == "tests.rs" {
            continue;
        }
        let rel = file
            .strip_prefix(root())
            .unwrap_or(&file)
            .to_string_lossy()
            .replace("/../", "/")
            .trim_start_matches("..")
            .trim_start_matches('/')
            .to_owned();
        let rel = rel.trim_start_matches("./").to_owned();
        for (n, line) in read(&file).lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("#[cfg(test)]") {
                break;
            }
            if !trimmed.starts_with("//") {
                lines.push((rel.clone(), n + 1, line.to_owned()));
            }
        }
    }
    lines
}

/// The sites in `crates` that name one of `needles` outside the files whose path contains one of
/// `home`, minus the `allowed` sites (`(path, number of sites, reason)`). Fails on a site that is
/// not allowed and on an allowance that no longer matches, so the lists shrink.
fn assert_stay_home(
    crates: &[&str],
    needles: &[&str],
    home: &[&str],
    allowed: &[(&str, usize, &str)],
) {
    let mut found: Vec<(String, usize)> = Vec::new();
    for krate in crates {
        for (file, _, line) in production_lines(krate) {
            if home.iter().any(|h| file.contains(h)) {
                continue;
            }
            for needle in needles {
                if line.contains(needle) {
                    match found.iter_mut().find(|(f, _)| *f == file) {
                        Some((_, n)) => *n += 1,
                        None => found.push((file.clone(), 1)),
                    }
                }
            }
        }
    }
    for (file, n) in &found {
        let allowance = allowed.iter().find(|(f, ..)| file.ends_with(f));
        assert!(
            allowance.is_some_and(|(_, count, _)| count == n),
            "{file} names {needles:?} {n} time(s) outside the registry: ask the descriptor for a \
             named fact instead (docs/guides/adding-a-machine-type.md)"
        );
    }
    for (file, count, reason) in allowed {
        assert!(
            found.iter().any(|(f, n)| f.ends_with(file) && n == count),
            "the allowance for {file} ({reason}) no longer matches: remove or lower it"
        );
    }
}

fn variants(enum_name: &str, names: &[&str]) -> Vec<String> {
    names.iter().map(|n| format!("{enum_name}::{n}")).collect()
}

#[test]
fn g_a_cnc_dialect_names_stay_in_the_registry() {
    let mut needles = variants(
        "OutputFormat",
        &["Grbl", "GrblHal", "Mach3", "Mach4", "LinuxCnc"],
    );
    needles.extend(["grbl", "grblhal", "mach3", "mach4", "linuxcnc"].map(|k| format!("\"{k}\"")));
    let needles: Vec<&str> = needles.iter().map(String::as_str).collect();
    assert_stay_home(
        &["curvyo-cnc-core", "curvyo-editor-wasm"],
        &needles,
        &["gcode/dialects/"],
        &[(
            "curvyo-cnc-core/src/builtins.rs",
            1,
            "the generic GRBL router's default format is data, not a capability check",
        )],
    );
}

#[test]
fn g_c_embroidery_format_names_stay_in_the_registry() {
    let mut needles = variants(
        "OutputFormat",
        &["Dst", "Jef", "Exp", "Pes", "Vp3", "Xxx", "U01"],
    );
    needles.extend(["dst", "jef", "exp", "pes", "vp3", "xxx", "u01"].map(|k| format!("\"{k}\"")));
    let needles: Vec<&str> = needles.iter().map(String::as_str).collect();
    assert_stay_home(
        &["curvyo-embroidery-core", "curvyo-editor-wasm"],
        &needles,
        &["curvyo-embroidery-core/src/formats/"],
        &[(
            "curvyo-embroidery-core/src/builtins.rs",
            1,
            "the EU7 built-in's default format is data, not a capability check",
        )],
    );
}

/// Whether `line` opens a catch-all arm: `_ =>` or a lower-case binding such as `format =>`.
fn is_catch_all_arm(line: &str) -> bool {
    line.trim_start()
        .split_once(" =>")
        .is_some_and(|(head, _)| {
            !head.is_empty()
                && head
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit())
        })
}

/// The `match` blocks of the production code that name `OutputFormat::` and have a catch-all arm.
fn wildcard_matches(crate_dir: &str) -> Vec<(String, usize)> {
    let lines = production_lines(crate_dir);
    let mut out = Vec::new();
    for (i, (file, n, line)) in lines.iter().enumerate() {
        if !line.contains("match ") || !line.trim_end().ends_with('{') {
            continue;
        }
        let mut depth = 0_i32;
        let (mut names, mut wildcard) = (false, false);
        for (f, _, l) in lines[i..].iter().take(120) {
            if f != file {
                break;
            }
            depth += i32::try_from(l.matches('{').count()).unwrap_or(0);
            depth -= i32::try_from(l.matches('}').count()).unwrap_or(0);
            names |= l.contains("OutputFormat::");
            wildcard |= is_catch_all_arm(l);
            if depth <= 0 {
                break;
            }
        }
        if names && wildcard {
            out.push((file.clone(), *n));
        }
    }
    out
}

#[test]
fn g_no_wildcard_over_a_format_enum() {
    // The laser axis has one format and no table yet (ADR g7d3 decision 4), so it is not scanned.
    // The cutter axis is refactor R3 (not done yet): its sites are counted, never new ones.
    let allowed = [(
        "curvyo-editor-wasm/src/session/plotter/export.rs",
        "pending R3: `file_type` ends in a `format =>` arm",
    )];
    let mut found = Vec::new();
    for krate in [
        "curvyo-cnc-core",
        "curvyo-embroidery-core",
        "curvyo-cutter-core",
        "curvyo-editor-wasm",
    ] {
        found.extend(wildcard_matches(krate));
    }
    for (file, line) in &found {
        assert!(
            allowed.iter().any(|(f, _)| file.ends_with(f)),
            "{file}:{line} matches over a format enum with a catch-all arm: a new member would fall into it"
        );
    }
    for (file, reason) in allowed {
        assert!(
            found.iter().any(|(f, _)| f.ends_with(file)),
            "the allowance for {file} ({reason}) no longer matches: remove it"
        );
    }
}

// ---- axis A: G-code dialects --------------------------------------------------------------

/// Where a dialect sits in `ALL`: an exhaustive match, so a variant left out of `ALL` fails.
fn dialect_index(d: Dialect) -> usize {
    match d {
        Dialect::Grbl => 0,
        Dialect::GrblM3 => 1,
        Dialect::GrblHal => 2,
        Dialect::GrblStm => 3,
        Dialect::Mach3 => 4,
        Dialect::Mach4 => 5,
        Dialect::LinuxCnc => 6,
        Dialect::Uccnc => 7,
        Dialect::Masso => 8,
        Dialect::Smoothie => 9,
        Dialect::Duet => 10,
        Dialect::Generic => 11,
    }
}

#[test]
fn g_a_every_dialect_is_listed_once_and_round_trips() {
    for (i, d) in Dialect::ALL.into_iter().enumerate() {
        assert_eq!(dialect_index(d), i, "{d:?} is out of order in ALL");
        assert_eq!(Dialect::parse(d.key()), Some(d), "{d:?}");
        assert!(!d.label().is_empty() && !d.file_type().is_empty(), "{d:?}");
        assert_eq!(d.pick_detail(), format!(".{}", d.extension()), "{d:?}");
        let again = Dialect::ALL.iter().filter(|o| o.key() == d.key()).count();
        assert_eq!(again, 1, "the key of {d:?} is not unique");
    }
    assert_eq!(Dialect::ALL.len(), dialect_index(Dialect::Generic) + 1);
}

#[test]
fn g_a_every_dialect_has_its_goldens() {
    let dir = root().join("curvyo-cnc-core/tests/fixtures");
    for d in Dialect::ALL {
        for case in ["drill_peck", "tool_change", "two_parts"] {
            let name = format!("cnc_{}_{case}.{}", d.key(), d.extension());
            assert!(dir.join(&name).is_file(), "{d:?} has no golden {name}");
        }
    }
}

// ---- axis C: embroidery file formats ------------------------------------------------------

fn format_index(f: FileFormat) -> usize {
    match f {
        FileFormat::Dst => 0,
        FileFormat::Jef => 1,
        FileFormat::Exp => 2,
        FileFormat::Pes => 3,
        FileFormat::Vp3 => 4,
        FileFormat::Xxx => 5,
        FileFormat::U01 => 6,
    }
}

#[test]
fn g_c_every_format_is_listed_once_and_round_trips() {
    for (i, f) in FileFormat::ALL.into_iter().enumerate() {
        assert_eq!(format_index(f), i, "{f:?} is out of order in ALL");
        assert_eq!(FileFormat::parse(f.key()), Some(f), "{f:?}");
        assert!(!f.label().is_empty() && !f.file_type().is_empty(), "{f:?}");
        assert!(!f.maker().is_empty(), "{f:?}");
        let again = FileFormat::ALL
            .iter()
            .filter(|o| o.key() == f.key())
            .count();
        assert_eq!(again, 1, "the key of {f:?} is not unique");
        if f.can_read() {
            let name = format!("a.{}", f.extension().to_uppercase());
            assert_eq!(FileFormat::of_file_name(&name), Some(f), "{f:?}");
        } else {
            assert_eq!(
                FileFormat::of_file_name(&format!("a.{}", f.key())),
                None,
                "{f:?}"
            );
        }
    }
    assert_eq!(FileFormat::ALL.len(), format_index(FileFormat::U01) + 1);
}

#[test]
fn g_c_every_format_has_its_goldens_and_reads_its_own_file() {
    let dir = root().join("curvyo-embroidery-core/tests/fixtures");
    for f in FileFormat::ALL {
        let written = dir.join(format!("embroidery_mvp_two_colours.{}", f.key()));
        let bytes = std::fs::read(&written)
            .unwrap_or_else(|_| panic!("{f:?} has no golden {}", written.display()));
        if f.can_read() {
            let shift = dir.join(format!("embroidery_import/pyembroidery_shift.{}", f.key()));
            assert!(
                shift.is_file(),
                "{f:?} has no import golden {}",
                shift.display()
            );
            let file = curvyo_embroidery_core::read(f, &bytes);
            assert!(
                !file.stitches.is_empty(),
                "{f:?} reads nothing of its own golden"
            );
        }
    }
}

#[test]
fn g_c_every_ported_format_is_in_the_notice() {
    for f in FileFormat::ALL {
        let key = f.key();
        for file in [
            format!("src/formats/{key}/write.rs"),
            format!("src/formats/{key}/read.rs"),
        ] {
            assert!(
                curvyo_embroidery_core::NOTICE.contains(&file),
                "NOTICE.md does not name {file} (licence provenance of {f:?})"
            );
        }
    }
}

/// The quoted words after the first `=` of `text`.
fn quoted_list(text: &str) -> Vec<String> {
    let after = text.split('=').nth(1).unwrap_or("");
    after
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn readable_keys() -> Vec<String> {
    let mut keys: Vec<String> = FileFormat::ALL
        .into_iter()
        .filter(|f| f.can_read())
        .map(|f| f.key().to_owned())
        .collect();
    keys.sort();
    keys
}

#[test]
fn g_c_the_apps_import_filter_matches_the_readers() {
    let text = read(&root().join("curvyo-app/src/project.rs"));
    let marker = "const EMBROIDERY_EXTENSIONS";
    let line = text
        .lines()
        .find(|l| l.starts_with(marker))
        .expect("EMBROIDERY_EXTENSIONS");
    let mut listed: Vec<String> = quoted_list(line);
    listed.sort();
    assert_eq!(
        listed,
        readable_keys(),
        "curvyo-app/src/project.rs EMBROIDERY_EXTENSIONS"
    );
}

#[test]
fn g_c_the_browser_import_filter_matches_the_readers() {
    let text = read(&root().join("frontend/src/platform/host.ts"));
    let start = text.find("const IMPORT_ACCEPT").expect("IMPORT_ACCEPT");
    let literal = &text[start..start + text[start..].find(';').expect("end of IMPORT_ACCEPT")];
    // Drawings, images and `LightBurn` projects (`specs/0179`) are read outside the embroidery
    // readers this guard matches.
    let images = ["svg", "png", "jpg", "jpeg", "webp", "lbrn2"];
    let mut listed: Vec<String> = literal
        .split(['"', ','])
        .filter_map(|word| word.trim().strip_prefix('.'))
        .filter(|ext| !images.contains(ext))
        .map(str::to_owned)
        .collect();
    listed.sort();
    assert_eq!(
        listed,
        readable_keys(),
        "frontend/src/platform/host.ts IMPORT_ACCEPT"
    );
}

// ---- axis E1: connector dialects ----------------------------------------------------------

#[test]
fn g_e_every_wire_dialect_round_trips_and_has_a_cause() {
    for d in WireDialect::ALL {
        assert_eq!(WireDialect::parse(d.word()), Some(d), "{d:?}");
        assert_eq!(
            serde_json::to_string(&d).unwrap(),
            format!("\"{}\"", d.word()),
            "{d:?} is spelled differently on the wire"
        );
        assert!(!d.controller_cause().is_empty(), "{d:?}");
    }
    assert_eq!(WireDialect::parse(""), None);
    // An exhaustive match: a new wire dialect must be listed in `ALL`.
    let count = |d: WireDialect| match d {
        // `Rs274ngc` is a job format no controller speaks: it is not in `ALL` (specs/bkdk S1-C38).
        WireDialect::Gcode | WireDialect::Hpgl | WireDialect::Gpgl | WireDialect::Rs274ngc => 3,
    };
    assert_eq!(WireDialect::ALL.len(), count(WireDialect::Gcode));
}

#[test]
fn g_e_the_typescript_dialect_union_matches_the_wire() {
    let text = read(&root().join("frontend/src/lib/connectorText.ts"));
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("dialect?:"))
        .expect("dialect?:");
    let mut listed: Vec<String> = line
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    listed.sort();
    let mut wire: Vec<String> = WireDialect::ALL
        .iter()
        .map(|d| d.word().to_owned())
        .collect();
    wire.sort();
    assert_eq!(
        listed, wire,
        "frontend/src/lib/connectorText.ts ControllerInfo.dialect"
    );
}
