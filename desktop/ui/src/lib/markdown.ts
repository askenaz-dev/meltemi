// SPDX-License-Identifier: Apache-2.0
// An agent's Markdown as a tree of plain data (markdown-que-se-lee design D1).
// There is no HTML in what comes out, and nowhere for any to come out: a tag in
// the text is text. The parser is the one the editor already ships.

import { GFM, parser } from "@lezer/markdown";

export type Inline =
  | { kind: "text"; text: string }
  | { kind: "code"; text: string }
  | { kind: "strong" | "em" | "strike"; children: Inline[] }
  /** Where it points is said, never followed: the webview reaches no origin. */
  | { kind: "link"; children: Inline[]; href: string };

export type Block =
  | { kind: "paragraph"; children: Inline[] }
  | { kind: "heading"; level: number; children: Inline[] }
  | { kind: "code"; language: string; text: string }
  | { kind: "list"; start: number | null; items: Block[][] }
  | { kind: "quote"; children: Block[] }
  | { kind: "table"; head: Inline[][]; rows: Inline[][][] }
  | { kind: "rule" };

const markdown = parser.configure([GFM]);
type Node = ReturnType<typeof markdown.parse>["topNode"];

/** Deeper than anybody writes. Past it the text is shown as it came. */
const DEEPEST = 16;

const EMPHASIS: Record<string, "strong" | "em" | "strike"> = {
  StrongEmphasis: "strong",
  Emphasis: "em",
  Strikethrough: "strike",
};

/** Syntax, not words. */
const MARKS = new Set(["EmphasisMark", "StrikethroughMark", "HeaderMark", "QuoteMark"]);

const ENTITIES: Record<string, string> = {
  "&amp;": "&",
  "&lt;": "<",
  "&gt;": ">",
  "&quot;": '"',
  "&#39;": "'",
  "&nbsp;": " ",
};

function children(node: Node): Node[] {
  const found: Node[] = [];
  for (let child = node.firstChild; child; child = child.nextSibling) found.push(child);
  return found;
}

export function parseMarkdown(source: string): Block[] {
  const raw = (node: Node) => source.slice(node.from, node.to);

  function inline(node: Node, depth: number, from = node.from, to = node.to): Inline[] {
    const parts: Inline[] = [];
    const say = (text: string) => {
      if (text === "") return;
      const last = parts[parts.length - 1];
      if (last?.kind === "text") last.text += text;
      else parts.push({ kind: "text", text });
    };
    let at = from;
    for (const child of children(node)) {
      if (child.from < from || child.to > to) continue;
      say(source.slice(at, child.from));
      at = child.to;
      const emphasis = EMPHASIS[child.name];
      if (depth >= DEEPEST) {
        say(raw(child));
      } else if (emphasis) {
        parts.push({ kind: emphasis, children: inline(child, depth + 1) });
      } else if (child.name === "InlineCode") {
        const marks = children(child);
        const text = source.slice(marks[0].to, marks[marks.length - 1].from);
        parts.push({ kind: "code", text: text.replaceAll("\n", " ") });
      } else if (child.name === "Link" || child.name === "Image" || child.name === "Autolink") {
        const url = child.getChild("URL");
        const marks = child.getChildren("LinkMark");
        if (!url) {
          // `list[0]` and `[ ]` parse as links to nowhere. They are what they say.
          say(raw(child));
        } else if (child.name === "Autolink") {
          parts.push({ kind: "link", children: [{ kind: "text", text: raw(url) }], href: raw(url) });
        } else {
          parts.push({
            kind: "link",
            children: inline(child, depth + 1, marks[0].to, marks[1].from),
            href: raw(url),
          });
        }
      } else if (child.name === "URL") {
        parts.push({ kind: "link", children: [{ kind: "text", text: raw(child) }], href: raw(child) });
      } else if (child.name === "Escape") {
        say(raw(child).slice(1));
      } else if (child.name === "Entity") {
        say(ENTITIES[raw(child)] ?? raw(child));
      } else if (child.name === "HardBreak") {
        say("\n");
      } else if (child.name === "TaskMarker") {
        say(/x/i.test(raw(child)) ? "☑" : "☐");
      } else if (!MARKS.has(child.name)) {
        say(raw(child));
      }
    }
    say(source.slice(at, to));
    return parts;
  }

  /** The parser leaves an empty cell out, so cells are counted by their bars. */
  function cells(row: Node): Inline[][] {
    const found: Inline[][] = [];
    let cell: Inline[] | null = null;
    children(row).forEach((child, index) => {
      if (child.name === "TableCell") cell = inline(child, 0);
      else if (index > 0) {
        found.push(cell ?? []);
        cell = null;
      }
    });
    if (cell) found.push(cell);
    return found;
  }

  function blocks(parent: Node, depth: number): Block[] {
    return children(parent).flatMap((node): Block[] => {
      const heading = /^(?:ATX|Setext)Heading(\d)$/.exec(node.name);
      if (heading) {
        const said = inline(node, 0);
        const first = said[0];
        if (first?.kind === "text") first.text = first.text.trimStart();
        return [{ kind: "heading", level: Number(heading[1]), children: said }];
      }
      switch (node.name) {
        case "ListMark":
        case "QuoteMark":
          return [];
        case "HorizontalRule":
          return [{ kind: "rule" }];
        case "FencedCode":
        case "CodeBlock": {
          const info = node.getChild("CodeInfo");
          return [
            {
              kind: "code",
              language: info ? raw(info) : "",
              text: node.getChildren("CodeText").map(raw).join(""),
            },
          ];
        }
        case "Table": {
          const head = node.getChild("TableHeader");
          return [
            {
              kind: "table",
              head: head ? cells(head) : [],
              rows: node.getChildren("TableRow").map(cells),
            },
          ];
        }
        case "BulletList":
        case "OrderedList":
        case "Blockquote": {
          if (depth >= DEEPEST) break;
          if (node.name === "Blockquote") {
            return [{ kind: "quote", children: blocks(node, depth + 1) }];
          }
          const items = node.getChildren("ListItem");
          const mark = items[0]?.getChild("ListMark");
          return [
            {
              kind: "list",
              start: node.name === "OrderedList" && mark ? parseInt(raw(mark), 10) : null,
              items: items.map((item) => blocks(item, depth + 1)),
            },
          ];
        }
        case "Paragraph":
        case "Task":
          return [{ kind: "paragraph", children: inline(node, 0) }];
      }
      // HTML, comments, definitions, and whatever the parser learns next.
      return [{ kind: "paragraph", children: [{ kind: "text", text: raw(node) }] }];
    });
  }

  return blocks(markdown.parse(source).topNode, 0);
}
