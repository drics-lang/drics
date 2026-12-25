import { readFileSync } from "node:fs";

export function find_on_path(var_name: string, name: string): string {
  if (name === "" || name.includes("/")) throw new Error("bad name");
  const value = process.env[var_name];
  if (value === undefined) throw new Error(`${var_name} is not set`);
  for (const entry of value.split(":")) {
    const dir = entry === "" ? "." : entry;
    const cand = dir.endsWith("/") ? dir + name : dir + "/" + name;
    try {
      readFileSync(cand, "utf8");
      return cand;
    } catch {
      // try the next entry
    }
  }
  throw new Error(`${name} not found`);
}
