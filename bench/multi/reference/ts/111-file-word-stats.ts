import { readFileSync } from "node:fs";

export interface TextStats {
  lines: number;
  words: number;
  chars: number;
}

export function file_stats(path: string): TextStats {
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    throw new Error("cannot read " + path);
  }
  let lines = 0;
  let words = 0;
  let inside = false;
  for (const c of text) {
    if (c === "\n") lines++;
    if (c === " " || c === "\t" || c === "\n" || c === "\r") {
      inside = false;
    } else if (!inside) {
      inside = true;
      words++;
    }
  }
  if (text !== "" && !text.endsWith("\n")) lines++;
  return { lines, words, chars: Array.from(text).length };
}
