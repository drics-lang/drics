import { readdirSync, lstatSync, statSync } from "node:fs";
import { join } from "node:path";

function main(argv: string[]): number {
  const root = argv[0];
  const ext = argv.length === 3 && argv[1] === "--ext" ? argv[2] : null;
  try { if (!statSync(root).isDirectory()) throw new Error("not a directory"); readdirSync(root); }
  catch (e) { process.stderr.write(`${root}: ${e}\n`); return 1; }
  const found: [string, number][] = [];
  const walk = (d: string, rel: string) => {
    let names: string[];
    try { names = readdirSync(d); } catch { return; }
    for (const n of names) {
      if (n.startsWith(".")) continue;
      const p = join(d, n), r = rel ? rel + "/" + n : n;
      const st = lstatSync(p);
      if (st.isSymbolicLink()) continue;
      if (st.isDirectory()) walk(p, r);
      else if (st.isFile() && (ext === null || n.endsWith(ext))) found.push([r, st.size]);
    }
  };
  walk(root, "");
  found.sort((a, b) => Buffer.compare(Buffer.from(a[0]), Buffer.from(b[0])));
  let total = 0;
  const out = found.map(([r, s]) => { total += s; return `${r}\t${s}`; });
  out.push(`total: ${found.length} files, ${total} bytes`);
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = main(process.argv.slice(2));
