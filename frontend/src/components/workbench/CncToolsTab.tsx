import { type KeyboardEvent, useState } from "react";
import { BookmarkPlus, Copy, Plus, Trash2 } from "lucide-react";

import { LibrarySyncToggle } from "@/components/LibrarySyncToggle";
import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import type { ManufacturingView, WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { CncFeedRow, CncTool } from "@/lib/cncView";
import type { LibrarySyncApi } from "@/lib/devicesApi";
import { librarySyncOn } from "@/lib/librarySyncView";
import { unitGutter } from "@/lib/unitGutter";

/** The heading look of the Tools section (`0113` 4.1). */
const HEADING = "text-[11px] font-semibold text-[var(--panel-muted-fg)]";
/** The tool kinds of the add bar, in its order, with their words (`0161` 18.5). */
const KINDS = [
  { kind: "flat", word: "Flat end mill", add: "Add flat end mill" },
  { kind: "ball", word: "Ball end mill", add: "Add ball end mill" },
  { kind: "v_bit", word: "V-bit", add: "Add V-bit" },
  { kind: "drill", word: "Drill", add: "Add drill" },
] as const;

export type ToolKind = (typeof KINDS)[number]["kind"];

/** The body outline of each kind's glyph: square, round, pointed or drill end (`0161` 18.5, 19.4). */
const BODIES: Record<ToolKind, string> = {
  flat: "5.25,6 10.75,6 10.75,15 5.25,15",
  ball: "5.25,6 10.75,6 10.75,12.5 8,15 5.25,12.5",
  v_bit: "5.25,6 10.75,6 8,15",
  drill: "5.25,6 10.75,6 10.75,13 8,15 5.25,13",
};

/** A tool's glyph (`0161` 18.5, N25): the shank and the body of its kind, 16 grid, ink. */
export function CncToolGlyph({ kind, size = 16 }: { kind: ToolKind; size?: number }) {
  const body = BODIES[kind];
  const flutes = kind === "v_bit" ? [] : kind === "flat" ? ["5.25,9 10.75,7", "5.25,13 10.75,11"] : ["5.25,9 10.75,7", "5.25,12 10.75,10"];
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinejoin="round" aria-hidden className="shrink-0">
      <polygon points="6.25,1 9.75,1 9.75,6 6.25,6" />
      <polygon points={body} />
      {flutes.map((f) => (
        <polyline key={f} points={f} strokeWidth={1} />
      ))}
    </svg>
  );
}

/** The add bar (`0161` 18.5, N24): one 28 px glyph button per kind, one Tab stop, arrows move. */
function ToolAddBar({ onAdd }: { onAdd: (kind: ToolKind) => void }) {
  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
    const buttons = Array.from(event.currentTarget.querySelectorAll<HTMLButtonElement>("button"));
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (at < 0) return;
    event.preventDefault();
    const to = event.key === "ArrowRight" ? at + 1 : at - 1;
    buttons[(to + buttons.length) % buttons.length]?.focus();
  };
  return (
    <div role="toolbar" aria-label="Add tool" className="flex gap-1" onKeyDown={move}>
      {/* Each names what it adds (UX review 2026-12 P2 14). */}
      {KINDS.map(({ kind, add }, index) => (
        <Tooltip key={kind} side="left" content={add}>
          <button
            type="button"
            aria-label={add}
            tabIndex={index === 0 ? 0 : -1}
            className="flex h-7 w-7 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9 pointer-coarse:w-9"
            onClick={() => onAdd(kind)}
          >
            <CncToolGlyph kind={kind} />
          </button>
        </Tooltip>
      ))}
    </div>
  );
}

interface FamilyTabProps {
  view: ManufacturingView;
  workbenches: WorkbenchesApi;
  library?: LibrarySyncApi;
  onReturnFocus: () => void;
}

/** A committed text field: `"committed"`, or the session's message as `invalid:`. */
function field(
  key: string,
  label: string,
  unit: string,
  shown: string,
  width: number,
  commit: (text: string) => string,
  onReturnFocus: () => void,
  autoFocus = false,
) {
  const messages: Record<string, string> = {};
  return (
    <EntryField
      key={key}
      label={unit ? `${label}, ${unit}` : label}
      prefix={label}
      shown={shown}
      mixed={false}
      suffix={unit || undefined}
      // The unit's measured room keeps value and unit apart (UX review 2026-12 P1 3).
      gutter={unit ? unitGutter(unit) : undefined}
      width={width}
      align={unit ? "right" : "left"}
      onSubmit={(text) => {
        const message = commit(text);
        if (message === "") return "committed";
        messages[key] = message;
        return `invalid:${key}`;
      }}
      messages={messages}
      onReturnFocus={onReturnFocus}
      commitOnBlur
      autoFocus={autoFocus}
    />
  );
}

