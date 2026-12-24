import { readFileSync } from "node:fs";

const bcmp = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));
const q = (s: string) => (s.includes(",") || s.includes('"') ? '"' + s.replaceAll('"', '""') + '"' : s);

function parseLine(line: string): string[] {
  const out: string[] = [];
  let cur = "", i = 0, quoted = false;
  while (i <= line.length) {
    if (quoted) {
      if (line[i] === '"') {
        if (line[i + 1] === '"') { cur += '"'; i += 2; continue; }
        quoted = false; i++; continue;
      }
      if (i >= line.length) break;
      cur += line[i++];
      continue;
    }
    if (i === line.length || line[i] === ",") { out.push(cur); cur = ""; i++; continue; }
    if (line[i] === '"' && cur === "") { quoted = true; i++; continue; }
    cur += line[i++];
  }
  return out;
}

function main(path: string): number {
  let text: string;
  try { text = readFileSync(path, "utf8"); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  const rows: [number, string[]][] = [];
  text.split("\n").forEach((l, k) => {
    if (l.endsWith("\r")) l = l.slice(0, -1);
    if (l !== "") rows.push([k + 1, parseLine(l)]);
  });
  if (!rows.length) { process.stderr.write("no header\n"); return 1; }
  const header = rows[0][1];
  const ix = (n: string) => header.indexOf(n);
  const R = ix("region"), P = ix("product"), U = ix("units"), PR = ix("price");
  const agg = new Map<string, { u: number; c: number; p: Map<string, number> }>();
  let tu = 0, tc = 0;
  for (const [n, f] of rows.slice(1)) {
    if (f.length !== header.length || !/^[0-9]{1,6}$/.test(f[U]) || !/^[0-9]+(\.[0-9]{1,2})?$/.test(f[PR])) {
      process.stderr.write(`line ${n}: bad row\n`);
      continue;
    }
    const [whole, frac = ""] = f[PR].split(".");
    const cents = BigInt(whole) * 100n + BigInt((frac + "00").slice(0, 2));
    const u = Number(f[U]);
    const c = Number(cents) * u;
    let a = agg.get(f[R]);
    if (!a) { a = { u: 0, c: 0, p: new Map() }; agg.set(f[R], a); }
    a.u += u; a.c += c;
    a.p.set(f[P], (a.p.get(f[P]) ?? 0) + c);
    tu += u; tc += c;
  }
  const money = (c: number) => `${Math.floor(c / 100)}.${String(c % 100).padStart(2, "0")}`;
  const out = ["region,units,revenue,top_product"];
  const regions = [...agg.entries()].sort((x, y) => y[1].c - x[1].c || bcmp(x[0], y[0]));
  for (const [r, a] of regions) {
    const top = [...a.p.entries()].sort((x, y) => y[1] - x[1] || bcmp(x[0], y[0]))[0][0];
    out.push(`${q(r)},${a.u},${money(a.c)},${q(top)}`);
  }
  out.push(`TOTAL,${tu},${money(tc)},`);
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = main(process.argv[2]);
