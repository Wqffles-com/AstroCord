import assert from "node:assert/strict";
import test from "node:test";
import { complete, encode } from "./tokens.ts";

const tokens = [
  { text: "@mira", code: "<@1>", label: "Mira K" },
  { text: "@mira.k", code: "<@2>", label: "Other" },
  { text: "@Night (crew)", code: "<@&3>", label: "Role" },
  { text: "#general", code: "<#4>", label: "" },
  { text: ":star:", code: "<:star:5>", label: "" },
];

test("names become codes", () => {
  assert.equal(encode("@mira, see #general. :star:", tokens), "<@1>, see <#4>. <:star:5>");
  assert.equal(encode("@mira.k @Night (crew)", tokens), "<@2> <@&3>");
});

test("other text stays as it is", () => {
  for (const text of ["a@mira", "@miracle", "`@mira`", "```\n@mira\n```", "<:star:5>", "#general-2"]) {
    assert.equal(encode(text, tokens), text);
  }
});

test("suggestions match the name or the label", () => {
  const found = (text) => complete(text, tokens).map(({ code }) => code);
  assert.deepEqual(found("hi @mir"), ["<@1>", "<@2>"]);
  assert.deepEqual(found("@oth"), ["<@2>"]);
  assert.deepEqual(found("note: "), []);
  assert.deepEqual(found("mail@mira"), []);
  assert.deepEqual(found(":st"), ["<:star:5>"]);
});
