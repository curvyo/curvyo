// The check of a typed maintenance task on the connector's own rules (wasm), so the field marking
// and the connector agree (`specs/zxzg-machine-maintenance` criteria 2 and 19).
import type { ServiceUnit } from "@/lib/serviceState";
import { service_check_json } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface Checked {
  name?: string;
  /** The interval in the unit's step. */
  interval?: number;
  nameError?: string;
  intervalError?: string;
}

/** A typed name and an interval typed in `unit`. */
export const checkTask = (name: string, interval: string, unit: ServiceUnit): Checked =>
  JSON.parse(service_check_json(name, interval, unit)) as Checked;
