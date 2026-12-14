// The Program group of the Settings tab (`specs/3q0n-machine-setup-and-jog` slice 3, UX notes
// section 4): the header and footer lines of the job file, one multi-line field each. They are
// profile data of the machine, saved like a Machines tab field on blur; not a setting of the
// controller, so no dot, no revert, no lock, and not part of Write or of the Load/Save file. A
// member and a built-in machine see the same text read-only.
import { TriangleAlert } from "lucide-react";
import { useId, useState } from "react";

import { SECTION_HEADING } from "@/components/ui/looks";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { PROGRAM_FIELDS, type ProgramView, programCount, programRows } from "@/lib/machineSettingsView";

const MUTED = "text-xs text-[var(--panel-muted-fg)]";
const MONO = "font-mono text-xs";

/** The sentences under a field, linked to it as its description. */
function Flags({ id, flags, cut }: { id: string; flags: string[]; cut: string | null }) {
  if (flags.length === 0 && cut === null) return null;
  return (
    <ul id={id} className="mt-1 flex flex-col gap-0.5">
      {flags.map((flag) => (
        <li key={flag} className={`flex items-start gap-1 ${MUTED}`}>
          <TriangleAlert size={12} aria-hidden className="mt-0.5 shrink-0" />
          {flag}
        </li>
      ))}
      {cut === null ? null : <li className={MUTED}>{cut}</li>}
    </ul>
  );
}

function ReadOnlyLines({ label, text, flags }: { label: string; text: string; flags: string[] }) {
  const id = useId();
  const labelId = `${id}-label`;
  const flagsId = `${id}-flags`;
  return (
    <div className="pb-2">
      <div id={labelId} className="flex h-7 items-center text-sm text-[var(--toolbar-icon)]">
        {label}
      </div>
      {/* A value, not a control: it is no Tab stop; the label names it, the flags describe it. */}
      <div
        role="textbox"
        aria-readonly="true"
        aria-multiline="true"
        aria-labelledby={labelId}
        aria-describedby={flags.length > 0 ? flagsId : undefined}
        className={`${MONO} whitespace-pre-wrap break-all ${text === "" ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"}`}
      >
        {text === "" ? "None" : text}
      </div>
      <Flags id={flagsId} flags={flags} cut={null} />
    </div>
  );
}

function EditableLines({
  label,
  fieldKey,
  text,
  flags,
  machineId,
  workbenches,
}: {
  label: string;
  fieldKey: string;
  text: string;
  flags: string[];
  machineId: string;
  workbenches: WorkbenchesApi;
}) {
  // What the maker is typing; `null` while the field shows the profile's text (so an undo shows).
  const [draft, setDraft] = useState<string | null>(null);
  const [cut, setCut] = useState<string | null>(null);
  const id = useId();
  const flagsId = `${id}-flags`;
  const shown = draft ?? text;
  const described = flags.length > 0 || cut !== null;
  return (
    <div className="pb-2">
      <label htmlFor={`${id}-field`} className="flex h-7 items-center text-sm text-[var(--toolbar-icon)]">
        {label}
      </label>
      <textarea
        id={`${id}-field`}
        rows={programRows(shown)}
        value={shown}
        spellCheck={false}
        aria-describedby={described ? flagsId : undefined}
        className={`${MONO} w-full resize-none rounded-[5px] border border-[var(--field-border)] bg-[var(--field-bg)] px-2 py-1 text-[var(--toolbar-icon)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]`}
        onChange={(event) => {
          // A longer paste keeps what fits; the sentence says what was cut (UX 4.2).
          const limited = workbenches.machines.programLimit(event.target.value);
          setDraft(limited?.text ?? event.target.value);
          setCut(limited?.cut ?? null);
        }}
        onBlur={() => {
          if (draft !== null && draft !== text) workbenches.machines.set(machineId, fieldKey, draft);
          setDraft(null);
          setCut(null);
        }}
        onKeyDown={(event) => {
          // Escape reverts the field's own edit; the pane keeps its place.
          if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            setDraft(null);
            setCut(null);
          }
        }}
      />
      <Flags id={flagsId} flags={flags} cut={cut} />
    </div>
  );
}

export function ProgramGroup({
  program,
  machineId,
  workbenches,
  index,
}: {
  program: ProgramView;
  machineId: string;
  workbenches: WorkbenchesApi;
  index: number;
}) {
  const headingId = `group-program-${index}`;
  return (
    <section
      aria-labelledby={headingId}
      className={index === 0 ? "" : "mt-2 border-t border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] pt-2"}
    >
      <h3
        id={headingId}
        className={`${SECTION_HEADING} sticky top-0 z-10 flex h-7 items-center gap-1.5 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)]`}
      >
        Program
        <span className="text-[11px] font-normal text-[var(--panel-muted-fg)]">{programCount()}</span>
      </h3>
      {PROGRAM_FIELDS.map(({ key, label }) => {
        const text = key === "program_header" ? program.header : program.footer;
        const flags = key === "program_header" ? program.header_flags : program.footer_flags;
        return program.editable ? (
          <EditableLines
            key={key}
            label={label}
            fieldKey={key}
            text={text}
            flags={flags}
            machineId={machineId}
            workbenches={workbenches}
          />
        ) : (
          <ReadOnlyLines key={key} label={label} text={text} flags={flags} />
        );
      })}
    </section>
  );
}
