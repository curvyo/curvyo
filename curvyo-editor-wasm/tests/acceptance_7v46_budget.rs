//! `specs/7v46-add-page-plus` criterion 20: the slot of the plus costs next to nothing.
#![allow(clippy::unwrap_used, missing_docs)]

mod cpu_time;

use curvyo_editor_wasm::Session;

#[test]
fn criterion_20_the_slot_costs_at_most_one_millisecond_of_cpu_with_200_pages() {
    let mut s = Session::new(7_048);
    for _ in 0..199 {
        s.add_page();
    }
    let mut worst = std::time::Duration::ZERO;
    for _ in 0..20 {
        let (json, cost) = cpu_time::cpu_time_of(|| s.add_page_slot_json());
        assert_ne!(json, "null");
        worst = worst.max(cost);
    }
    eprintln!("worst slot: {worst:?}");
    if !cfg!(debug_assertions) {
        assert!(worst.as_secs_f64() <= 0.001, "worst {worst:?}");
    }
}
