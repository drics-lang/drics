import { readFileSync } from "node:fs";

type Wall = { y: number; mo: number; d: number; h: number; mi: number; s: number };

function wall(fmt: Intl.DateTimeFormat, t: number): Wall {
  const p: Record<string, number> = {};
  for (const x of fmt.formatToParts(new Date(t))) if (x.type !== "literal") p[x.type] = Number(x.value);
  return { y: p.year, mo: p.month, d: p.day, h: p.hour === 24 ? 0 : p.hour, mi: p.minute, s: p.second };
}

const two = (n: number) => String(n).padStart(2, "0");

function main(path: string): number {
  let doc: { zones: string[]; meetings: { title: string; start: string; minutes: number }[] };
  try { doc = JSON.parse(readFileSync(path, "utf8")); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  const fmts = new Map<string, Intl.DateTimeFormat>();
  for (const z of doc.zones) {
    try {
      fmts.set(z, new Intl.DateTimeFormat("en-US", { timeZone: z, hourCycle: "h23", year: "numeric", month: "numeric",
        day: "numeric", hour: "numeric", minute: "numeric", second: "numeric" }));
    } catch { process.stderr.write(`unknown time zone: ${z}\n`); return 1; }
  }
  const out: string[] = [];
  for (const m of doc.meetings) {
    out.push(m.title);
    const s = Date.parse(m.start);
    if (isNaN(s)) { process.stderr.write(`bad start: ${m.start}\n`); return 1; }
    const e = s + m.minutes * 60000;
    for (const z of doc.zones) {
      const f = fmts.get(z)!;
      const a = wall(f, s), b = wall(f, e);
      const sec = s - (((s % 1000) + 1000) % 1000);
      let off = Math.round((Date.UTC(a.y, a.mo - 1, a.d, a.h, a.mi, a.s) - sec) / 60000);
      const sign = off >= 0 ? "+" : "-";
      off = Math.abs(off);
      const days = Math.round((Date.UTC(b.y, b.mo - 1, b.d) - Date.UTC(a.y, a.mo - 1, a.d)) / 86400000);
      out.push(`  ${z}: ${a.y}-${two(a.mo)}-${two(a.d)} ${two(a.h)}:${two(a.mi)}-${two(b.h)}:${two(b.mi)}` +
        `${days ? ` +${days}d` : ""} (UTC${sign}${two(Math.floor(off / 60))}:${two(off % 60)})`);
    }
  }
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = main(process.argv[2]);
