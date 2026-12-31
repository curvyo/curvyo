/**
 * Forget pairing in a connector's row (`specs/0177` ux-notes 9): the pairing goes for every
 * machine of the app that uses the connector.
 */
import { Unlink } from "lucide-react";
import { useState } from "react";

import { ARMED, BUTTON, OUTLINE } from "@/components/panel/devicesUi";
import { Tooltip } from "@/components/ui/tooltip";
import { RowFailure } from "@/components/workbench/ConnectorMachineList";
import { GLYPH } from "@/components/workbench/machineStyles";
import { useArm } from "@/hooks/useArm";
import { forgetArmedName } from "@/lib/connectorListRows";
import { FORGET_FAILED_TEXT } from "@/lib/connectorText";
import { forgetPairing } from "@/lib/forgetPairing";

export function ForgetPairingRow({ connector, profileId, all }: { connector: string; profileId: string; all: readonly string[] }) {
  const arm = useArm(`forget-pairing-${profileId}`);
  const [failed, setFailed] = useState(false);
  const name = arm.armed ? forgetArmedName(connector, all.length) : "Forget pairing";
  return (
    <div {...arm.zone} className="flex flex-col gap-1">
      <Tooltip content={name} side="bottom">
        <button
          type="button"
          aria-label={name}
          {...arm.control}
          className={`${BUTTON} ${arm.armed ? ARMED : OUTLINE} w-[228px]`}
          onClick={(event) => {
            const section = event.currentTarget.closest("section");
            setFailed(false);
            arm.press(() => {
              void forgetPairing(profileId, all).then(
                // The row leaves with its pairing: the focus goes to what is left of the list.
                () => requestAnimationFrame(() => section?.querySelector<HTMLElement>("button")?.focus()),
                () => setFailed(true),
              );
              return "";
            });
          }}
        >
          <Unlink {...GLYPH} />
          Forget pairing
        </button>
      </Tooltip>
      {failed ? <RowFailure text={FORGET_FAILED_TEXT} /> : null}
    </div>
  );
}
