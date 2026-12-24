import { readFileSync } from "node:fs";

function main(argv: string[]): number {
  const opts = new Set<string>();
  let i = 0;
  while (i < argv.length && ["-i", "-n", "-v", "-c"].includes(argv[i])) opts.add(argv[i++]);
  if (i < argv.length && argv[i].startsWith("-") && argv[i].length > 1) {
    process.stderr.write(`grep: unknown option ${argv[i]}\n`);
    return 2;
  }
  const rest = argv.slice(i);
  if (rest.length < 2) {
    process.stderr.write("usage: grep [-i] [-n] [-v] [-c] PATTERN FILE...\n");
    return 2;
  }
  const fold = (s: string) => (opts.has("-i") ? s.replace(/[A-Z]/g, (c) => c.toLowerCase()) : s);
  const pat = fold(rest[0]);
  const files = rest.slice(1);
  const multi = files.length > 1;
  const out: string[] = [];
  let selected = 0, bad = false;
  for (const name of files) {
    let text: string;
    try { text = readFileSync(name, "utf8"); } catch {
      process.stderr.write(`grep: ${name}: cannot read\n`);
      bad = true;
      continue;
    }
    const lines = text === "" ? [] : text.split("\n");
    if (text.endsWith("\n")) lines.pop();
    let count = 0;
    lines.forEach((line, k) => {
      const hit = fold(line).includes(pat);
      if (hit !== opts.has("-v")) {
        count++;
        if (!opts.has("-c")) out.push((multi ? name + ":" : "") + (opts.has("-n") ? `${k + 1}:` : "") + line);
      }
    });
    if (opts.has("-c")) out.push((multi ? name + ":" : "") + count);
    selected += count;
  }
  process.stdout.write(out.map((l) => l + "\n").join(""));
  return bad ? 2 : selected ? 0 : 1;
}

process.exitCode = main(process.argv.slice(2));