/** Each field with the kinds that have it (`0161` 18.5, 19.4). */
const FEED_KEYS = ["feed_mm_min", "plunge_mm_min", "rpm", "step_down_mm"] as const;

const TOOL_FIELDS: { label: string; unit: string; key: Exclude<keyof CncTool["numbers"], "kind">; kinds: readonly ToolKind[] }[] = [
  { label: "Angle", unit: "°", key: "angle_deg", kinds: ["v_bit"] },
  { label: "Diameter", unit: "mm", key: "diameter_mm", kinds: ["flat", "ball", "v_bit", "drill"] },
  { label: "Tip", unit: "mm", key: "tip_mm", kinds: ["v_bit"] },
  { label: "Flutes", unit: "", key: "flutes", kinds: ["flat", "ball"] },
  { label: "Feed", unit: "mm/min", key: "feed_mm_min", kinds: ["flat", "ball", "v_bit"] },
  { label: "Plunge", unit: "mm/min", key: "plunge_mm_min", kinds: ["flat", "ball", "v_bit", "drill"] },
  { label: "Spindle", unit: "rpm", key: "rpm", kinds: ["flat", "ball", "v_bit", "drill"] },
  { label: "Step-down", unit: "mm", key: "step_down_mm", kinds: ["flat", "ball", "v_bit"] },
];

/** The armed text, its name cut so it keeps 70 characters (`ux-notes.md` 20.1). */
function armText(name: string): string {
  const head = "Press again to delete ";
  const tail = ". Pages keep their copy.";
  const room = 70 - head.length - tail.length;
  return `${head}${name.length > room ? `${name.slice(0, room - 1)}…` : name}${tail}`;
}

const ICON =
  "flex size-6 shrink-0 items-center justify-center rounded text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";
const MUTED = "text-[11px] text-[var(--panel-muted-fg)]";

/** A name typed in place: Enter or leaving commits, Escape cancels (`ux-notes.md` 20.1). */
function RenameField({ name, label, onDone }: { name: string; label: string; onDone: (text: string | null) => void }) {
  const [text, setText] = useState(name);
  return (
    <input
      autoFocus
      aria-label={label}
      maxLength={40}
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => onDone(text)}
      onKeyDown={(e) => {
        if (e.key === "Enter") onDone(text);
        if (e.key === "Escape") onDone(null);
        e.stopPropagation();
      }}
      className="h-7 min-w-0 flex-1 rounded border border-[var(--field-border)] bg-[var(--field-bg,white)] px-2 text-sm text-[var(--toolbar-icon)]"
    />
  );
}

/** The numbers of a Feeds block as plain lines (a built-in or a copy). */
function plainFeeds(kind: string, row: Partial<CncFeedRow>): string {
  const parts = [
    kind === "drill" ? null : `Feed ${row.feed_mm_min} mm/min`,
    `Plunge ${row.plunge_mm_min} mm/min`,
    `Spindle ${row.rpm} rpm`,
    kind === "drill" ? null : `Step-down ${row.step_down_mm} mm`,
  ];
  return parts.filter(Boolean).join(" · ");
}

/**
 * The Tools tab of a CNC page (`0161` criteria 61 to 65, `ux-notes.md` 20): the maker's library,
 * the same on every CNC page: the four built-ins (read-only, plain lines), the own tools by name
 * with rename, Duplicate, the sync toggle and the armed trash, then "In this project" with the
 * copies the library lacks and Save to library; an unfolded own tool shows its fields and its
 * Feeds table (Default, the material rows, "+ Material").
 */
