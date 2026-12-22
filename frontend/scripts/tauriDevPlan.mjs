// What `tauri-dev.mjs` does with port 1420: the one decision, kept apart from the sockets so a
// test can walk it.

/** @typedef {"free" | "ours" | "foreign"} PortState */

/**
 * @param {PortState} state who answers on the dev port
 * @param {number} port the dev port, named in the failure line
 * @returns {{ action: "start" | "reuse" | "fail", line: string }}
 */
export function planDev(state, port) {
  switch (state) {
    case "free":
      return { action: "start", line: `tauri-dev: port ${port} is free, starting Vite` };
    case "ours":
      return { action: "reuse", line: `tauri-dev: Vite of this project already answers on port ${port}, reusing it` };
    case "foreign":
      return {
        action: "fail",
        line: `tauri-dev: port ${port} is held by a program that is not this project's Vite; stop it and run again`,
      };
  }
}
