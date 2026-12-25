import assert from "node:assert/strict";
import test from "node:test";
import { parse } from "./markdown.ts";

/** A short notation for the result: `bold(text)`. */
const show = (nodes) =>
  nodes
    .map((node) => {
      if (node.type === "text") return node.text;
      if (node.type === "list") return `list(${node.items.map(show).join("|")})`;
      if (node.children) return `${node.type}(${node.url ? `${node.url} ` : ""}${show(node.children)})`;
      return `${node.type}(${node.text ?? node.id ?? node.at})`;
    })
    .join("");

const cases = {
  "plain text": "plain text",
  "**a *b* c**": "bold(a italic(b) c)",
  "***a***": "bold(italic(a))",
  "__a__ _b_ ~~c~~ ||d||": "underline(a) italic(b) strike(c) spoiler(d)",
  "snake_case_name and 2 * 3 * 4": "snake_case_name and 2 * 3 * 4",
  "\\*a\\*": "*a*",
  "`**a**` ``b`c``": "code(**a**) code(b`c)",
  "a\n```js\n**b**\n```\nc": "ablock(**b**)c",
  "# Title\ntext": "heading(Title)text",
  "#general": "#general",
  "> a\n> b\nc": "quote(a\nb)c",
  ">>> a\nb": "quote(a\nb)",
  "- a\n- **b**": "list(a|bold(b))",
  "<@1> <@!2> <@&3> <#4> @here": "user(1) user(2) role(3) channel(4) everyone(@here)",
  "<:star:5>": "emoji(5)",
  "<t:10:R>": "time(10000)",
  "See https://a.b/c_d_(e).": "See link(https://a.b/c_d_(e) https://a.b/c_d_(e)).",
  "[a](https://b.c)": "link(https://b.c a)",
  "[a](javascript:alert)": "[a](javascript:alert)",
  "**open": "**open",
};
for (const [text, expected] of Object.entries(cases)) {
  test(JSON.stringify(text), () => assert.equal(show(parse(text)), expected));
}

test("hostile messages stay fast", () => {
  const start = performance.now();
  for (const part of ["*", "**", "_a", "||", "> ", "`", "[", "<", "**a", "https://(", "```"]) {
    parse(part.repeat(4000 / part.length));
  }
  assert(performance.now() - start < 2000);
});
