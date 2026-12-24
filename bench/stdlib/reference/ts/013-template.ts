import { readFileSync } from "node:fs";

class Fail extends Error {}

function lookup(vars: unknown, path: string): string {
  let v: unknown = vars;
  for (const k of path.split(".")) {
    if (typeof v !== "object" || v === null || Array.isArray(v) || !Object.hasOwn(v, k)) throw new Fail(`missing variable: ${path}`);
    v = (v as Record<string, unknown>)[k];
  }
  if (v === null) return "";
  if (v === true) return "true";
  if (v === false) return "false";
  if (typeof v === "number" && Number.isInteger(v)) return String(v);
  if (typeof v === "string") return v;
  throw new Fail(`not printable: ${path}`);
}

function main(argv: string[]): number {
  let vars: unknown;
  try {
    vars = JSON.parse(readFileSync(argv[0], "utf8"));
    if (typeof vars !== "object" || vars === null || Array.isArray(vars)) throw new Error("not an object");
  } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  const tpl = readFileSync(0, "utf8");
  const re = /\{\{ *([A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)*)((?: *\| *[A-Za-z0-9_]+)*) *\}\}/y;
  const out: string[] = [];
  let i = 0;
  try {
    for (;;) {
      const j = tpl.indexOf("{{", i);
      if (j < 0) { out.push(tpl.slice(i)); break; }
      out.push(tpl.slice(i, j));
      re.lastIndex = j;
      const m = re.exec(tpl);
      if (!m) throw new Fail(`bad placeholder at line ${tpl.slice(0, j).split("\n").length}`);
      let v = lookup(vars, m[1]);
      for (const f of m[2].split("|").slice(1).map((x) => x.trim())) {
        if (f === "upper") v = v.toUpperCase();
        else if (f === "lower") v = v.toLowerCase();
        else if (f === "trim") v = v.replace(/^[ \t\r\n]+|[ \t\r\n]+$/g, "");
        else throw new Fail(`unknown filter: ${f}`);
      }
      out.push(v);
      i = re.lastIndex;
    }
  } catch (e) {
    if (e instanceof Fail) { process.stderr.write(e.message + "\n"); return 1; }
    throw e;
  }
  process.stdout.write(out.join(""));
  return 0;
}

process.exitCode = main(process.argv.slice(2));
