import { readFileSync } from "node:fs";

const bcmp = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));

function validDate(s: string): boolean {
  if (!/^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(s)) return false;
  const d = new Date(s + "T00:00:00Z");
  return !isNaN(d.getTime()) && d.toISOString().slice(0, 10) === s;
}

function main(argv: string[]): number {
  let since: string | null = null;
  if (argv.length === 3 && argv[1] === "--since") {
    if (!validDate(argv[2])) { process.stderr.write("bad date\n"); return 1; }
    since = argv[2];
  } else if (argv.length !== 1) { process.stderr.write("usage: PROG LOG [--since DATE]\n"); return 1; }
  let text: string;
  try { text = readFileSync(argv[0], "utf8"); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  type C = { author: string; date: string; files: [number, number, string][] };
  let commits: C[] = [];
  let cur: C | null = null;
  for (const line of text.split("\n")) {
    if (/^commit [0-9a-f]{40}( |$)/.test(line)) { cur = { author: "", date: "", files: [] }; commits.push(cur); }
    else if (!cur || line.startsWith(" ") || line === "") continue;
    else if (line.startsWith("Author:")) cur.author = line.slice(7).trim();
    else if (line.startsWith("Date:")) cur.date = new Date(line.slice(5).trim()).toISOString().slice(0, 10);
    else {
      const m = /^([0-9]+|-)\t([0-9]+|-)\t(.+)$/.exec(line);
      if (m) cur.files.push([m[1] === "-" ? 0 : Number(m[1]), m[2] === "-" ? 0 : Number(m[2]), m[3]]);
    }
  }
  if (since) commits = commits.filter((c) => c.date >= since!);
  const out = [`commits: ${commits.length}`];
  if (commits.length) {
    const authors = new Map<string, [number, number, number]>();
    const files = new Map<string, number>();
    for (const c of commits) {
      const a = authors.get(c.author) ?? [0, 0, 0];
      a[0]++;
      for (const [ad, de] of c.files) { a[1] += ad; a[2] += de; }
      authors.set(c.author, a);
      for (const p of new Set(c.files.map((f) => f[2]))) files.set(p, (files.get(p) ?? 0) + 1);
    }
    out.push(`authors: ${authors.size}`);
    for (const [n, a] of [...authors].sort((x, y) => y[1][0] - x[1][0] || bcmp(x[0], y[0])))
      out.push(`${n}: ${a[0]} commits, +${a[1]} -${a[2]}`);
    if (files.size) {
      const top = [...files].sort((x, y) => y[1] - x[1] || bcmp(x[0], y[0])).slice(0, 3);
      out.push("top files: " + top.map(([p, n]) => `${p} (${n})`).join(", "));
    }
    const ds = commits.map((c) => c.date).sort();
    out.push(`range: ${ds[0]} .. ${ds[ds.length - 1]}`);
  }
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = main(process.argv.slice(2));
