//! The one-sentence user-facing message for each way opening a `.curvyo` can
//! fail. Split out of `session/mod.rs` (`docs/technical-debt.md`,
//! "`Session` is one module past the size limit").

use curvyo_document_core::OpenError;

/// Returns the one-sentence message the frontend's `ErrorDialog` shows
/// for `error` — moved here from `curvyo-app`'s native `open_error.rs`
/// (`specs/0001-project-file-foundation/specification.md`, "Error handling —
/// invalid/corrupt file") now that [`Session::open`] (and the
/// `Document::open` it wraps) only ever runs inside this wasm session,
/// never natively (`specs/0002-path-node-editing/adrs.md`'s PR review: "the
/// host does byte I/O only"). Plain Rust, not `wasm_api`'s `wasm32`-only
/// shell, so it stays exercised by ordinary `cargo test`; Open… of any file
/// (`specs/0024-svg-import-export` criterion 1) calls it on the host too.
#[must_use]
pub fn map_open_error(error: &OpenError) -> String {
    match error {
        OpenError::NotAProject => "This file isn't a Curvyo project (.curvyo) file.".to_owned(),
        OpenError::Damaged => "This file is damaged and can't be read.".to_owned(),
        OpenError::FormatTooNew { .. } => {
            "This file was saved by a newer version of Curvyo. Update the app to open it."
                .to_owned()
        }
        // Names the feature as the file has it and the first release that knows it
        // (`docs/guides/format-features.md`, UX notes §4).
        OpenError::FeatureRequired { feature, since } => match since {
            Some(since) => format!(
                "This file uses {feature}, which needs Curvyo {since} or later. Update the app to open it."
            ),
            None => {
                format!("This file uses {feature} of a newer Curvyo. Update the app to open it.")
            }
        },
    }
}

#[cfg(test)]
mod map_open_error_tests {
    use super::map_open_error;
    use curvyo_document_core::OpenError;

    #[test]
    fn not_a_project_names_the_specific_cause() {
        assert_eq!(
            map_open_error(&OpenError::NotAProject),
            "This file isn't a Curvyo project (.curvyo) file."
        );
    }

    #[test]
    fn damaged_names_the_specific_cause() {
        assert_eq!(
            map_open_error(&OpenError::Damaged),
            "This file is damaged and can't be read."
        );
    }

    #[test]
    fn a_required_feature_names_it_and_the_release() {
        let with = OpenError::FeatureRequired {
            feature: "cnc.pocket_clearing".into(),
            since: Some("1.6".into()),
        };
        assert_eq!(
            map_open_error(&with),
            "This file uses cnc.pocket_clearing, which needs Curvyo 1.6 or later. Update the app to open it."
        );
        let without = OpenError::FeatureRequired {
            feature: "a.b".into(),
            since: None,
        };
        assert_eq!(
            map_open_error(&without),
            "This file uses a.b of a newer Curvyo. Update the app to open it."
        );
    }

    #[test]
    fn format_too_new_names_the_specific_cause() {
        let error = OpenError::FormatTooNew {
            found: 2,
            supported: 1,
        };
        assert_eq!(
            map_open_error(&error),
            "This file was saved by a newer version of Curvyo. Update the app to open it."
        );
    }
}
