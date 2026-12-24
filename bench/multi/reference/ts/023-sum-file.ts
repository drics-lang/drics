import { readFileSync } from "node:fs";

export function sum_file(path: string): number {
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    throw new Error("cannot read file");
  }
  let total = 0;
  text.split("\n").forEach((line, i) => {
    const s = line.trim();
    if (s === "") return;
    if (!/^[+-]?[0-9]+$/.test(s)) throw new Error(`line ${i + 1}: not a number`);
    total += Number(s);
  });
  return total;
}
