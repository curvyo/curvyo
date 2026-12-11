// The Operations tab's row logic (`specs/0101-laser-operations` `ux-notes.md` sections 2 to 4,
// 6.2, 7, 9, 10): sections, accessible names, the reorder limit at the section
// line and the digit route. Pure functions over the decoded view (`operationsView.ts`).
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  decodeOperationsView,
  type OperationRow,
  type OperationsView,
} from "../src/lib/operationsView.ts";
import { rowHeight } from "../src/lib/operationUnfold.ts";
import {
  ROW_JUMP,
  digitRow,
  HEADER_HEIGHT,
  ROW_HEIGHT,
  itemsText,
  listEntries,
  listGroups,
  neighbourIndex,
  nextFocusIndex,
  rowKey,
  rowName,
  tickPressAdds,
  assignWord,
  liveReadoutVisible,
  sectionRuns,
  insertionEdge,
  focusAfterRename,
  ghostTop,
  nameKeyAction,
  rowLine2,
  rowRunLine2,
} from "../src/lib/operationRows.ts";

function row(patch: Partial<OperationRow> & Pick<OperationRow, "name">): OperationRow {
  return {
    id: { peer: "1", counter: Math.floor(Math.random() * 1e6) },
    kind: "cut",
    section: "cutting",
    show: true,
    output: true,
    marginMm: 0,
    items: 1,
    tick: "none",
    groupInPart: null,
    unfolded: false,
    settings: null,
    source: null,
    run: null,
    numbers: [],
    accessibleName: patch.name,
    line2: null,
    ...patch,
  };
}

function view(rows: OperationRow[], extra: Partial<OperationsView> = {}): OperationsView {
  return {
    cutsLast: true,
    rows,
    ...extra,
  };
}

// Customer 2026-11-10: no colour words (the colour test was removed with the colour).

test("items are counted in the singular for one", () => {
  assert.equal(itemsText(1), "1 item");
  assert.equal(itemsText(0), "0 items");
  assert.equal(itemsText(4), "4 items");
});

test("the accessible name carries the kind, the count and Output off", () => {
  assert.equal(rowName(row({ name: "Cut 1", kind: "cut", items: 4 })), "Cut 1, Cut, 4 items");
  assert.equal(
    rowName(row({ name: "Engrave + Outline 2", kind: "engrave_outline", items: 1, output: false })),
    "Engrave + Outline 2, Engrave + Outline, 1 item, Output off",
  );
  assert.equal(
    rowName(row({ name: "Plasma 1", kind: "unknown", section: null })),
    "Plasma 1, unknown operation",
  );
});

test("a row key is the node id text, unique per operation", () => {
  const a = row({ name: "a", id: { peer: "1", counter: 4 } });
  const b = row({ name: "b", id: { peer: "2", counter: 4 } });
  assert.notEqual(rowKey(a), rowKey(b));
  assert.equal(rowKey(a), "1:4");
});

test("with Cuts last on, two groups in order: Marking, then Cutting, both always present", () => {
  const groups = listGroups(
    view([
      row({ name: "Score 1", kind: "score", section: "marking" }),
      row({ name: "Cut 1", kind: "cut", section: "cutting" }),
    ]),
  );
  assert.deepEqual(
    groups.map((g) => [g.section, g.rows.map((r) => r.row.name)]),
    [
      ["marking", ["Score 1"]],
      ["cutting", ["Cut 1"]],
    ],
  );
  const empty = listGroups(view([row({ name: "Cut 1" })]));
  assert.deepEqual(
    empty.map((g) => [g.section, g.rows.length]),
    [
      ["marking", 0],
      ["cutting", 1],
    ],
  );
});

test("with Cuts last off, one flat group and the list index of each row", () => {
  const groups = listGroups({
    ...view([
      row({ name: "Cut 1", kind: "cut", section: "cutting" }),
      row({ name: "Score 1", kind: "score", section: "marking" }),
    ]),
    cutsLast: false,
  });
  assert.equal(groups.length, 1);
  assert.equal(groups[0].section, null);
  assert.deepEqual(
    groups[0].rows.map((r) => r.index),
    [0, 1],
  );
});

test("an unknown operation stays in the Marking group, in its own place", () => {
  const groups = listGroups(
    view([
      row({ name: "Plasma 1", kind: "unknown", section: null }),
      row({ name: "Cut 1", kind: "cut", section: "cutting" }),
    ]),
  );
  assert.deepEqual(groups[0].rows.map((r) => r.row.name), ["Plasma 1"]);
});

