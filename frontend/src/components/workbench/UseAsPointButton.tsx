import { MapPinPlus } from "lucide-react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import type { FixturesApi } from "@/hooks/useFixtures";
import type { FixtureRow } from "@/lib/fixturesView";

/** The tooltip of a greyed button (`specs/0140-laser-positioning` `ux-notes.md` LP26). */
const FULL = "100 points at most";

/**
 * "Use as reference point" at the end of a pin's or grid's unfolded body (`specs/0140-laser-positioning`
 * criterion 14, `ux-notes.md` LP25, LP26): the session copies the fixture's origin into the page's
 * or the profile's list and answers the sentence the status line says once. Absent while the
 * session offers no button (other kinds, a read-only set); greyed at 100 points.
 */
export function UseAsPointButton({ row, api }: { row: FixtureRow; api: FixturesApi }) {
  const [said, setSaid] = useState("");
  const offer = api.pointOffers.get(row.id);
  if (offer === undefined) return null;
  const label = `Use ${row.name} as reference point`;
  return (
    <div className="flex flex-col">
      <Button
        icon={MapPinPlus}
        aria-label={label}
        aria-disabled={offer.full || undefined}
        aria-description={offer.full ? FULL : undefined}
        tooltip={offer.full ? FULL : label}
        onClick={() => setSaid(api.useAsReferencePoint(row.id))}
      >
        Use as reference point
      </Button>
      <p role="status" className="sr-only">
        {said}
      </p>
    </div>
  );
}
