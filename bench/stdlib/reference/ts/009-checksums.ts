import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";

const digest = (p: string) => createHash("sha256").update(readFileSync(p)).digest("hex");

function main(argv: string[]): number {
  const out: string[] = [];
  const flush = () => process.stdout.write(out.map((l) => l + "\n").join(""));
  if (argv.length >= 2 && argv[0] === "sum") {
    let code = 0;
    for (const n of argv.slice(1)) {
      try { out.push(`${digest(n)}  ${n}`); } catch { process.stderr.write(`checksum: ${n}: cannot read\n`); code = 1; }
    }
    flush();
    return code;
  }
  if (argv.length === 2 && argv[0] === "check") {
    let text: string;
    try { text = readFileSync(argv[1], "utf8"); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
    const c: Record<string, number> = { OK: 0, FAILED: 0, MISSING: 0, malformed: 0 };
    text.split("\n").forEach((line, k) => {
      if (line.endsWith("\r")) line = line.slice(0, -1);
      if (line === "") return;
      const m = /^([0-9A-Fa-f]{64})  (.+)$/s.exec(line);
      if (!m) { out.push(`line ${k + 1}: malformed`); c.malformed++; return; }
      let res: string;
      try { res = digest(m[2]) === m[1].toLowerCase() ? "OK" : "FAILED"; } catch { res = "MISSING"; }
      c[res]++;
      out.push(`${m[2]}: ${res}`);
    });
    out.push(`summary: ${c.OK} OK, ${c.FAILED} FAILED, ${c.MISSING} MISSING, ${c.malformed} malformed`);
    flush();
    return c.FAILED + c.MISSING + c.malformed === 0 ? 0 : 1;
  }
  process.stderr.write("usage: PROG sum FILE... | PROG check SUMS\n");
  return 1;
}

process.exitCode = main(process.argv.slice(2));
