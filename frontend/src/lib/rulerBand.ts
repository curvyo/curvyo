// How the ruler band looks while a CNC page's 3D view shows. Pure, so the tests load it without a
// bundler.

/** The inline styles of the ruler band: in the 3D view the marks, the unit and the edges are
 * hidden and the band takes the 3D view's pasteboard ground, so no white band stays where the
 * rulers were (UX review 2026-12 P2 22, R3); else the rulers' own look. */
export function rulerBand(threeD: boolean): { marks: string; strip: string; corner: string; ink: string; edge: string } {
  return threeD
    ? { marks: "hidden", strip: "var(--pasteboard-bg)", corner: "var(--pasteboard-bg)", ink: "transparent", edge: "transparent" }
    : { marks: "", strip: "", corner: "var(--ruler-bg)", ink: "var(--panel-muted-fg)", edge: "var(--ruler-edge)" };
}
