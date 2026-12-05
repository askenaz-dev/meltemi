// SPDX-License-Identifier: Apache-2.0

import assert from "node:assert/strict";
import { test } from "node:test";

import { parseMarkdown, type Block, type Inline } from "../src/lib/markdown.ts";

const text = (said: string): Inline => ({ kind: "text", text: said });
const only = (source: string): Block => {
  const blocks = parseMarkdown(source);
  assert.equal(blocks.length, 1, JSON.stringify(blocks));
  return blocks[0];
};

/** Every word that comes out, whatever it is wrapped in. */
function words(value: unknown): string {
  if (Array.isArray(value)) return value.map(words).join(" ");
  if (value && typeof value === "object") return Object.values(value).map(words).join(" ");
  return typeof value === "string" ? value : "";
}

test("El mensaje se lee con su formato", () => {
  assert.deepEqual(parseMarkdown("## Result\n\nAll **good** in `a.md`, _really_."), [
    { kind: "heading", level: 2, children: [text("Result")] },
    {
      kind: "paragraph",
      children: [
        text("All "),
        { kind: "strong", children: [text("good")] },
        text(" in "),
        { kind: "code", text: "a.md" },
        text(", "),
        { kind: "em", children: [text("really")] },
        text("."),
      ],
    },
  ]);
  assert.deepEqual(only("```ts\nlet a = 1;\n\nlet b;\n```"), {
    kind: "code",
    language: "ts",
    text: "let a = 1;\n\nlet b;",
  });
  assert.deepEqual(only("3. one\n4. two\n   - deep"), {
    kind: "list",
    start: 3,
    items: [
      [{ kind: "paragraph", children: [text("one")] }],
      [
        { kind: "paragraph", children: [text("two")] },
        { kind: "list", start: null, items: [[{ kind: "paragraph", children: [text("deep")] }]] },
      ],
    ],
  });
});

test("a table keeps its columns when a cell is empty", () => {
  const table = only("| a | b | c |\n|---|---|---|\n| 1 | | 3 |\n| | 2 | |");
  assert.equal(table.kind, "table");
  if (table.kind !== "table") return;
  assert.deepEqual(table.head.map(words), ["text a", "text b", "text c"]);
  assert.deepEqual(table.rows.map((row) => row.map(words)), [
    ["text 1", "", "text 3"],
    ["", "text 2", ""],
  ]);
});

test("what only looks like syntax is left as written", () => {
  for (const said of ["read list[0] and map[key]", "2 * 3 * 4", "snake_case_name", "a < b && c > d"]) {
    assert.deepEqual(only(said), { kind: "paragraph", children: [text(said)] });
  }
});

// Scenario: El HTML de un mensaje se ve como texto
test("El HTML de un mensaje se ve como texto", () => {
  for (const hostile of [
    '<img src=x onerror="alert(1)">',
    "<script>alert(1)</script>",
    "hello <b onclick=alert(1)>there</b>",
    "<!-- hidden -->",
    '<iframe src="https://example.com"></iframe>',
  ]) {
    const said = words(parseMarkdown(hostile)).replaceAll(/\b(text|paragraph)\b ?/g, "");
    assert.equal(said.replaceAll(" ", ""), hostile.replaceAll(" ", ""), "it comes out as written");
  }
  // A link is where it says it goes, whatever scheme it names.
  assert.deepEqual(only("[click](javascript:alert(1))"), {
    kind: "paragraph",
    children: [{ kind: "link", children: [text("click")], href: "javascript:alert(1)" }],
  });
  // An image is its words and its address: nothing is fetched.
  assert.deepEqual(only("![logo](https://example.com/x.png)"), {
    kind: "paragraph",
    children: [{ kind: "link", children: [text("logo")], href: "https://example.com/x.png" }],
  });
});

test("nesting without end is cut, and nothing it says is lost", () => {
  for (const hostile of [">".repeat(4000) + " deep", "- ".repeat(800) + "deep", "**a ".repeat(2000) + "deep"]) {
    const blocks = parseMarkdown(hostile);
    assert.match(words(blocks), /deep/);
  }
});

// Scenario: Un mensaje a medias se lee sin saltos
test("Un mensaje a medias se lee sin saltos", () => {
  const whole = "Here is **the plan**:\n\n```sh\nnpm test\n```\n\nDone.";
  for (let end = 1; end <= whole.length; end += 1) {
    const blocks = parseMarkdown(whole.slice(0, end));
    assert.ok(blocks.length >= 1 || whole.slice(0, end).trim() === "");
  }
  // An unclosed mark is text, and an unclosed fence is already code.
  assert.deepEqual(only("so **bo"), { kind: "paragraph", children: [text("so **bo")] });
  assert.deepEqual(only("```sh\nnpm te"), { kind: "code", language: "sh", text: "npm te" });
});