test("a press on a mixed or empty tick adds the selection, a full tick removes it", () => {
  assert.equal(tickPressAdds("none"), true);
  assert.equal(tickPressAdds("some"), true);
  assert.equal(tickPressAdds("all"), false);
});

test("Alt+arrow moves one place inside the section and stops at the section line", () => {
  const rows = [
    row({ name: "Score 1", kind: "score", section: "marking" }),
    row({ name: "Engrave 1", kind: "engrave", section: "marking" }),
    row({ name: "Cut 1", kind: "cut", section: "cutting" }),
    row({ name: "Cut 2", kind: "cut", section: "cutting" }),
  ];
  const v = view(rows);
  assert.equal(neighbourIndex(v, 1, 1), null, "Engrave 1 down would cross into Cutting");
  assert.equal(neighbourIndex(v, 2, -1), null, "Cut 1 up crosses the section line");
  assert.equal(neighbourIndex(v, 0, 1), 1);
  assert.equal(neighbourIndex(v, 3, -1), 2);
  assert.equal(neighbourIndex(v, 0, -1), null, "no wrap at the top");
});

test("with Cuts last off any row moves to its neighbour, and an unknown row never moves", () => {
  const rows = [
    row({ name: "Cut 1", kind: "cut", section: "cutting" }),
    row({ name: "Score 1", kind: "score", section: "marking" }),
    row({ name: "Plasma 1", kind: "unknown", section: null }),
  ];
  const v = { ...view(rows), cutsLast: false };
  assert.equal(neighbourIndex(v, 0, 1), 1);
  assert.equal(neighbourIndex(v, 2, -1), null);
  assert.equal(neighbourIndex(v, 1, -1), 0);
});

test("the focus moves with the arrows, Home, End and five-row paging, never wrapping", () => {
  assert.equal(ROW_JUMP, 5);
  assert.equal(nextFocusIndex(10, 0, "ArrowDown"), 1);
  assert.equal(nextFocusIndex(10, 9, "ArrowDown"), 9);
  assert.equal(nextFocusIndex(10, 0, "ArrowUp"), 0);
  assert.equal(nextFocusIndex(10, 3, "Home"), 0);
  assert.equal(nextFocusIndex(10, 3, "End"), 9);
  assert.equal(nextFocusIndex(10, 3, "PageDown"), 8);
  assert.equal(nextFocusIndex(10, 7, "PageDown"), 9);
  assert.equal(nextFocusIndex(10, 2, "PageUp"), 0);
  assert.equal(nextFocusIndex(0, 0, "ArrowDown"), null);
  assert.equal(nextFocusIndex(10, 2, "a"), null);
});

test("digits 1 to 9 name the first nine rows; 0 and rows past nine have no digit", () => {
  const rows = Array.from({ length: 10 }, (_, i) => row({ name: `Cut ${i + 1}` }));
  const v = view(rows);
  assert.equal(digitRow(v, 1)?.name, "Cut 1");
  assert.equal(digitRow(v, 9)?.name, "Cut 9");
  assert.equal(digitRow(v, 0), null);
  assert.equal(digitRow(v, 10), null);
});

test("a decoded Rust state gives the same groups and lines as the fixture reads", () => {
  // The fixture the Rust side writes for the five kinds with Cuts last on (`operations_view`).
  const json = {
    cuts_last: true,
    rows: [
      {
        id: { peer: "1", counter: 1 },
        name: "Score 1",
        kind: "score",
        section: "marking",
        show: true,
        output: true,
        margin_mm: 0,
        items: 1,
        tick: "none",
        group_in_part: null,
        unfolded: false,
        settings: null,
        source: null,
        run: { digit: 1, time: "8 s" },
        numbers: [{ text: "80 %, 600 mm/min, 1 ×", typed: [] }],
        accessible_name: "Score 1, run 1, 8 s",
      },
    ],
    pick: [],
    items: { running: [], not_assigned: [], runs_while_hidden: [], output_off: [] },
    operations_view: true,
    select_bar_kinds: null,
    entered_group: null,
  };
  const v = decodeOperationsView(json);
  assert.ok(v);
  assert.equal(listGroups(v)[0].rows.length, 1);
});

