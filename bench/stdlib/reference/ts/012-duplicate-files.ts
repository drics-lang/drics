import { readdirSync, lstatSync, readFileSync, statSync } from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";

const bcmp = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));

function main(root: string): number {
  try { if (!statSync(root).isDirectory()) throw new Error("not a directory"); readdirSync(root); }
  catch (e) { process.stderr.write(`${root}: ${e}\n`); return 1; }
  const groups = new Map<string, { size: number; paths: string[] }>();
  const walk = (d: string, rel: string) => {
    for (const n of readdirSync(d)) {
      const p = join(d, n), r = rel ? rel + "/" + n : n;
      const st = lstatSync(p);
      if (st.isDirectory()) walk(p, r);
      else if (st.isFile() && st.size > 0) {
        const data = readFileSync(p);
        const h = createHash("sha256").update(data).digest("hex");
        const g = groups.get(h) ?? { size: data.length, paths: [] };
        g.paths.push(r);
        groups.set(h, g);
      }
    }
  };
  try { walk(root, ""); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  const gs = [...groups].filter(([, g]) => g.paths.length > 1).map(([h, g]) => ({ h, size: g.size, paths: g.paths.sort(bcmp) }));
  gs.sort((a, b) => bcmp(a.paths[0], b.paths[0]));
  let wasted = 0;
  const out = gs.map((g) => { wasted += g.size * (g.paths.length - 1); return `${g.h.slice(0, 12)} ${g.size}: ${g.paths.join(", ")}`; });
  out.push(`groups: ${gs.length}, wasted: ${wasted} bytes`);
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = main(process.argv[2]);
