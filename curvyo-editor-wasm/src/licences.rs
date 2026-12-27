//! The Licences view's data (`specs/0160-embroidery` criterion 124, `adrs.md` EM36): Curvyo's
//! licence and the notices and licence texts of Ink/Stitch and pyembroidery, compiled in.

use serde_json::{Value, json};

/// Curvyo's own licence text (the repository's `LICENSE`).
const CURVYO_LICENSE: &str = include_str!("../../LICENSE");
/// Ink/Stitch's upstream and the commit the port follows (`curvyo-inkstitch-core/NOTICE.md`).
const INKSTITCH_SOURCE: &str = "https://github.com/inkstitch/inkstitch";
const INKSTITCH_COMMIT: &str = "42e771e9d4338ce32a80f4d8c0df186a8c8210e7";
/// pyembroidery's upstream and the commit every writer follows (the `NOTICE.md` of `machine-formats-core`, compiled into the crate
/// as `embroidery::NOTICE`; no file of the dependency is read here).
const PYEMBROIDERY_SOURCE: &str = "https://github.com/EmbroidePy/pyembroidery";
const PYEMBROIDERY_COMMIT: &str = "c16d1b46390a1632ee36ff98eb8b3ec01934a8e9";
/// The copyright line of pyembroidery's MIT licence.
const PYEMBROIDERY_COPYRIGHT: &str = "Copyright (c) 2018";

/// The upstream paths of the rows of a notice, as written: a table row's first cell (Ink/Stitch)
/// or a bullet's first code span (pyembroidery); plain line scanning, no Markdown.
fn files(notice: &str) -> Vec<&str> {
    notice
        .lines()
        .filter_map(|line| {
            if let Some(row) = line.strip_prefix("| ") {
                let cell = row.split(" | ").next()?;
                (!cell.starts_with("Upstream path")).then_some(cell)
            } else {
                let rest = line.strip_prefix("- `")?;
                rest.split('`').next()
            }
        })
        .collect()
}

/// The text of the first fenced block of `notice` (pyembroidery's MIT licence).
fn fenced(notice: &str) -> &str {
    notice
        .split_once("```text\n")
        .and_then(|(_, rest)| rest.split_once("```"))
        .map_or(notice, |(text, _)| text)
}

/// The pyembroidery notice in full: the ported files' notice of the formats crate and the
/// import fixtures' bullet of the embroidery crate, as one text (one entry in the view).
fn pyembroidery_notice() -> String {
    format!(
        "{}\n\n{}",
        machine_formats_core::embroidery::NOTICE,
        curvyo_embroidery_core::NOTICE
    )
}

/// The ported files of pyembroidery, each with the crate it lives in: the notice's paths are
/// relative to their own crate, and the formats crate is not in this repository.
fn pyembroidery_files() -> Vec<String> {
    let prefixed = |crate_root: &str, notice: &str| -> Vec<String> {
        files(notice)
            .into_iter()
            .map(|f| format!("{crate_root}/{f}"))
            .collect()
    };
    let mut all = prefixed(
        "machine-formats-core",
        machine_formats_core::embroidery::NOTICE,
    );
    all.extend(prefixed(
        "curvyo-embroidery-core",
        curvyo_embroidery_core::NOTICE,
    ));
    all
}

/// The entries in the view's order: name, SPDX id, source, commit, copyright, files, notice and
/// licence text, each text as compiled in.
#[must_use]
pub fn licences() -> Value {
    let pyembroidery = pyembroidery_notice();
    json!([
        {
            "name": "Curvyo",
            "spdx": "AGPL-3.0-or-later",
            "licenceText": CURVYO_LICENSE,
        },
        {
            "name": "Ink/Stitch",
            "spdx": "GPL-3.0-or-later",
            "source": INKSTITCH_SOURCE,
            "commit": INKSTITCH_COMMIT,
            "files": files(curvyo_inkstitch_core::NOTICE),
            "notice": curvyo_inkstitch_core::NOTICE,
            "licenceText": curvyo_inkstitch_core::LICENSE_TEXT,
        },
        {
            "name": "pyembroidery",
            "spdx": "MIT",
            "source": PYEMBROIDERY_SOURCE,
            "commit": PYEMBROIDERY_COMMIT,
            "copyright": PYEMBROIDERY_COPYRIGHT,
            "files": pyembroidery_files(),
            "notice": pyembroidery,
            "licenceText": fenced(machine_formats_core::embroidery::NOTICE),
        },
    ])
}

/// [`licences`] as one JSON string for the front end; fetches nothing.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn licences_json() -> String {
    licences().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every ported file of pyembroidery names its crate, so none reads as a path of this repository.
    #[test]
    fn pyembroidery_files_name_their_crate() {
        let list = licences();
        let listed = list[2]["files"].as_array().unwrap();
        assert_ne!(listed.len(), 0);
        for f in listed {
            let f = f.as_str().unwrap();
            assert!(
                f.starts_with("machine-formats-core/") || f.starts_with("curvyo-embroidery-core/"),
                "{f}"
            );
        }
    }

    /// Criterion 124: every row of both notices is in the list, the pins match the notices and
    /// the full texts are there.
    #[test]
    fn criterion_124_every_notice_row_is_listed_with_its_licence() {
        let list = licences();
        let names: Vec<&str> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Curvyo", "Ink/Stitch", "pyembroidery"]);
        // pyembroidery's notice is split by file: the ported files' part and the import fixtures'
        // part, read as one (bkdk slice 5, S5-C8).
        let both = format!(
            "{}\n\n{}",
            machine_formats_core::embroidery::NOTICE,
            curvyo_embroidery_core::NOTICE
        );
        for (entry, notice) in [
            (&list[1], curvyo_inkstitch_core::NOTICE),
            (&list[2], both.as_str()),
        ] {
            let listed: Vec<&str> = entry["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f.as_str().unwrap())
                .collect();
            assert!(!listed.is_empty(), "{}", entry["name"]);
            assert_eq!(entry["notice"], notice, "the notice in full");
            for line in notice
                .lines()
                .filter(|l| l.starts_with("| `") || l.starts_with("- `"))
            {
                let path = line.split('`').nth(1).unwrap();
                assert!(
                    listed.iter().any(|f| f.contains(path)),
                    "{path} of {}",
                    entry["name"]
                );
            }
            assert!(notice.contains(entry["commit"].as_str().unwrap()));
            assert!(notice.contains(entry["source"].as_str().unwrap()));
        }
        assert!(list[0]["licenceText"].as_str().unwrap().contains("AFFERO"));
        assert!(
            list[1]["licenceText"]
                .as_str()
                .unwrap()
                .starts_with("GNU GENERAL PUBLIC LICENSE")
        );
        let mit = list[2]["licenceText"].as_str().unwrap();
        assert!(mit.starts_with("MIT License") && mit.contains("Copyright (c) 2018"));
        assert!(mit.trim_end().ends_with("SOFTWARE."));
    }
}
