/** Something people type by name, such as `@mira`, and the code Discord wants for it. */
export type Token = { text: string; code: string; label: string };

const MAX = 6;

/** What the word before the caret could become. */
export function complete(before: string, tokens: Token[]) {
  const [, word] = /(?:^|\s)([@#:][^\s@#:]*)$/.exec(before) ?? [];
  // A single colon is usually punctuation.
  if (!word || (word[0] === ":" && word.length < 3)) return [];
  const query = word.slice(1).toLowerCase();
  const fits = (text: string) => text.toLowerCase().startsWith(query);
  return tokens
    .filter(({ text, label }) => text[0] === word[0] && (fits(text.slice(1)) || (!!label && fits(label))))
    .slice(0, MAX);
}

/** Replaces names by their codes, except inside code. */
export function encode(text: string, tokens: Token[]) {
  if (!tokens.length) return text;
  const codes = new Map(tokens.toReversed().map(({ text, code }) => [text, code]));
  // Longer names first, so `@mira.k` is not read as `@mira`.
  const names = [...codes.keys()].sort((a, b) => b.length - a.length).map(escape);
  const pattern = new RegExp(`(?<![\\p{L}\\p{N}_<])(?:${names.join("|")})(?![\\p{L}\\p{N}_]|[.-][\\p{L}\\p{N}_])`, "gu");
  return text
    .split(/(```[\s\S]*?```|`[^`]*`)/)
    .map((part, index) => (index % 2 ? part : part.replace(pattern, (name) => codes.get(name) ?? name)))
    .join("");
}

const escape = (text: string) => text.replace(/[\\^$.*+?()[\]{}|/]/g, "\\$&");
