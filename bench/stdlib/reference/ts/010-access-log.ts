import { readFileSync } from "node:fs";

const LINE = /^(\S+) (\S+) (\S+) \[([0-9]{2})\/(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)\/([0-9]{4}):([0-9]{2}):([0-9]{2}):([0-9]{2}) ([+-][0-9]{4})\] "(\S+) (\S+) (\S+)" ([0-9]{3}) ([0-9]+|-) ([0-9]+(\.[0-9]{1,3})?)$/;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const bcmp = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));
const f3 = (ms: number) => `${Math.floor(ms / 1000)}.${String(ms % 1000).padStart(3, "0")}`;

function main(path: string): number {
  let text: string;
  try { text = readFileSync(path, "utf8"); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  type Row = { m: string; p: string; s: number; ms: number; h: string };
  const rows: Row[] = [];
  let bad = 0;
  for (const line of text.split("\n")) {
    if (line === "") continue;
    const g = LINE.exec(line);
    if (!g) { bad++; continue; }
    let off = Number(g[10].slice(1, 3)) * 60 + Number(g[10].slice(3, 5));
    if (g[10][0] === "-") off = -off;
    const t = Date.UTC(Number(g[6]), MONTHS.indexOf(g[5]), Number(g[4]), Number(g[7]), Number(g[8]), Number(g[9])) - off * 60000;
    const [whole, frac = ""] = g[16].split(".");
    rows.push({ m: g[11], p: g[12].split("?")[0], s: Number(g[14]), ms: Number(whole) * 1000 + Number((frac + "000").slice(0, 3)),
      h: new Date(t).toISOString().slice(0, 13).replace("T", " ") });
  }
  if (!rows.length) { process.stdout.write(`requests: 0\nmalformed: ${bad}\n`); return 0; }
  const st = new Map<number, number>(), paths = new Map<string, number>(), hours = new Map<string, number>();
  for (const r of rows) {
    st.set(r.s, (st.get(r.s) ?? 0) + 1);
    paths.set(r.p, (paths.get(r.p) ?? 0) + 1);
    hours.set(r.h, (hours.get(r.h) ?? 0) + 1);
  }
  const top = [...paths].sort((a, b) => b[1] - a[1] || bcmp(a[0], b[0])).slice(0, 3);
  let slow = rows[0];
  for (const r of rows) if (r.ms > slow.ms) slow = r;
  const times = rows.map((r) => r.ms).sort((a, b) => a - b);
  const k = Math.floor((95 * times.length + 99) / 100);
  const busy = [...hours].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0))[0];
  const out = [`requests: ${rows.length}`, "status: " + [...st].sort((a, b) => a[0] - b[0]).map(([c, n]) => `${c}=${n}`).join(" "),
    "top paths: " + top.map(([p, c]) => `${p} (${c})`).join(", "), `slowest: ${slow.m} ${slow.p} ${f3(slow.ms)}`,
    `p95: ${f3(times[k - 1])}`, `busiest hour: ${busy[0]}:00 UTC (${busy[1]})`, `malformed: ${bad}`];
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = main(process.argv[2]);
