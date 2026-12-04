// A font's specimen drawn in the toolbar ink, fitted to the box with 8 px side margins and centred;
// the quiet skeleton bar while it loads (`specs/0160-embroidery` UX notes 28.2).
import { useEffect, useState } from "react";

import { fontSpecimen, type Specimen } from "@/lib/fontSpecimen";

export function FontSpecimen({ host, path, width, height }: { host: string; path: string; width: number; height: number }) {
  const [specimen, setSpecimen] = useState<Specimen | null>(null);
  useEffect(() => {
    let live = true;
    const timer = window.setTimeout(() => void fontSpecimen(host, path).then((s) => live && setSpecimen(s)), 100);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [host, path]);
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
