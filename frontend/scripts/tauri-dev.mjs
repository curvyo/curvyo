// The `beforeDevCommand` of `curvyo-app/tauri.conf.json`: makes the dev server and the connector
// program ready for `cargo tauri dev`, and leaves nothing behind when the dev run ends normally.
//
//   1. Port 1420 free: starts Vite at once (Tauri waits only 180 s for it) and ends it with this
//      script (SIGINT, SIGTERM, SIGHUP, exit, stdin closed). Answered by this project's Vite (a
//      left-over of a killed run): reuses it. Held by anything else: fails with a line naming the port.
//   2. `npm run build:wasm` (what `npm run dev` did through `predev`), always, while Vite serves.
//   3. Then `cargo build -p curvyo-connector-server` for the dev profile, so the
//      binary lands in `target/debug` next to the dev app (ADR 0107 decision 1). A failed build
//      prints a line and the dev run goes on; only the connector Start then says "not found".

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { connect } from "node:net";
import { fileURLToPath } from "node:url";
import path from "node:path";

import { planDev } from "./tauriDevPlan.mjs";

const PORT = 1420;
// `name` of frontend/package.json; a name that common is paired with a file only this project has.
const OUR_NAME = "frontend";
const OUR_FILE = "scripts/tauri-dev.mjs";
const HOSTS = ["127.0.0.1", "::1"];
const frontend = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = path.resolve(frontend, "..");

const say = (line) => console.log(line);

function listens(host) {
  return new Promise((resolve) => {
    const socket = connect({ port: PORT, host });
    socket.once("connect", () => (socket.destroy(), resolve(true)));
    socket.once("error", () => resolve(false));
    socket.setTimeout(1000, () => (socket.destroy(), resolve(false)));
  });
}

/** Who answers on the dev port, over whichever way `localhost` resolves (Vite binds one of them). */
async function portState() {
  for (const host of HOSTS) {
    if (!(await listens(host))) continue;
    try {
      // Port 1420 is the Tauri template default, so any project's Vite may sit there: only this
      // project's own `package.json` (Vite serves it from the root) makes it ours.
      const base = `http://${host.includes(":") ? `[${host}]` : host}:${PORT}`;
      const answer = await fetch(`${base}/package.json`, { signal: AbortSignal.timeout(2000) });
      if (answer.ok && (await answer.json()).name === OUR_NAME) {
        const file = await fetch(`${base}/${OUR_FILE}`, { signal: AbortSignal.timeout(2000) });
        if (file.ok) return "ours";
      }
    } catch {
      // not an HTTP server: foreign
    }
    return "foreign";
  }
  return "free";
}

async function waitForVite(child) {
  const until = Date.now() + 120_000;
  while (Date.now() < until && child.exitCode === null) {
    if ((await portState()) === "ours") return true;
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  return false;
}

function buildConnector() {
  say("tauri-dev: building curvyo-connector-server (dev profile)");
  const program = path.join(repoRoot, "target", "debug", `curvyo-connector-server${process.platform === "win32" ? ".exe" : ""}`);
  const build = start("cargo", ["build", "-p", "curvyo-connector-server"], repoRoot);
  build.once("error", (e) => say(`tauri-dev: connector build did not start (${e.message}); ${existsSync(program) ? "the older build is used" : "the Connector Start will not find the program"}`));
  build.once("exit", (code) => {
    if (code === 0) say("tauri-dev: connector build finished");
    else say(`tauri-dev: connector build failed (exit ${code}); the dev run goes on, ${existsSync(program) ? "the older build is used" : "the Connector Start will not find the program"}`);
  });
  return build;
}

/** Starts a child in its own process group (unix), so `endTree` reaches what it started (npm, bash, cargo). */
function start(command, args, cwd) {
  const windows = process.platform === "win32";
  return spawn(command, args, { cwd, stdio: ["ignore", "inherit", "inherit"], detached: !windows, shell: windows && command === "npm" });
}

function endTree(child) {
  if (!child || child.exitCode !== null || child.signalCode !== null) return;
  try {
    if (process.platform === "win32") child.kill("SIGTERM");
    else process.kill(-child.pid, "SIGTERM");
  } catch {
    // already gone
  }
}

async function main() {
  const plan = planDev(await portState(), PORT);
  say(plan.line);
  if (plan.action === "fail") process.exit(1);

  const children = [];
  const stop = (code) => process.exit(code);
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, () => stop(0));
  process.on("exit", () => children.forEach(endTree));
  // Tauri ends the dev run by ending this command and holds our stdin as a pipe, so a `cargo tauri
  // dev` that gave up or was hard-killed (no signal reaches us) closes it. Watched from the first
  // moment: a wasm build may run for minutes, and nothing of it may outlive the dev run.
  process.stdin.on("end", () => stop(0));
  process.stdin.on("error", () => stop(0));
  process.stdin.resume();

  // Vite first: Tauri waits only 180 s for the dev server, a cold wasm build takes longer.
  if (plan.action === "start") {
    const viteBin = path.join(frontend, "node_modules", "vite", "bin", "vite.js");
    const vite = start(process.execPath, [viteBin], frontend);
    children.push(vite);
    vite.once("exit", (code) => {
      say(`tauri-dev: Vite ended (exit ${code})`);
      process.exit(code ?? 1);
    });
    if (!(await waitForVite(vite))) {
      say(`tauri-dev: Vite did not answer on port ${PORT} within 120 s`);
      stop(1);
    }
  }
  // What `npm run dev` did through `predev`. Vite already serves; it reloads the page when the
  // module changes, so a window that opened earlier shows the old module until the line below.
  say("tauri-dev: building the wasm module (a window that opens before the next line may show an import error; the page reloads)");
  const wasm = start("npm", ["run", "build:wasm"], frontend);
  children.push(wasm);
  const wasmCode = await new Promise((resolve) => wasm.once("exit", (code) => resolve(code)));
  if (wasmCode !== 0) {
    say("tauri-dev: npm run build:wasm failed");
    process.exit(1);
  }
  say("tauri-dev: wasm module is up to date");
  children.push(buildConnector());
}

await main();
