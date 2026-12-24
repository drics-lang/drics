import { readFileSync } from "node:fs";

export type Lvl = "Debug" | "Info" | "Warning" | "Critical";

export interface LogEntry {
  time: number;
  level: Lvl;
  source: string;
  message: string;
}

const LEVELS: Record<string, Lvl> = { DEBUG: "Debug", INFO: "Info", WARNING: "Warning", CRITICAL: "Critical" };

function isDigits(s: string, lo: number, hi: number): boolean {
  return s.length >= lo && s.length <= hi && /^[0-9]*$/.test(s);
}

export function parse_log_line(line: string): LogEntry {
  const sp = line.indexOf(" ");
  if (sp < 0) throw new Error("missing level");
  const t = line.slice(0, sp);
  if (!isDigits(t, 1, 9)) throw new Error("bad time");
  let rest = line.slice(sp + 1);
  const sp2 = rest.indexOf(" ");
  if (sp2 < 0) throw new Error("missing source");
  const lv = rest.slice(0, sp2);
  if (!Object.hasOwn(LEVELS, lv)) throw new Error("bad level " + lv);
  rest = rest.slice(sp2 + 1);
  const c = rest.indexOf(": ");
  if (c < 0) throw new Error("missing message");
  const source = rest.slice(0, c);
  if (!/^[a-z0-9-]+$/.test(source)) throw new Error("bad source");
  return { time: Number(t), level: LEVELS[lv], source, message: rest.slice(c + 2) };
}

function read(path: string, shown: string): string {
  try {
    return readFileSync(path, "utf8");
  } catch {
    throw new Error("cannot read " + shown);
  }
}

export function analyze_logs(index_path: string): string[] {
  const index = read(index_path, index_path);
  const folder = index_path.slice(0, index_path.lastIndexOf("/") + 1);
  const names: string[] = [];
  for (const ln of index.split("\n")) {
    const n = ln.replace(/^[ \t]+|[ \t]+$/g, "");
    if (n !== "" && !names.includes(n)) names.push(n);
  }
  const stats = new Map<string, { n: number; w: number; c: number; first: number; last: number }>();
  let total = 0;
  for (const name of names) {
    const lines = read(folder + name, name).split("\n");
    lines.forEach((ln, i) => {
      if (ln.replace(/ /g, "") === "") return;
      let e: LogEntry;
      try {
        e = parse_log_line(ln);
      } catch (err) {
        throw new Error(`${name}:${i + 1}: ${(err as Error).message}`);
      }
      let s = stats.get(e.source);
      if (!s) {
        s = { n: 0, w: 0, c: 0, first: e.time, last: e.time };
        stats.set(e.source, s);
      }
      s.n++;
      if (e.level === "Warning") s.w++;
      if (e.level === "Critical") s.c++;
      s.first = Math.min(s.first, e.time);
      s.last = Math.max(s.last, e.time);
      total++;
    });
  }
  const keys = [...stats.keys()].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  const out = keys.map((k) => {
    const s = stats.get(k)!;
    return `${k} entries=${s.n} warning=${s.w} critical=${s.c} first=${s.first} last=${s.last}`;
  });
  out.push(`TOTAL entries=${total} files=${names.length}`);
  return out;
}
