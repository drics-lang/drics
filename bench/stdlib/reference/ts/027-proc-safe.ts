import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";

function main(tool: string, file: string): number {
  let names: string[];
  try { names = readFileSync(file, "utf8").split("\n").filter((l) => l !== ""); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  let errors = 0;
  const out: string[] = [];
  for (const name of names) {
    const p = spawnSync(tool, ["--stat", "--", name], { env: { MODE: "bench" }, encoding: "utf8", shell: false });
    if (p.error) { process.stderr.write(`cannot run ${tool}: ${p.error.message}\n`); return 1; }
    if (p.status === 0) out.push(p.stdout.replace(/\n$/, ""));
    else { out.push(`${name}: error (exit ${p.status ?? 128})`); errors++; }
  }
  out.push(`checked ${names.length} names, ${errors} errors`);
  process.stdout.write(out.join("\n") + "\n");
  return errors ? 1 : 0;
}

process.exitCode = main(process.argv[2], process.argv[3]);
