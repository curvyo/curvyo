//! The rows, pick and sentences of a connector's machines for the pages (`specs/0177`): the
//! decisions are `curvyo_connector_core::machine_list_view`'s, this passes JSON through.

use curvyo_connector_core::{
    LocalSettings, SetupRead, State, machine_list_controls as controls, machine_list_view as view,
};
use wasm_bindgen::prelude::wasm_bindgen;

fn listed(machines: &str) -> Vec<view::Listed> {
    serde_json::from_str(machines).unwrap_or_default()
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// The machine list's rows for a JSON array of machines.
#[wasm_bindgen]
#[must_use]
pub fn connector_machine_rows(machines: &str) -> String {
    json(&view::rows(&listed(machines)))
}

/// Line 2 of a reachable connector's row, `{ text, failure }`.
#[wasm_bindgen]
#[must_use]
pub fn connector_machines_line(place: &str, machines: &str) -> String {
    json(&view::connector_line(place, &listed(machines)))
}

/// The profile's Machine pick for the facts `{ held, othersHold, usedBy }`.
#[wasm_bindgen]
#[must_use]
pub fn connector_machine_pick(machines: &str, facts: &str) -> String {
    let facts = serde_json::from_str(facts).unwrap_or_default();
    json(&view::pick(&listed(machines), &facts))
}

/// `{ text, stop }` of the close question for a JSON array of machine names.
#[wasm_bindgen]
#[must_use]
pub fn connector_close_question(names: &str) -> String {
    let names: Vec<String> = serde_json::from_str(names).unwrap_or_default();
    let (text, stop) = view::close_question(&names);
    json(&std::collections::BTreeMap::from([
        ("text", text),
        ("stop", stop.to_owned()),
    ]))
}

/// The armed Stop of the connector program for a JSON array of machine names.
#[wasm_bindgen]
#[must_use]
pub fn connector_stop_armed(names: &str) -> String {
    let names: Vec<String> = serde_json::from_str(names).unwrap_or_default();
    view::stop_armed(&names)
}

/// The acts on a machine list for the facts `{ owner, browser, cloud, reachable }`.
#[wasm_bindgen]
#[must_use]
pub fn connector_list_controls(machines: &str, facts: &str) -> String {
    let facts = serde_json::from_str(facts).unwrap_or_default();
    json(&controls::controls(&listed(machines), facts))
}

/// Which machines show "Add to my machines", for the facts `{ bound, open, families }`.
#[wasm_bindgen]
#[must_use]
pub fn connector_addable(machines: &str, facts: &str) -> String {
    let facts = serde_json::from_str(facts).unwrap_or_default();
    json(&controls::addable(&listed(machines), &facts))
}

/// What is wrong with a machine name beside a JSON array of the others; empty for nothing.
#[wasm_bindgen]
#[must_use]
pub fn connector_machine_name_fault(name: &str, others: &str) -> String {
    let others: Vec<String> = serde_json::from_str(others).unwrap_or_default();
    controls::name_fault(name, &others)
        .unwrap_or_default()
        .to_owned()
}

/// The preset name of a new machine; `wanted` is empty where none is.
#[wasm_bindgen]
#[must_use]
pub fn connector_machine_free_name(wanted: &str, others: &str) -> String {
    let others: Vec<String> = serde_json::from_str(others).unwrap_or_default();
    controls::free_name(Some(wanted).filter(|name| !name.is_empty()), &others)
}

/// "Used by Router" for the serial port `port`, or for the network machine when `host` is given;
/// empty when no machine but `own` drives it.
#[wasm_bindgen]
#[must_use]
#[allow(clippy::needless_pass_by_value)] // wasm-bindgen takes an optional string by value
pub fn connector_used_by(
    taken: &str,
    own: &str,
    port: &str,
    host: Option<String>,
    tcp_port: u32,
) -> String {
    let taken: Vec<controls::TakenDevice> = serde_json::from_str(taken).unwrap_or_default();
    let network = host.as_deref().map(|host| (host, tcp_port));
    controls::used_by(&taken, own, port, network).unwrap_or_default()
}

/// Why an Apply from `from` to `wanted` waits for the machine in the state `state`; empty when it
/// does not.
#[wasm_bindgen]
#[must_use]
pub fn connector_apply_wait(from: &str, wanted: &str, state: &str, several: bool) -> String {
    let read = serde_json::from_str::<SetupRead>(from).ok();
    let wanted = serde_json::from_str::<LocalSettings>(wanted).ok();
    let state = serde_json::from_str::<State>(state).ok();
    match (read, wanted, state) {
        (Some(from), Some(wanted), Some(state)) => {
            controls::apply_cause(&from, &wanted, state, several)
        }
        _ => None,
    }
    .unwrap_or_default()
    .to_owned()
}

/// Which rows the Connector program form shows: `{ name, logLevel, machine }`.
#[wasm_bindgen]
#[must_use]
pub fn connector_form_parts(here: bool, pick: bool, unbound: bool) -> String {
    json(&controls::form_parts(here, pick, unbound))
}
