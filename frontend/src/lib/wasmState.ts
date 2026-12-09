// Whether the wasm module is initialised, in a module of its own so that code which only needs
// the answer (the address helpers of a render body) does not pull in the editor session.

let loaded = false;

/** Whether the wasm module is initialised, for words a hook formats while rendering. */
export function wasmLoaded(): boolean {
  return loaded;
}

/** Called once by the loader when the module is ready. */
export function markWasmLoaded(): void {
  loaded = true;
}
