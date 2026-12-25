// Reads the markdown that Discord uses. Returns data, never HTML, so a message cannot inject markup.

export type Node =
  | { type: "text" | "code" | "everyone"; text: string }
  | { type: "block"; text: string }
  | { type: "bold" | "italic" | "underline" | "strike" | "spoiler" | "quote" | "small"; children: Node[] }
  | { type: "heading"; level: number; children: Node[] }
  | { type: "list"; items: Node[][] }
  | { type: "link"; url: string; children: Node[] }
  | { type: "user" | "role" | "channel"; id: string }
  | { type: "emoji"; id: string; name: string; animated: boolean }
  | { type: "time"; at: number; style: string };

// Deeper nesting is shown as plain text, so a hostile message cannot freeze the window.
const MAX_DEPTH = 8;

type Rule = [pattern: RegExp, read: (match: RegExpExecArray, inside: (text: string) => Node[]) => Node];

const wrap =
  (type: "bold" | "italic" | "underline" | "strike" | "spoiler"): Rule[1] =>
  (match, inside) => ({ type, children: inside(match[1]) });

// Each pattern is only tried at the current position. The first match wins.
const RULES: Rule[] = [
  [/\\([^\p{L}\p{N}\s])/uy, (m) => ({ type: "text", text: m[1] })],
  [/(`+)([^`]|[^`][\s\S]*?[^`])\1(?!`)/y, (m) => ({ type: "code", text: m[2].trim() || m[2] })],
  [/\*\*([\s\S]+?)\*\*(?!\*)/y, wrap("bold")],
  [/__([\s\S]+?)__(?!_)/y, wrap("underline")],
  [/~~([\s\S]+?)~~/y, wrap("strike")],
  [/\|\|([\s\S]+?)\|\|/y, wrap("spoiler")],
  [/\*(?!\s)((?:\*\*|[^*])+?)(?<!\s)\*(?!\*)/y, wrap("italic")],
  [/(?<![\p{L}\p{N}_])_((?:__|[^_])+?)_(?![\p{L}\p{N}_])/uy, wrap("italic")],
  [/<@!?(\d+)>/y, (m) => ({ type: "user", id: m[1] })],
  [/<@&(\d+)>/y, (m) => ({ type: "role", id: m[1] })],
  [/<#(\d+)>/y, (m) => ({ type: "channel", id: m[1] })],
  [/<(a?):(\w+):(\d+)>/y, (m) => ({ type: "emoji", animated: !!m[1], name: m[2], id: m[3] })],
  [/<t:(-?\d{1,12})(?::([tTdDfFR]))?>/y, (m) => ({ type: "time", at: Number(m[1]) * 1000, style: m[2] ?? "f" })],
  [/<(https?:\/\/[^\s<>]+)>/y, (m) => link(m[1])],
  [
    /\[([^[\]]+)\]\(<?(https?:\/\/(?:\([^\s()<>]*\)|[^\s()<>])+)>?\)/y,
    (m, inside) => ({ type: "link", url: m[2], children: inside(m[1]) }),
  ],
  // Punctuation at the end belongs to the sentence.
  [/https?:\/\/(?:\([^\s()<>]*\)|[^\s()<>])*(?:\([^\s()<>]*\)|[^\s()<>.,:;"'!?\]*_~|])/y, (m) => link(m[0])],
  [/@(?:everyone|here)\b/y, (m) => ({ type: "everyone", text: m[0] })],
];

const link = (url: string): Node => ({ type: "link", url, children: [{ type: "text", text: url }] });

function inline(text: string, depth = 0): Node[] {
  const nodes: Node[] = [];
  let plain = "";
  const flush = () => {
    if (plain) nodes.push({ type: "text", text: plain });
    plain = "";
  };
  for (let index = 0; index < text.length; ) {
    // Skips ahead to the next character that can start something.
    const next = depth < MAX_DEPTH ? text.slice(index).search(/[\\`*_~|<[@]|https?:/) : -1;
    if (next !== 0) {
      plain += next < 0 ? text.slice(index) : text.slice(index, index + next);
      if (next < 0) break;
      index += next;
    }
    let found = false;
    for (const [pattern, read] of RULES) {
      pattern.lastIndex = index;
      const match = pattern.exec(text);
      if (!match) continue;
      const node = read(match, (content) => inline(content, depth + 1));
      if (node.type === "text") plain += node.text;
      else {
        flush();
        nodes.push(node);
      }
      index += match[0].length;
      found = true;
      break;
    }
    if (!found) plain += text[index++];
  }
  flush();
  return nodes;
}

function lines(text: string): Node[] {
  const nodes: Node[] = [];
  const all = text.split("\n");
  let paragraph: string[] = [];
  const flush = () => {
    if (paragraph.length) nodes.push(...inline(paragraph.join("\n")));
    paragraph = [];
  };
  /** Takes the lines from `index` on that match, without their marker. */
  const run = (index: number, pattern: RegExp) => {
    const found: string[] = [];
    for (let match; index < all.length && (match = pattern.exec(all[index])); index++) found.push(match[1]);
    return found;
  };
  for (let index = 0; index < all.length; ) {
    const line = all[index];
    const heading = /^(#{1,3}) +(\S.*)$/.exec(line);
    const small = /^-# +(\S.*)$/.exec(line);
    if (line.startsWith(">>> ")) {
      flush();
      nodes.push({ type: "quote", children: lines([line.slice(4), ...all.slice(index + 1)].join("\n")) });
      return nodes;
    }
    const quote = run(index, /^> (.*)$/);
    const items = run(index, /^\s*[-*] +(\S.*)$/);
    let block: Node | undefined;
    if (heading) block = { type: "heading", level: heading[1].length, children: inline(heading[2]) };
    else if (small) block = { type: "small", children: inline(small[1]) };
    else if (quote.length) block = { type: "quote", children: lines(quote.join("\n")) };
    else if (items.length) block = { type: "list", items: items.map((item) => inline(item)) };
    if (block) {
      flush();
      nodes.push(block);
    } else paragraph.push(line);
    index += quote.length || items.length || 1;
  }
  flush();
  return nodes;
}

export function parse(text: string): Node[] {
  const nodes: Node[] = [];
  // Blocks of code come first, because nothing inside them is markdown.
  const parts = text.split(/\n?```(?:[\w+#-]*\n)?([\s\S]*?[^\s`][\s\S]*?)```\n?/);
  parts.forEach((part, index) => {
    if (index % 2) nodes.push({ type: "block", text: part.replace(/\n$/, "") });
    else if (part) nodes.push(...lines(part));
  });
  return nodes;
}
