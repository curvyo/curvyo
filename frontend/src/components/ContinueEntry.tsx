import { type LucideIcon, StepBack, StepForward } from "lucide-react";

import { Button } from "@/components/ui/button";
import { type Flow, earlierCause, entryName, hasMap, laterCause } from "@/lib/continueJob";
import { formatCount } from "@/lib/connectorText";
import { STOPPED_AT_CHANGE } from "@/lib/continueTool";
import { type ListEntry } from "@/lib/jobList";

/** Why Earlier and Later are greyed while the line is on its way. */
const SENDING = "Sending";

const TEXT = "text-xs text-[var(--toolbar-icon)]";
const MUTED = "text-xs text-[var(--panel-muted-fg)]";

/**
 * The Entry group of a mill's Continue bar (`specs/x0k2-continue-job` ux-notes 5, 7): the entry's name and
 * line with Earlier and Later. While the entry waits for the tool change it shows "Stopped at a tool change"
 * and keeps the two buttons greyed with that cause (criterion 16); the line is hidden.
 */
export function EntryGroup({
  row,
  back,
  waits,
  line,
  sending,
  onBack,
}: {
  row: ListEntry;
  back: Flow["back"];
  /** The entry waits for the tool change or the measurement. */
  waits: boolean;
  line: number;
  sending: boolean;
  /** Earlier or Later was pressed: the new count of steps back. */
  onBack: (back: number) => void;
}) {
  const mapped = hasMap(row);
  return (
    <div role="group" aria-label="Entry" className="flex items-center gap-1">
      <span className={waits ? MUTED : TEXT}>{waits ? STOPPED_AT_CHANGE : entryName(row, back)}</span>
      {mapped && !waits ? <span className={`${MUTED} tabular-nums`}>line {formatCount(line)}</span> : null}
      {mapped ? (
        <>
          <EntryButton
            name="Earlier entry"
            tip="Earlier"
            cause={waits ? STOPPED_AT_CHANGE : sending ? SENDING : earlierCause(row, back)}
            data="data-earlier"
            icon={StepBack}
            onPress={() => onBack(back + 1)}
          />
          <EntryButton
            name="Later entry"
            tip="Later"
            cause={waits ? STOPPED_AT_CHANGE : sending ? SENDING : laterCause(back)}
            data="data-later"
            icon={StepForward}
            onPress={() => onBack(back - 1)}
          />
        </>
      ) : null}
    </div>
  );
}

/** Earlier or Later: greyed in place with its cause as the tooltip's second line (the bar's rule). */
function EntryButton({
  name,
  tip,
  cause,
  data,
  icon,
  onPress,
}: {
  name: string;
  tip: string;
  cause: string | null;
  data: string;
  icon: LucideIcon;
  onPress: () => void;
}) {
  return (
    <Button
      icon={icon}
      size="bar"
      aria-label={name}
      aria-disabled={cause !== null || undefined}
      aria-description={cause ?? undefined}
      tooltip={cause === null ? tip : `${tip}\n${cause}`}
      {...{ [data]: "" }}
      onClick={() => {
        if (cause === null) onPress();
      }}
    >
      {tip}
    </Button>
  );
}
