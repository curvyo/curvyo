// The words of the project in the page (`specs/0051-sidebar-and-no-menu/`).

import assert from "node:assert/strict";
import { test } from "node:test";

import { detectPlatform } from "../src/lib/platformKind.ts";
import {
  baseName,
  checkSentence,
  projectName,
  projectStatus,
  projectTitle,
} from "../src/lib/projectText.ts";

test("the platform: the browser build is the browser, whatever the system", () => {
  assert.equal(detectPlatform("MacIntel", false), "browser");
  assert.equal(detectPlatform("Linux x86_64", false), "browser");
});

test("the platform of the desktop build follows navigator.platform", () => {
  assert.equal(detectPlatform("MacIntel", true), "macos");
  assert.equal(detectPlatform("Win32", true), "windows");
  assert.equal(detectPlatform("Linux x86_64", true), "linux");
  assert.equal(detectPlatform("FreeBSD amd64", true), "linux");
});

test("the file name of a path, with either separator", () => {
  assert.equal(baseName("/home/maker/Poster.curvyo"), "Poster.curvyo");
  assert.equal(baseName("C:\\Users\\maker\\Poster.curvyo"), "Poster.curvyo");
  assert.equal(baseName("Poster.curvyo"), "Poster.curvyo");
});

test("an untitled project is called Untitled", () => {
  assert.equal(projectName(null), "Untitled");
  assert.equal(projectName("a.curvyo"), "a.curvyo");
});

test("the status line (criterion 16)", () => {
  assert.equal(projectStatus("a.curvyo", true), "Unsaved changes");
  assert.equal(projectStatus(null, true), "Unsaved changes");
  assert.equal(projectStatus("a.curvyo", false), "No changes since the last save");
  assert.equal(projectStatus(null, false), "Not saved yet");
  // `specs/0095-workspace` criterion 7: the open file was removed by another program.
  assert.equal(projectStatus("a.curvyo", true, true), "File missing");
  assert.equal(projectStatus("a.curvyo", false, true), "File missing");
});

test("the check names what the workspace actions do (specs/0095-workspace criteria 9, 17, 21)", () => {
  assert.match(checkSentence("Poster.curvyo", "switch"), /before you open another document\?/);
  assert.match(checkSentence("Poster.curvyo", "open-workspace"), /before you open another workspace\?/);
  assert.match(checkSentence("Poster.curvyo", "sign-in"), /before you sign in\?/);
  assert.match(checkSentence("Poster.curvyo", "close-workspace"), /before you close the workspace\?/);
  assert.match(checkSentence("Poster.curvyo", "delete-open"), /before you delete it\?/);
});

test("the sentence of the check names the project and the action (criterion 25)", () => {
  assert.equal(
    checkSentence("Poster.curvyo", "open"),
    "Poster.curvyo has unsaved changes. Save them before you open another project? Discarded changes cannot be brought back.",
  );
  assert.match(checkSentence(null, "new"), /^This project has unsaved changes\. Save them before you start a new project\?/);
  assert.match(checkSentence("a.curvyo", "close"), /before you close it\?/);
  assert.match(checkSentence("a.curvyo", "quit"), /before you quit\?/);
  assert.match(checkSentence("a.curvyo", "handover"), /before you open another project\?/);
});

test("the title (criterion 30)", () => {
  assert.equal(projectTitle(null, false), "Curvyo");
  assert.equal(projectTitle(null, true), "*Curvyo");
  assert.equal(projectTitle("a.curvyo", false), "a.curvyo — Curvyo");
  assert.equal(projectTitle("a.curvyo", true), "*a.curvyo — Curvyo");
});

test("a long file name is cut in the middle in the sentence of the check and keeps its end", () => {
  const long = `${"x".repeat(70)}.curvyo`;
  const sentence = checkSentence(long, "new");
  assert.match(sentence, /^x+…x*\.curvyo has unsaved changes\./);
  assert.ok(sentence.indexOf(" has unsaved") <= 41);
});

test("a shared document another member deleted says so (0095 criterion 40)", () => {
  assert.equal(projectStatus("a.curvyo", true, false, "Deleted by Ben. Save as to keep it."), "Deleted by Ben. Save as to keep it.");
  assert.equal(projectStatus("a.curvyo", true, false, ""), "Unsaved changes");
});

test("the browser's title names a workspace document by its place (UX pass 1, finding 10)", async () => {
  const { titleNameOf } = await import("../src/lib/projectText.ts");
  assert.equal(titleNameOf("Poster.curvyo", "Box job/Poster.curvyo"), "Box job / Poster");
  assert.equal(titleNameOf("Lid.curvyo", "Box job/Sides/Lid.curvyo"), "Box job / Sides / Lid");
  assert.equal(titleNameOf("Untitled.curvyo", null), "Untitled.curvyo");
  assert.equal(titleNameOf(null, null), null);
});
