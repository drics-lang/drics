import { readFileSync } from "node:fs";

const WD = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const DAY = 86400000;

function date(s: string): number {
  if (!/^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(s)) throw new Error(`bad date: ${s}`);
  const t = Date.UTC(Number(s.slice(0, 4)), Number(s.slice(5, 7)) - 1, Number(s.slice(8, 10)));
  if (new Date(t).toISOString().slice(0, 10) !== s) throw new Error(`bad date: ${s}`);
  return t;
}

function main(argv: string[]): number {
  let a: number, b: number;
  try { a = date(argv[0] ?? ""); b = date(argv[1] ?? ""); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  if (a > b) { process.stderr.write("FROM is after TO\n"); return 1; }
  let lines: string[];
  try { lines = readFileSync(argv[2], "utf8").split("\n"); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  const hol = new Set<number>();
  for (let n = 0; n < lines.length; n++) {
    const line = lines[n];
    if (line.trim() === "" || line.startsWith("#")) continue;
    try {
      if (line.length > 10 && line[10] !== " ") throw new Error();
      hol.add(date(line.slice(0, 10)));
    } catch { process.stderr.write(`line ${n + 1}: bad holiday\n`); return 1; }
  }
  const biz = (t: number) => { const w = new Date(t).getUTCDay(); return w >= 1 && w <= 5 && !hol.has(t); };
  const months = new Map<string, number>();
  for (let d = a; d <= b; d += DAY) {
    const k = new Date(d).toISOString().slice(0, 7);
    months.set(k, (months.get(k) ?? 0) + (biz(d) ? 1 : 0));
  }
  let nx = b + DAY;
  while (!biz(nx)) nx += DAY;
  let total = 0;
  const out = [...months].map(([k, v]) => { total += v; return `${k}: ${v}`; });
  out.push(`total: ${total}`, `next: ${new Date(nx).toISOString().slice(0, 10)} ${WD[new Date(nx).getUTCDay()]}`);
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = main(process.argv.slice(2));
