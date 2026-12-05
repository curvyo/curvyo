// A font's specimen drawn in the toolbar ink, fitted to the box with 8 px side margins and centred;
// the quiet skeleton bar while it loads, and the font's name with "No preview" when it cannot be
// had (`specs/0160-embroidery` UX notes 28.2 and 29.1; never an endless skeleton).
import { useEffect, useState } from "react";

import { fontSpecimen, type Specimen } from "@/lib/fontSpecimen";

export function FontSpecimen({
  host,
  path,
  name,
  width,
  height,
}: {
  host: string;
  path: string;
  name: string;
  width: number;
  height: number;
}) {
  const id = `${host}\u001f${path}`;
  // The answer for one font; `null` inside is a failure. Another font's answer is not this one's.
  const [answer, setAnswer] = useState<{ id: string; specimen: Specimen | null } | null>(null);
  const here = answer?.id === id ? answer : null;
  const specimen = here?.specimen ?? null;
  const failed = here !== null && here.specimen === null;
  useEffect(() => {
    let live = true;
    const timer = window.setTimeout(
      () =>
        void fontSpecimen(host, path).then((s) => {
          if (live) {
            setAnswer({ id, specimen: s });
          }
        }),
      100,
    );
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [host, path, id]);
  if (failed) {
    return (
      <span className="flex max-w-full flex-col items-center px-2 text-center" style={{ width }}>
        <span className="max-w-full truncate text-sm text-[var(--toolbar-icon)]">{name}</span>
        <span className="max-w-full truncate text-[11px] leading-none text-[var(--panel-muted-fg)]">No preview</span>
      </span>
    );
  }
  if (!specimen) {
    return <span aria-hidden className="block rounded-[3px] bg-[var(--tile-skeleton)]" style={{ width: width * 0.6, height: Math.max(4, height / 4) }} />;
  }
  return (
    <svg
      aria-hidden
      viewBox={specimen.viewBox.join(" ")}
      preserveAspectRatio="xMidYMid meet"
      style={{ width: Math.max(8, width - 16), height }}
      fill="currentColor"
      className="text-[var(--toolbar-icon)]"
    >
      {specimen.paths.map((d, n) => (
        <path key={n} d={d} />
      ))}
    </svg>
  );
}
