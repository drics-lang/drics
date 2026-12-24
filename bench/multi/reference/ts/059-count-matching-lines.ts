import { readFileSync } from "node:fs";

export function count_matching(path: string, word: string): number {
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    throw new Error("cannot read " + path);
  }
  if (text === "") return 0;
  const lines = text.split("\n");
  if (text.endsWith("\n")) lines.pop();
  return lines.filter((l) => l.includes(word)).length;
}