export function CncToolsTab({ view, workbenches, library, onReturnFocus }: FamilyTabProps) {
  const [unfolded, setUnfolded] = useState<string | null>(null);
  const [armed, setArmed] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [renamingRow, setRenamingRow] = useState<string | null>(null);
  /** The tool just added: its Diameter field takes focus when it mounts (UX 18.5). */
  const [added, setAdded] = useState<string | null>(null);
  const cnc = view.cnc;
  if (!cnc) return null;
  const api = workbenches.cnc;
  const listed = cnc.tools.filter((t) => t.section === "builtin" || t.section === "own");
  const project = cnc.tools.filter((t) => t.section === "project");
  const damaged = cnc.tools.filter((t) => t.section === "damaged");
  const row = (tool: CncTool) => {
    const own = tool.section === "own";
    const kind = tool.numbers.kind ?? "flat";
    const duplicate = () => {
      const id = api.duplicateTool(tool.id);
      if (id) {
        setUnfolded(id);
        setRenaming(id);
      }
    };
    return (
      <li
        key={tool.id}
        className="flex flex-col gap-1 rounded-md px-1 py-1"
        style={armed === tool.id ? { background: "color-mix(in srgb, var(--destructive) 12%, transparent)" } : undefined}
        onKeyDown={(e) => {
          if (e.key === "F2" && own) {
            e.preventDefault();
            setRenaming(tool.id);
          }
          if (e.key.toLowerCase() === "d" && (e.ctrlKey || e.metaKey)) {
            e.preventDefault();
            duplicate();
          }
        }}
      >
        <div className="flex min-h-10 items-center gap-1 pointer-coarse:min-h-12">
          {renaming === tool.id ? (
            <RenameField
              name={tool.name}
              label="Tool name"
              onDone={(text) => {
                if (text !== null) api.renameTool(tool.id, text);
                setRenaming(null);
              }}
            />
          ) : (
            <button
              type="button"
              aria-label={`${tool.name}, ${tool.line2}`}
              aria-expanded={unfolded === tool.id}
              className="flex min-w-0 flex-1 flex-col items-start text-left outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
              onClick={() => {
                setAdded(null);
                setUnfolded(unfolded === tool.id ? null : tool.id);
              }}
              onDoubleClick={() => own && setRenaming(tool.id)}
            >
              <span className="flex max-w-full items-center gap-1 truncate text-sm text-[var(--toolbar-icon)]">
                <CncToolGlyph kind={kind} />
                <span className="truncate">{tool.name}</span>
              </span>
              {/* One line, truncated: the full text is in the row's name (the 40 px row rule). */}
              <span className={`${MUTED} w-full truncate`}>{tool.section === "project" ? "Not in your library" : tool.line2}</span>
            </button>
          )}
          <Tooltip side="left" content="Duplicate">
            <button type="button" aria-label={`Duplicate ${tool.name}`} className={ICON} onClick={duplicate}>
              <Copy size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
            </button>
          </Tooltip>
          {own && library ? (
            <LibrarySyncToggle
              name={tool.name}
              on={librarySyncOn(library.view, "tools", tool.id)}
              view={library.view}
              onToggle={() => library.switch("tool", tool.id, !librarySyncOn(library.view, "tools", tool.id))}
              slot="flex h-6 w-6"
            />
          ) : null}
          {own ? (
            <Tooltip side="left" content={armed === tool.id ? armText(tool.name) : "Delete"}>
              <button
                type="button"
                aria-label={armed === tool.id ? armText(tool.name) : `Delete ${tool.name}`}
                className={ICON}
                onBlur={() => setArmed(null)}
                onClick={() => {
                  if (armed === tool.id) {
                    api.removeTool(tool.id);
                    setArmed(null);
                  } else setArmed(tool.id);
                }}
              >
                <Trash2 size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
              </button>
            </Tooltip>
          ) : tool.section === "project" ? (
            <Tooltip side="left" content="Save to library">
              <button type="button" aria-label={`Save ${tool.name} to library`} className={ICON} onClick={() => api.saveTool(tool.id)}>
                <BookmarkPlus size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
              </button>
            </Tooltip>
          ) : null}
        </div>
        {unfolded === tool.id ? (
          <div className="flex flex-col gap-1 border-l-2 border-[var(--editor-accent)] pl-3">
            {own ? (
              <div className="flex flex-wrap gap-1">
                {TOOL_FIELDS.filter((f) => f.kinds.includes(kind) && !(FEED_KEYS as readonly string[]).includes(f.key)).map((f) =>
                  field(f.key, f.label, f.unit, String(tool.numbers[f.key] ?? ""), 228, (text) => api.setTool(tool.id, f.key, text), onReturnFocus, added === tool.id && f.key === "diameter_mm"),
                )}
              </div>
            ) : (
              <p className={MUTED}>{tool.line2}</p>
            )}
            <h4 className={HEADING}>Feeds</h4>
            <div className="flex flex-col gap-1">
              <span className="flex h-6 items-center text-xs font-semibold text-[var(--toolbar-icon)]">Default</span>
              {own ? (
                <div className="flex flex-wrap gap-1">
                  {TOOL_FIELDS.filter((f) => f.kinds.includes(kind) && (FEED_KEYS as readonly string[]).includes(f.key)).map((f) =>
                    field(f.key, f.label, f.unit, String(tool.numbers[f.key] ?? ""), 228, (text) => api.setTool(tool.id, f.key, text), onReturnFocus),
                  )}
                </div>
              ) : (
                <p className={MUTED}>{plainFeeds(kind, tool.numbers)}</p>
              )}
            </div>
            {tool.feeds.map((feed, index) => {
              const key = `${tool.id}:${index}`;
              return (
                <div key={key} className="flex flex-col gap-1">
                  <div className="flex h-6 items-center gap-1">
                    {renamingRow === key ? (
                      <RenameField
                        name={feed.material}
                        label="Material name"
                        onDone={(text) => {
                          if (text !== null && text.trim() !== "") api.setFeed(tool.id, index, "material", text);
                          setRenamingRow(null);
                        }}
                      />
                    ) : (
                      <span
                        role={own ? "button" : undefined}
                        tabIndex={own ? 0 : undefined}
                        className="min-w-0 flex-1 truncate text-xs font-semibold text-[var(--toolbar-icon)]"
                        onDoubleClick={() => own && setRenamingRow(key)}
                        onKeyDown={(e) => {
                          if (e.key === "F2" && own) {
                            e.preventDefault();
                            e.stopPropagation();
                            setRenamingRow(key);
                          }
                        }}
                      >
                        {feed.material}
                      </span>
                    )}
                    {own ? (
                      <Tooltip side="left" content={armed === key ? "Press again to delete" : "Delete"}>
                        <button
                          type="button"
                          aria-label={armed === key ? `Press again to delete ${feed.material}` : `Delete ${feed.material}`}
                          className={ICON}
                          onBlur={() => setArmed(null)}
                          onClick={() => {
                            if (armed === key) {
                              api.removeFeed(tool.id, index);
                              setArmed(null);
                            } else setArmed(key);
                          }}
                        >
                          <Trash2 size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
                        </button>
                      </Tooltip>
                    ) : null}
                  </div>
                  {own ? (
                    <div className="flex flex-wrap gap-1">
                      {TOOL_FIELDS.filter((f) => f.kinds.includes(kind) && (FEED_KEYS as readonly string[]).includes(f.key)).map((f) =>
                        field(`${key}:${f.key}`, f.label, f.unit, String(feed[f.key as keyof CncFeedRow] ?? ""), 228, (text) => api.setFeed(tool.id, index, f.key, text), onReturnFocus),
                      )}
                    </div>
                  ) : (
                    <p className={MUTED}>{plainFeeds(kind, feed)}</p>
                  )}
                </div>
              );
            })}
            {own ? (
              <Button
                icon={Plus}
                className="w-[228px]"
                onClick={() => {
                  const index = api.addFeed(tool.id);
                  if (index >= 0) setRenamingRow(`${tool.id}:${index}`);
                }}
              >
                Material
              </Button>
            ) : null}
          </div>
        ) : null}
      </li>
    );
  };
  return (
    <section aria-label="Tools" className="flex flex-col gap-2">
      <div className="flex items-center justify-between">
        <h3 className={HEADING}>Tools</h3>
        <ToolAddBar
          onAdd={(kind) => {
            const id = api.addTool(kind);
            if (id === "") return;
            setUnfolded(id);
            setAdded(id);
          }}
        />
      </div>
      <ul role="list" className="flex flex-col">
        {listed.map(row)}
      </ul>
      {project.length > 0 ? (
        <>
          <h3 className={HEADING}>In this project</h3>
          <ul role="list" className="flex flex-col">
            {project.map(row)}
          </ul>
        </>
      ) : null}
      {damaged.map((tool) => (
        <div key={tool.id} className="flex flex-col px-1">
          <span className="text-sm text-[var(--toolbar-icon)]">{tool.name}</span>
          <span className={MUTED}>{tool.line2}</span>
        </div>
      ))}
    </section>
  );
}
