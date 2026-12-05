// The loader behind a catalogue font's specimen (`specs/0160-embroidery` criterion 183): a bounded
// number of requests at once, and a failure never kept for the session.

/** The drawable part of a specimen. */
export interface Specimen {
  viewBox: [number, number, number, number];
  paths: string[];
}

/** How many specimens are asked at once: a whole catalogue of tiles must not become one burst. */
const AT_ONCE = 6;

/** A loader of specimens over `fetchBytes`: one request per font at a time, a failure is not kept
 * (the next tile or reopened place asks again), a success is held for the session. */
export function specimenLoader(
  fetchBytes: (key: string, path: string) => Promise<Uint8Array>,
  read: (svg: string) => Specimen | null,
) {
  const held = new Map<string, Specimen>();
  const asked = new Map<string, Promise<Specimen | null>>();
  const waiting: (() => void)[] = [];
  let running = 0;
  const turn = async () => {
    if (running >= AT_ONCE) {
      await new Promise<void>((go) => waiting.push(go));
    }
    running += 1;
  };
  const release = () => {
    running -= 1;
    waiting.shift()?.();
  };
  return (key: string, path: string): Promise<Specimen | null> => {
    const id = `${key}\u001f${path}`;
    const done = held.get(id);
    if (done) {
      return Promise.resolve(done);
    }
    let pending = asked.get(id);
    if (!pending) {
      pending = (async () => {
        await turn();
        try {
          const bytes = await fetchBytes(key, path);
          const found = bytes.length === 0 ? null : read(new TextDecoder().decode(bytes));
          if (found) {
            held.set(id, found);
          }
          return found;
        } catch {
          return null;
        } finally {
          release();
          asked.delete(id);
        }
      })();
      asked.set(id, pending);
    }
    return pending;
  };
}
