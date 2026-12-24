import { readFileSync } from "node:fs";

const NAME = /^[A-Za-z_][A-Za-z0-9_]*$/;

export function expand_vars(text: string, lookup: (name: string) => string | null): string {
  let out = "";
  let i = 0;
  while (i < text.length) {
    if (text.startsWith("$$", i)) {
      out += "$";
      i += 2;
    } else if (text.startsWith("${", i)) {
      const end = text.indexOf("}", i + 2);
      if (end < 0) throw new Error(`unclosed \${ at ${i}`);
      const name = text.slice(i + 2, end);
      if (!NAME.test(name)) throw new Error(`bad variable name: "${name}"`);
      const value = lookup(name);
      if (value === null) throw new Error(`undefined variable: ${name}`);
      out += value;
      i = end + 1;
    } else {
      out += text[i];
      i++;
    }
  }
  return out;
}

export function load_settings(path: string): Map<string, string> {
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    throw new Error(`cannot read ${path}`);
  }
  const lines = text.split("\n");
  if (text.endsWith("\n")) lines.pop();
  const settings = new Map<string, string>();
  const lookup = (name: string) => settings.get(name) ?? process.env[name] ?? null;
  lines.forEach((raw, i) => {
    const line = raw.trim();
    if (line === "" || line.startsWith("#")) return;
    const eq = line.indexOf("=");
    if (eq < 0) throw new Error(`line ${i + 1}: missing =`);
    const key = line.slice(0, eq).trim();
    if (!NAME.test(key)) throw new Error(`line ${i + 1}: bad key: "${key}"`);
    try {
      settings.set(key, expand_vars(line.slice(eq + 1).trim(), lookup));
    } catch (e) {
      throw new Error(`line ${i + 1}: ${(e as Error).message}`);
    }
  });
  return settings;
}
