import { ChevronDown, ChevronUp, Factory, Pencil, Trash2 } from "lucide-react";
import { type KeyboardEvent, type ReactNode, type Ref, useRef, useState } from "react";

import { InlinePickList, type PickRow } from "@/components/InlinePickList";
import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, SMALL_GLYPH } from "@/components/ui/looks";
import { RenameField } from "@/components/ui/rename-field";
import { ARM_TRASH } from "@/hooks/useDeleteArm";
import type { MachineProfileRow } from "@/hooks/useWorkbenches";
import { workArea } from "@/lib/addPagePlus";

const BORDER = "border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)]";

/** Marks a label control's hit area in the DOM, so a smoke check and `focus` calls find it. */
const attrs = (what: string, page: string) => ({ [`data-page-${what}`]: page });

/**
 * One 20 px box in a 24 px hit area (32 px coarse, its bottom on the frame's top edge), the rest
 * look of the view toggles (`specs/7v46-add-page-plus` UX notes §7.1). A press never reaches the
 * canvas tools (criterion 48).
 */
function LabelButton({
  name,
  tooltip,
  onClick,
  tab,
  data,
  pressed = false,
  armed = false,
  expanded,
  controls,
  buttonRef,
  onKeyDown,
  wide,
  children,
}: {
  name: string;
  tooltip: ReactNode;
  onClick?: () => void;
  tab: boolean;
  data?: Record<string, string>;
  pressed?: boolean;
  armed?: boolean;
  expanded?: boolean;
  controls?: string;
  buttonRef?: Ref<HTMLButtonElement>;
  onKeyDown?: (event: KeyboardEvent) => void;
  /** The box grows with its content (the machine button). */
  wide?: boolean;
  children: ReactNode;
}) {
  const look = armed
    ? "border border-[var(--destructive)] bg-[var(--destructive)] text-white"
    : pressed
      ? "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)]"
      : `${BORDER} text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]`;
  return (
    <Tooltip side="bottom" content={tooltip}>
      <button
        type="button"
        aria-label={name}
        aria-expanded={expanded}
        aria-controls={controls}
        ref={buttonRef}
        onKeyDown={onKeyDown}
        tabIndex={tab ? 0 : -1}
        {...data}
        onPointerDown={(event) => event.stopPropagation()}
        onContextMenu={(event) => event.preventDefault()}
        onClick={onClick}
        className={`pointer-events-auto -my-0.5 flex shrink-0 cursor-pointer items-center justify-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-8 pointer-coarse:-translate-y-1 ${wide ? "h-6" : "size-6 pointer-coarse:w-8"}`}
      >
        <span
          className={`flex h-5 items-center justify-center rounded-[5px] pointer-coarse:translate-y-1 ${wide ? "gap-1 px-1" : "w-5"} ${look}`}
        >
          {children}
        </span>
      </button>
    </Tooltip>
  );
}

/** The machine button of an output page's label and its inline list (criteria 42 to 44): the
 * family's machines, the page's own marked; a pick switches that page's machine. */
export function MachineButton({
  page,
  name,
  text,
  profiles,
  active,
  onPick,
}: {
  page: string;
  name: string;
  /** The width of the machine text in px, 0 for the glyph alone. */
  text: number;
  profiles: MachineProfileRow[];
  active: boolean;
  onPick: (profile: string) => void;
}) {
  const known = profiles.some((p) => p.name === name);
  const rows: PickRow[] = profiles.map((p) => ({ id: p.id, name: p.name, detail: workArea(p), selected: p.name === name }));
  const tip = known || profiles.length === 0 ? `Machine: ${name}` : (
    <>
      <div>{`Machine: ${name}`}</div>
      <div className="text-[var(--panel-muted-fg)]">Not in your machines</div>
    </>
  );
  return (
    <span className="relative flex shrink-0" onPointerDown={(event) => event.stopPropagation()}>
      <InlinePickList
        label={name}
        rows={rows}
        className=""
        closeOnOutside
        listLabel="Machines"
        onPick={(id) => {
          onPick(id);
          requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-page-machine="${CSS.escape(page)}"]`)?.focus());
        }}
        listClassName="pointer-events-auto absolute left-0 top-full z-50 mt-1 max-h-[188px] w-[244px] overflow-y-auto rounded-[8px] border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] p-1 shadow-[var(--panel-elevation-shadow)] pointer-coarse:max-h-[228px]"
        renderTrigger={(trigger) => (
          <span className="flex">
            <LabelButton
              name={`Machine: ${name}`}
              tooltip={tip}
              tab={active}
              data={attrs("machine", page)}
              pressed={trigger.open}
              expanded={trigger.open}
              controls={trigger.controls}
              onClick={trigger.press}
              buttonRef={trigger.buttonRef}
              onKeyDown={trigger.onKeyDown}
              wide
            >
              <Factory {...GLYPH} aria-hidden />
              {text > 0 && (
                <span className="truncate text-xs" style={{ width: text }}>
                  {name}
                </span>
              )}
              {text > 0 && (trigger.open ? <ChevronUp {...SMALL_GLYPH} aria-hidden /> : <ChevronDown {...SMALL_GLYPH} aria-hidden />)}
            </LabelButton>
          </span>
        )}
      />
    </span>
  );
}

/** Rename, a `Pencil` button (criterion 47). */
export function RenameButton({ page, name, active, onPress }: { page: string; name: string; active: boolean; onPress: () => void }) {
  return (
    <LabelButton name="Rename page" tooltip="Rename page" tab={active} data={attrs("rename", page)} onClick={onPress}>
      <Pencil {...GLYPH} aria-hidden />
      <span className="sr-only">{name}</span>
    </LabelButton>
  );
}

/** Delete page, armed (criteria 45, 46): the first press arms, the second after 400 ms deletes. */
export function DeleteButton({
  page,
  name,
  armed,
  active,
  onPress,
}: {
  page: string;
  name: string;
  armed: boolean;
  active: boolean;
  onPress: () => void;
}) {
  const label = armed ? `Press again to delete ${name}` : "Delete page";
  return (
    <LabelButton
      name={label}
      tooltip={label}
      tab={active}
      armed={armed}
      data={{ ...attrs("delete", page), [ARM_TRASH]: page }}
      onClick={onPress}
    >
      <Trash2 {...GLYPH} aria-hidden />
    </LabelButton>
  );
}

/** The name as a text field in place at the label (criterion 47): Enter commits, Escape cancels,
 * a blank name closes with the old one. */
export function PageRename({
  name,
  width,
  onDone,
}: {
  name: string;
  /** The widest the field may be (the frame's width, at least 96 px). */
  width: number;
  onDone: (name: string | null) => void;
}) {
  const [value, setValue] = useState(name);
  const done = useRef(false);
  const finish = (commit: boolean) => {
    if (done.current) return;
    done.current = true;
    onDone(commit && value.trim() !== "" ? value : null);
  };
  return (
    <RenameField
      height={20}
      aria-label={`Name of ${name}`}
      value={value}
      style={{ width: Math.min(Math.max(96, value.length * 7.5 + 16), Math.max(width, 96)) }}
      className="pointer-events-auto"
      inputRef={(el) => {
        if (el && document.activeElement !== el) {
          el.focus();
          el.select();
        }
      }}
      onPointerDown={(event) => event.stopPropagation()}
      onChange={(event) => setValue(event.target.value)}
      onBlur={() => finish(true)}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === "Enter") {
          event.preventDefault();
          finish(true);
        } else if (event.key === "Escape") {
          event.preventDefault();
          finish(false);
        }
      }}
    />
  );
}