test("the flat entries carry a fixed height and a header per section; only the open body makes a row taller", () => {
  const rows = [
    row({ name: "Score 1", kind: "score", section: "marking", id: { peer: "1", counter: 1 } }),
    row({ name: "Cut 1", kind: "cut", section: "cutting", id: { peer: "1", counter: 2 } }),
  ];
  const closed = listEntries(view(rows), null);
  assert.deepEqual(
    closed.map((e) => [e.kind, e.height]),
    [
      ["header", HEADER_HEIGHT],
      ["row", ROW_HEIGHT],
      ["header", HEADER_HEIGHT],
      ["row", ROW_HEIGHT],
    ],
  );
  // The open body is one tall window item: the row plus the measured body (`specs/0111` UX 12).
  const entries = listEntries(view(rows), "1:2", 212);
  assert.deepEqual(
    entries.map((e) => e.height),
    [HEADER_HEIGHT, ROW_HEIGHT, HEADER_HEIGHT, ROW_HEIGHT + 212],
  );
  assert.equal(entries[3].kind === "row" && entries[3].index, 1);
  const flat = listEntries({ ...view(rows), cutsLast: false }, null);
  assert.deepEqual(
    flat.map((e) => e.kind),
    ["row", "row"],
  );
});

test("with Cuts last on, the visible entries split into section runs, each named by its section", () => {
  const rows = [
    row({ name: "Score 1", kind: "score", section: "marking", id: { peer: "1", counter: 1 } }),
    row({ name: "Engrave 1", kind: "engrave", section: "marking", id: { peer: "1", counter: 2 } }),
    row({ name: "Cut 1", kind: "cut", section: "cutting", id: { peer: "1", counter: 3 } }),
  ];
  const entries = listEntries(view(rows), null);
  const runs = sectionRuns(entries, true);
  assert.deepEqual(
    runs.map((r) => [r.section, r.entries.length]),
    [
      ["marking", 3],
      ["cutting", 2],
    ],
  );
  // A window that starts inside the Marking rows keeps the section of each row.
  const window = sectionRuns(entries.slice(2), true);
  assert.deepEqual(
    window.map((r) => [r.section, r.entries.length]),
    [
      ["marking", 1],
      ["cutting", 2],
    ],
  );
});

test("with Cuts last off there is one run with no section name", () => {
  const rows = [row({ name: "Cut 1", section: "cutting" }), row({ name: "Score 1", kind: "score", section: "marking" })];
  const runs = sectionRuns(listEntries({ ...view(rows), cutsLast: false }, null), false);
  assert.deepEqual(
    runs.map((r) => [r.section, r.entries.length]),
    [[null, 2]],
  );
});

test("every row is one 56 px height, Engrave + Outline 70 px, coarse 64 and 78 (`0029` P25)", () => {
  const rows = [
    row({ name: "Cut 1", output: true, id: { peer: "1", counter: 1 } }),
    row({ name: "Cut 2", output: false, id: { peer: "1", counter: 2 } }),
  ];
  const heights = listEntries(view(rows), null).map((e) => (e.kind === "row" ? e.height : 0));
  assert.deepEqual(heights.filter((h) => h > 0), [ROW_HEIGHT, ROW_HEIGHT]);
  assert.equal(ROW_HEIGHT, 56);
  const outline = row({ name: "Engrave + Outline 1", kind: "engrave_outline", section: "marking" });
  assert.equal(rowHeight(outline, false), 70);
  assert.equal(rowHeight(outline, true), 78);
  assert.equal(rowHeight(row({ name: "Cut 1" }), true), 64);
  assert.deepEqual(
    listEntries(view([outline]), null, null, true).filter((e) => e.kind === "row").map((e) => e.height),
    [78],
  );
});

test("a row that runs reads the session's name with its run and time; the others read as built (`0029` UX 6.1)", () => {
  const running = row({ name: "Cut 1", items: 4, run: { digit: 3, time: "3 min 21 s" }, accessibleName: "Cut 1, run 3, 3 min 21 s" });
  assert.equal(rowName(running), "Cut 1, run 3, 3 min 21 s");
  assert.equal(rowName(row({ name: "Cut 2", items: 2, output: false })), "Cut 2, Cut, 2 items, Output off");
  assert.deepEqual(rowRunLine2(row({ name: "Cut 1", items: 6 })), { text: "Cut · 6 items", part: "" });
});

test("the drop badge of a canvas drag over a row reads Assign to with the row's name", () => {
  assert.equal(assignWord("Cut 1"), "Assign to Cut 1");
});

