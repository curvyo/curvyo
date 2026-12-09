//! The transport rule's fixed texts for the page (R-SYS-015, `specs/yccg-cloud/ux-notes.md` 2.3
//! and 3.3). The words are `curvyo_ui_core::address_text`'s; this file only hands them over.

use curvyo_ui_core::address_text::{self as texts, ChangeProblem};
use wasm_bindgen::prelude::*;

/// T1, T2, T3, S1 and R1 as `{"notEncrypted", "mustChange", "askNewInvite", "mustChangeShort",
/// "useWss"}`.
#[wasm_bindgen]
#[must_use]
pub fn address_texts_json() -> String {
    serde_json::json!({
        "notEncrypted": texts::NOT_ENCRYPTED,
        "mustChange": texts::ADDRESS_MUST_CHANGE,
        "askNewInvite": texts::ASK_FOR_NEW_INVITE,
        "mustChangeShort": texts::ADDRESS_MUST_CHANGE_SHORT,
        "useWss": texts::USE_WSS,
    })
    .to_string()
}

/// The line under the new-address field: `problem` is `empty`, `not-an-address`, `unreachable`,
/// `not-held`, `removed`, `not-curvyo`, `timed-out` or `write-refused`; `shown` is the typed
/// address as shown, `what` a workspace's name (empty: My devices).
#[wasm_bindgen]
#[must_use]
pub fn address_change_problem(problem: &str, shown: &str, what: &str) -> String {
    let problem = match problem {
        "empty" => ChangeProblem::Empty,
        "not-an-address" => ChangeProblem::NotAnAddress,
        "not-held" => ChangeProblem::NotHeld,
        "removed" => ChangeProblem::Removed,
        "not-curvyo" => ChangeProblem::NotCurvyo,
        "timed-out" => ChangeProblem::TimedOut,
        "write-refused" => ChangeProblem::WriteRefused,
        _ => ChangeProblem::Unreachable,
    };
    texts::change_problem_text(problem, shown, what)
}

/// "Checking cloud.lan..." while the same-cloud check runs.
#[wasm_bindgen]
#[must_use]
pub fn address_checking(shown: &str) -> String {
    texts::checking_text(shown)
}

/// The "Used by" line: `group` whether My devices names the old address, `names_json` the names of
/// the workspaces that do.
#[wasm_bindgen]
#[must_use]
pub fn address_used_by(group: bool, names_json: &str) -> String {
    let names: Vec<String> = serde_json::from_str(names_json).unwrap_or_default();
    texts::used_by_text(group, &names)
}
