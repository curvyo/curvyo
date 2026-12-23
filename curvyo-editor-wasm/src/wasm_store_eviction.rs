//! The `wasm-bindgen` surface of `store_eviction_glue`: the container read the browser's eviction
//! needs (`specs/yccg-cloud` plan C2.4, criterion 52 b).

use wasm_bindgen::prelude::*;

/// Whether the workspace document `bytes` holds changes its room has not acknowledged
/// ([`crate::store_eviction_glue::container_unacknowledged`]).
#[wasm_bindgen]
#[must_use]
pub fn container_unacknowledged(bytes: &[u8]) -> bool {
    crate::store_eviction_glue::container_unacknowledged(bytes)
}