test("the Δ move readout hides while the pointer is over an operation row", () => {
  const readout = { text: "Δ 3.0, 0.0 mm", second: null, third: null, thirdInvalid: false, x: 1, y: 2 };
  assert.equal(liveReadoutVisible(readout, false), true);
  assert.equal(liveReadoutVisible(readout, true), false);
  assert.equal(liveReadoutVisible(null, false), false);
});

test("the insertion line sits at the top edge of the landing row when it moves up, the bottom edge when it moves down (ux-notes 4.6)", () => {
  assert.equal(insertionEdge(2, 0), "top");
  assert.equal(insertionEdge(0, 2), "bottom");
  assert.equal(insertionEdge(1, 1), null, "no line where the row already is");
});

test("the ghost follows the pointer vertically and stays inside the list's box (ux-notes 4.6)", () => {
  // The grab point is 10 px below the row's top; the list spans y 100..300; the ghost is 40 px.
  assert.equal(ghostTop(150, 10, 100, 300, 40), 140);
  assert.equal(ghostTop(50, 10, 100, 300, 40), 100, "clamped to the top of the list");
  assert.equal(ghostTop(900, 10, 100, 300, 40), 260, "clamped so the ghost ends at the bottom");
});

test("a key on a row's name: Alt+arrows step, F2 renames, Delete arms (or removes when armed), Enter removes only when armed (ux-notes 4.4, 4.5, 9)", () => {
  assert.equal(nameKeyAction("ArrowUp", true, false), "step-up");
  assert.equal(nameKeyAction("ArrowDown", true, false), "step-down");
  assert.equal(nameKeyAction("F2", false, false), "rename");
  assert.equal(nameKeyAction("Delete", false, false), "arm");
  assert.equal(nameKeyAction("Delete", false, true), "remove", "Delete on the armed row removes");
  assert.equal(nameKeyAction("Enter", false, true), "remove", "Enter on the armed row removes");
  assert.equal(nameKeyAction("Enter", false, false), "none", "Enter on an idle row only selects it");
  assert.equal(nameKeyAction("ArrowDown", false, false), "none", "plain arrows move the focus, not the row");
});

test("after a rename ends by Enter or Escape the focus stays on the row; a blur commits and leaves the focus where the maker put it", () => {
  assert.equal(focusAfterRename("enter"), true);
  assert.equal(focusAfterRename("escape"), true);
  assert.equal(focusAfterRename("blur"), false);
});

// `specs/0111-laser-operation-tools` ux-notes 4.1: a mixed group row says so on line 2.
test("line 2 names the group in part after the count, before Output off (AC 10)", () => {
  const mixed = row({ name: "Engrave 1", kind: "engrave", section: "marking", items: 2, tick: "some", groupInPart: "Group 3" });
  assert.deepEqual(rowLine2(mixed, 1), { text: "1 · Engrave · 2 items", part: " · Group 3 in part", tail: "" });
  const off = { ...mixed, output: false, groupInPart: "2 groups" };
  assert.deepEqual(rowLine2(off, 2), { text: "2 · Engrave · 2 items", part: " · 2 groups in part", tail: " · Output off" });
  assert.deepEqual(rowLine2(row({ name: "Cut 1", items: 1, groupInPart: null }), 3), {
    text: "3 · Cut · 1 item",
    part: "",
    tail: "",
  });
});

test("the accessible name carries the group in part (AC 10)", () => {
  const mixed = row({ name: "Engrave 1", kind: "engrave", items: 2, groupInPart: "Group 3" });
  assert.equal(rowName(mixed), "Engrave 1, Engrave, 2 items, Group 3 in part");
  const off = row({ name: "Cut 1", kind: "cut", items: 1, output: false, groupInPart: "2 groups" });
  assert.equal(rowName(off), "Cut 1, Cut, 1 item, 2 groups in part, Output off");
});

test("a row with the session's line 2 shows it, with and without a run (CNC Chamfer side, Work area Face)", () => {
  const chamfer = row({ name: "Chamfer 1", kind: "chamfer", items: 1, line2: "Chamfer · Outside · 1 item" });
  assert.equal(rowLine2(chamfer, 2).text, "2 · Chamfer · Outside · 1 item");
  assert.equal(rowRunLine2(chamfer).text, "Chamfer · Outside · 1 item");
  const face = row({ name: "Face 1", kind: "face", items: 0, line2: "Face · Work area" });
  assert.equal(rowRunLine2(face).text, "Face · Work area");
  assert.equal(rowRunLine2(row({ name: "Pocket 1", kind: "pocket", items: 2 })).text, "Pocket · 2 items");
});
