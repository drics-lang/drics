import { readFileSync } from "node:fs";
import process from "node:process";

export function sum_from_env(name: string): number {
  const path = process.env[name];
  if (path === undefined) throw new Error(`${name} is not set`);
  if (path === "") throw new Error(`${name} is empty`);
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    throw new Error("cannot read " + path);
  }
  let total = 0;
  text.split("\n").forEach((raw, i) => {
    const line = raw.replace(/^[ \t]+|[ \t]+$/g, "");
    if (line === "") return;
    if (!/^-?[0-9]+$/.test(line)) throw new Error(`line ${i + 1}: not a number`);
    total += Number(line);
  });
  return total;
}
