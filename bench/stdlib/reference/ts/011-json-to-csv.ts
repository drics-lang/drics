import { readFileSync, writeFileSync } from "node:fs";

function cell(v: unknown): string {
  if (v === null || v === undefined) return "";
  if (v === true) return "true";
  if (v === false) return "false";
  if (typeof v === "number") return String(v);
  const s = v as string;
  if (/[,"\r\n]/.test(s) || s.startsWith(" ") || s.endsWith(" ")) return '"' + s.replaceAll('"', '""') + '"';
  return s;
}

function main([src, dst]: string[]): number {
  let rows: unknown;
  try { rows = JSON.parse(readFileSync(src, "utf8")); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  if (!Array.isArray(rows) || !rows.every((r) => typeof r === "object" && r !== null && !Array.isArray(r))) {
    process.stderr.write("not an array of objects\n");
    return 1;
  }
  const cols: string[] = [];
  const seen = new Set<string>();
  for (let n = 0; n < rows.length; n++) {
    for (const [k, v] of Object.entries(rows[n])) {
      if (typeof v === "object" && v !== null) { process.stderr.write(`row ${n + 1}: ${k} is not a scalar\n`); return 1; }
      if (!seen.has(k)) { seen.add(k); cols.push(k); }
    }
  }
  const text = rows.length === 0 ? "" : cols.map(cell).join(",") + "\n" +
    rows.map((r) => cols.map((c) => cell(Object.hasOwn(r, c) ? r[c] : null)).join(",") + "\n").join("");
  writeFileSync(dst, text);
  process.stdout.write(`wrote ${rows.length} rows, ${cols.length} columns\n`);
  return 0;
}

process.exitCode = main(process.argv.slice(2));
