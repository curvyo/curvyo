// The page's busy state while a file is read (`specs/0024-svg-import-export` criterion 7).

/** From this size on, a notice says the file is being read (`0024` UX notes, "Large files"). */
const BUSY_NOTICE_BYTES = 1024 * 1024;

/** Runs `work` with the page busy (`0024` criterion 7): the cursor `wait`, `aria-busy` on the
 * root so input and chords wait, one frame painted first, and from 1 MiB a notice.
 *
 * `notice` and `work` run only after `ready`, the load of the wasm module: a file handed over at
 * launch (`specs/0001-project-file-foundation` criterion 5) arrives before it. */
export async function whileBusy<T>(
  ready: () => Promise<void>,
  show: (notice: string, ms: number) => void,
  bytes: number,
  notice: () => string,
  work: () => Promise<T> | T,
): Promise<T> {
  const large = bytes >= BUSY_NOTICE_BYTES;
  const root = document.documentElement;
  root.setAttribute("aria-busy", "true");
  root.style.cursor = "wait";
  try {
    await ready();
    if (large) {
      show(notice(), 600_000);
    }
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    return await work();
  } finally {
    root.removeAttribute("aria-busy");
    root.style.cursor = "";
    if (large) {
      show("", 1);
    }
  }
}
