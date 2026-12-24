import { readFileSync } from "node:fs";

export function include_target(line: string): string | null {
  if (!line.startsWith("#include ")) return null;
  const target = line.slice(9).replace(/^[ \t]+|[ \t]+$/g, "");
  if (target === "" || /\s/.test(target)) return null;
  return target;
}

const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);

function splitLines(text: string): string[] {
  if (text === "") return [];
  const lines = text.split("\n");
  if (text.endsWith("\n")) lines.pop();
  return lines;
}

function read(path: string): string | null {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return null;
  }
}

function expandFile(path: string, text: string, chain: string[], out: string[]): void {
  const dir = path.slice(0, path.lastIndexOf("/") + 1);
  splitLines(text).forEach((line, i) => {
    const target = include_target(line);
    if (target === null) {
      out.push(line);
      return;
    }
    const tpath = dir + target;
    if (chain.includes(tpath)) {
      throw new Error("include cycle: " + [...chain, tpath].map(nameOf).join(" -> "));
    }
    const inner = read(tpath);
    if (inner === null) throw new Error(`${nameOf(path)} line ${i + 1}: cannot include ${target}`);
    expandFile(tpath, inner, [...chain, tpath], out);
  });
}

export function expand(path: string): string {
  const text = read(path);
  if (text === null) throw new Error(`cannot read ${nameOf(path)}`);
  const out: string[] = [];
  expandFile(path, text, [path], out);
  return out.map((l) => l + "\n").join("");
}
