import { readFileSync } from "node:fs";

const trimSpaces = (s: string): string => s.replace(/^ +| +$/g, "");

export function column_max(path: string, column: string): number {
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    throw new Error("cannot read " + path);
  }
  if (text === "") throw new Error("empty file");
  const lines = text.split("\n");
  if (text.endsWith("\n")) lines.pop();
  const header = lines[0].split(",").map(trimSpaces);
  const col = header.indexOf(column);
  if (col < 0) throw new Error("no column " + column);
  let best: number | null = null;
  for (let i = 1; i < lines.length; i++) {
    if (trimSpaces(lines[i]) === "") continue;
    const fields = lines[i].split(",").map(trimSpaces);
    if (fields.length !== header.length) throw new Error(`line ${i + 1}: wrong field count`);
    if (!/^-?[0-9]+$/.test(fields[col])) throw new Error(`line ${i + 1}: bad number`);
    const v = Number(fields[col]);
    if (best === null || v > best) best = v;
  }
  if (best === null) throw new Error("no rows");
  return best;
}
