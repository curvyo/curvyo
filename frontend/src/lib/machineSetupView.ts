/**
 * The Machine pane's Set up tab (`specs/3q0n-machine-setup-and-jog` slice 1b, UX notes section 2):
 * the session's view of the assistant as the panel reads it, the steps with their questions, and
 * the words of the summaries. Pure, so it is tested without a window; the rule that turns answers
 * into values is the session's (`curvyo-library-core`'s `propose`).
 */
import type { SettingRow } from "./machineSettingsView.ts";

/** The words the record stores for each answer (`MachineShape`); `unknown` is "I don't know". */
export type Answers = Partial<Record<AnswerField, string>>;

export type AnswerField =
  | "kind"
  | "rigidity"
  | "drive_x"
  | "drive_y"
  | "drive_z"
  | "kinematics"
  | "limit_switches";

export interface SetupRow extends SettingRow {
  /** The value the controller has, `null` before a read. */
  read: string | null;
  mark: "plain" | "raise" | "your_value";
}

export interface SetupField {
  key: string;
  name: string;
  unit: string;
  value: string;
}

export interface SetupView {
  available: boolean;
  mill: boolean;
  has_answers: boolean;
  answers: Answers;
  rigidity_prefill: string | null;
  read: boolean;
  class_line: string;
  notes: string[];
  rows: SetupRow[];
  fields: SetupField[];
  write: { enabled: boolean; cause: string | null; busy: boolean };
  write_count: number;
  failure: string | null;
}

/** The session's JSON as a view; `null` for anything else or for "not available" (a member). */
export function decodeSetupView(text: string): SetupView | null {
  try {
    const parsed = JSON.parse(text) as SetupView | null;
    return parsed !== null && typeof parsed === "object" && parsed.available === true ? parsed : null;
  } catch {
    return null;
  }
}

export type StepId = "look" | "drives" | "limits" | "values" | "test";

export const STEP_TITLES: Record<StepId, string> = {
  look: "What it looks like",
  drives: "Drives and frame",
  limits: "Limit switches",
  values: "Safe values",
  test: "Test runs",
};

/** The five steps in order: four of slice 1b, Test runs of slice 4b. */
export const STEPS: readonly StepId[] = ["look", "drives", "limits", "values", "test"];

/** "Step 2 of 5"; a mill counts the steps of the tool change too (`count`, slice 7). */
export function stepFooter(step: number, count: number = STEPS.length): string {
  return `Step ${step + 1} of ${count}`;
}

/** The questions a step asks, by answer field; Safe values asks none. */
export function questionsOf(step: StepId, mill: boolean): AnswerField[] {
  switch (step) {
    case "look":
      return ["kind", "kinematics"];
    case "drives":
      return mill ? ["drive_x", "drive_y", "drive_z", "rigidity"] : ["drive_x", "drive_y"];
    case "limits":
      return ["limit_switches"];
    case "values":
    case "test":
      return [];
  }
}

/** The answers of a step as the session takes them: what is picked, and "unknown" for the rest
 * when `rest` is set ("I don't know" keeps the picks and guesses the others, UX 2.3). */
export function stepAnswers(
  step: StepId,
  mill: boolean,
  draft: Answers,
  rest: "leave" | "unknown",
): Answers {
  const out: Answers = {};
  for (const field of questionsOf(step, mill)) {
    const picked = draft[field];
    if (picked !== undefined && picked !== "") out[field] = picked;
    else if (rest === "unknown") out[field] = "unknown";
  }
  return out;
}

/** Every question of the step has an answer (Next is greyed until then). */
export function stepAnswered(step: StepId, mill: boolean, draft: Answers): boolean {
  return questionsOf(step, mill).every((f) => (draft[f] ?? "") !== "");
}

const KIND_WORDS: Record<string, string> = {
  diode: "Diode",
  co2: "CO2",
  mill_light: "light desktop",
  mill_medium: "medium",
  mill_heavy: "heavy",
};
const MOVE_WORDS: Record<string, string> = {
  gantry: "Moving gantry",
  bed_y: "Bed moves Y",
  bed_x: "Bed moves X",
  corexy: "CoreXY",
};
const DRIVE_WORDS: Record<string, string> = {
  belt: "Belt",
  lead_screw: "Lead screw",
  ball_screw: "Ball screw",
  rack: "Rack",
};
const FRAME_WORDS: Record<string, string> = { light: "light frame", medium: "medium frame", rigid: "heavy frame" };

/** The one line a done step shows (UX 2.3): "Moving gantry · light desktop". */
export function stepSummary(step: StepId, mill: boolean, a: Answers): string {
  const known = (v: string | undefined) => v !== undefined && v !== "" && v !== "unknown";
  switch (step) {
    case "look": {
      const parts = [a.kinematics, a.kind].filter(known).map((v) => (v === a.kinematics ? MOVE_WORDS[v as string] : KIND_WORDS[v as string]));
      return parts.length === 0 ? "Not known" : parts.join(" · ");
    }
    case "drives": {
      const axes = mill ? (["drive_x", "drive_y", "drive_z"] as const) : (["drive_x", "drive_y"] as const);
      // Neighbours with the same drive share a word: "Belt X Y · lead screw Z".
      const groups: { word: string; letters: string }[] = [];
      axes.forEach((f, i) => {
        const word = known(a[f]) ? DRIVE_WORDS[a[f] as string].toLowerCase() : "not known";
        const last = groups[groups.length - 1];
        if (last !== undefined && last.word === word) last.letters += ` ${"XYZ"[i]}`;
        else groups.push({ word, letters: "XYZ"[i] });
      });
      const frame = known(a.rigidity) ? FRAME_WORDS[a.rigidity as string] : null;
      const everyUnknown = groups.length === 1 && groups[0].word === "not known";
      if (everyUnknown && frame === null) return "Not known";
      const drive = groups.map((g) => `${g.word} ${g.letters}`).join(" · ");
      const text = frame === null ? drive : `${drive} · ${frame}`;
      return text.charAt(0).toUpperCase() + text.slice(1);
    }
    case "limits":
      return known(a.limit_switches) ? `Limit switches: ${a.limit_switches}` : "Not known";
    case "values":
    case "test":
      return "";
  }
}

/** The name of the Write button: "Write 6 proposed settings". */
export function writeName(count: number): string {
  return count === 1 ? "Write 1 proposed setting" : `Write ${count} proposed settings`;
}

/** The tab that opens first (UX 0.5, S4-C2): the remembered one the viewer can use, else Set up
 * while the profile has no answers, else Jog. A member has Settings and Tools. */
export function openingTab(
  remembered: "setup" | "jog" | "settings" | "tools" | null,
  setupAvailable: boolean,
  hasAnswers: boolean,
): "setup" | "jog" | "settings" | "tools" {
  if (!setupAvailable) return remembered === "tools" ? "tools" : "settings";
  if (remembered !== null) return remembered;
  return hasAnswers ? "jog" : "setup";
}

/** The frame a mill's class suggests (UX 2.2: "prefilled from step 1's class"). */
export function rigidityFor(kind: string | undefined): string | undefined {
  return { mill_light: "light", mill_medium: "medium", mill_heavy: "rigid" }[kind ?? ""];
}
