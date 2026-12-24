import { readFileSync } from "node:fs";

export interface Config {
  name: string;
  port: number;
  debug: boolean;
}

export function load_config(path: string): Config {
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    throw new Error("cannot read file");
  }
  let name: string | undefined, port: number | undefined, debug: boolean | undefined;
  text.split("\n").forEach((line, i) => {
    const n = i + 1;
    const s = line.trim();
    if (s === "" || s.startsWith("#")) return;
    const eq = s.indexOf("=");
    const key = eq < 0 ? "" : s.slice(0, eq).trim();
    if (key === "") throw new Error(`line ${n}: expected key = value`);
    const value = s.slice(eq + 1).trim();
    if (key === "name") {
      name = value;
    } else if (key === "port") {
      const p = /^[+-]?[0-9]+$/.test(value) ? Number(value) : NaN;
      if (!(p >= 1 && p <= 65535)) throw new Error(`line ${n}: invalid port`);
      port = p;
    } else if (key === "debug") {
      if (value !== "true" && value !== "false") throw new Error(`line ${n}: invalid bool`);
      debug = value === "true";
    } else {
      throw new Error(`line ${n}: unknown key ${key}`);
    }
  });
  if (name === undefined) throw new Error("missing key name");
  if (port === undefined) throw new Error("missing key port");
  if (debug === undefined) throw new Error("missing key debug");
  return { name, port, debug };
}
