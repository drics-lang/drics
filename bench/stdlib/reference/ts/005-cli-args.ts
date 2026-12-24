import process from "node:process";

function usage(msg: string): never {
  process.stderr.write(msg + "\n");
  process.exit(2);
}

const argv = process.argv.slice(2);
const o: Record<string, unknown> = { dest: null, keep: null, label: null, dry_run: false, verbose: false, sources: [] };
const pos: string[] = [];
let i = 0;
while (i < argv.length) {
  const a = argv[i++];
  if (!a.startsWith("--")) { pos.push(a); continue; }
  const eq = a.indexOf("=");
  const name = eq < 0 ? a : a.slice(0, eq);
  if ((name === "--dry-run" || name === "--verbose") && eq < 0) { o[name.slice(2).replace("-", "_")] = true; continue; }
  if (name !== "--keep" && name !== "--label") usage(`unknown flag ${name}; known flags: --keep, --label, --dry-run, --verbose`);
  let val: string;
  if (eq >= 0) val = a.slice(eq + 1);
  else {
    if (i >= argv.length) usage(`${name} needs a value`);
    val = argv[i++];
  }
  if (name === "--keep") {
    if (!/^-?[0-9]+$/.test(val)) usage(`--keep: not an integer: ${val}`);
    o.keep = Number(val);
  } else o.label = val;
}
if (!pos.length) usage("missing argument: dest");
o.dest = pos[0];
o.sources = pos.slice(1);
process.stdout.write(JSON.stringify(o) + "\n");
