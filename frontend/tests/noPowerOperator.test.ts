// Run with `npm test`. The `**` and `**=` operators are "implementation-approximated" in ECMAScript
// like `Math.pow`, so no engine may decide a stored number with them (ADR vtqk decision 7, task
// 6.4c). oxlint has no `no-restricted-syntax`, so this test walks `src/` with the TypeScript
// compiler API. A use that stores nothing, or whose power is exact, opts out on its own line (or the
// line above) with `// power-operator-ok: <reason>`.

import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import ts from "typescript";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const OPT_OUT = "power-operator-ok:";

/** The 1-based lines of the `**` and `**=` operators of `text` that carry no opt-out. */
function unmarkedPowers(text: string, name = "x.ts"): number[] {
  const file = ts.createSourceFile(name, text, ts.ScriptTarget.Latest, true, name.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const lines = text.split("\n");
  const found: number[] = [];
  const visit = (node: ts.Node) => {
    if (
      ts.isBinaryExpression(node) &&
      (node.operatorToken.kind === ts.SyntaxKind.AsteriskAsteriskToken ||
        node.operatorToken.kind === ts.SyntaxKind.AsteriskAsteriskEqualsToken)
    ) {
      const line = file.getLineAndCharacterOfPosition(node.operatorToken.getStart(file)).line;
      const marked = lines[line]?.includes(OPT_OUT) || lines[line - 1]?.includes(OPT_OUT);
      if (!marked) found.push(line + 1);
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return found;
}

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((entry) => {
    const full = path.join(dir, entry);
    if (entry === "wasm-bindings" || entry === "node_modules") return [];
    if (statSync(full).isDirectory()) return sources(full);
    return /\.(ts|tsx)$/.test(entry) && !entry.endsWith(".d.ts") ? [full] : [];
  });
}

test("the guard sees both operators and honours the opt-out", () => {
  assert.deepEqual(unmarkedPowers("const a = 10 ** n;\nlet b = 2;\nb **= 3;\n"), [1, 3]);
  assert.deepEqual(unmarkedPowers("// power-operator-ok: exact\nconst a = 2 ** n;\n"), []);
  assert.deepEqual(unmarkedPowers("const a = 2 ** n; // power-operator-ok: exact\n"), []);
  assert.deepEqual(unmarkedPowers("const a = `${x ** 2}`;\n"), [1]);
});

test("no source file under src/ uses ** or **= without an opt-out", () => {
  const offenders = sources(SRC).flatMap((file) =>
    unmarkedPowers(readFileSync(file, "utf8"), file).map((line) => `${path.relative(SRC, file)}:${line}`),
  );
  assert.deepEqual(offenders, [], "use lib/powersOfTen.ts or lib/sliderCurve.ts, or opt out with a reason");
});
