//! The safety checklists for the front end (`specs/bjx3-safety-notices`): the texts of every
//! family that has one, and the rule that decides whether one shows; pass-throughs to
//! `curvyo-library-core`.

use curvyo_library_core::{Family, NOTICE_ORDER, notice, shows};
use serde_json::{Value, json};

/// Every family's checklist in the Machines tab's fixed order (Laser, CNC, Plotter): `[{family, heading, version, hazards: [{word, text}], closing}]`.
fn notices() -> Value {
    NOTICE_ORDER
        .into_iter()
        .filter_map(|family| {
            let n = notice(family)?;
            Some(json!({
                "family": family.key(),
                "heading": n.heading,
                "version": n.version,
                "hazards": n.hazards.iter().map(|h| json!({"word": h.word, "text": h.text})).collect::<Vec<_>>(),
                "closing": n.closing,
            }))
        })
        .collect()
}

/// `notices` as one JSON string; fetches nothing.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn safety_notices_json() -> String {
    notices().to_string()
}

/// Whether the checklist of the family with key `family` shows, given the text version the
/// maker ticked away (`ticked` below zero: none). An unknown family shows nothing.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn safety_notice_shows(family: &str, ticked: i32) -> bool {
    Family::parse(family).is_some_and(|family| shows(family, u32::try_from(ticked).ok()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn criterion_1_the_laser_checklist_comes_as_data() {
        let list = notices();
        let laser = &list.as_array().unwrap()[0];
        assert_eq!(laser["family"], "laser");
        assert_eq!(laser["heading"], "Laser safety");
        assert_eq!(laser["hazards"].as_array().unwrap().len(), 8);
        assert_eq!(laser["hazards"][0]["word"], "Beam");
        assert_eq!(laser["closing"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn criteria_29_34_35_the_checklists_come_in_the_machines_tab_order() {
        let list = notices();
        let families: Vec<_> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|n| {
                (
                    n["family"].as_str().unwrap(),
                    n["heading"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            families,
            [
                ("laser", "Laser safety"),
                ("cnc", "CNC safety"),
                ("cutter", "Plotter safety")
            ],
            "no embroidery row (Frage 9qv9 A)"
        );
        assert_eq!(list[1]["hazards"].as_array().unwrap().len(), 8);
        assert_eq!(list[2]["hazards"].as_array().unwrap().len(), 6);
        assert_eq!(list[2]["closing"], list[0]["closing"]);
    }

    #[test]
    fn criteria_5_11_15_the_rule_over_the_wire() {
        let version = i32::try_from(notices()[0]["version"].as_u64().unwrap()).unwrap();
        assert!(safety_notice_shows("laser", -1));
        assert!(!safety_notice_shows("laser", version));
        assert!(safety_notice_shows("laser", version - 1));
        assert!(safety_notice_shows("cnc", -1));
        assert!(safety_notice_shows("cutter", -1));
        assert!(
            !safety_notice_shows("embroidery", -1),
            "no text, nothing to show"
        );
        assert!(!safety_notice_shows("unknown", -1));
    }
}
