import { readFileSync } from "node:fs";

function main(path: string): number {
  let text: string;
  try { text = readFileSync(path, "utf8"); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  const emails = [...new Set([...text.matchAll(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g)].map((m) => m[0].toLowerCase()))]
    .sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
  const orders: string[] = [];
  for (const m of text.matchAll(/\bORD-[0-9]{4}-[0-9]{6}\b/g)) if (!orders.includes(m[0])) orders.push(m[0]);
  let cents = 0n;
  for (const m of text.matchAll(/\$([0-9]+)(\.([0-9]{2}))?/g)) cents += BigInt(m[1]) * 100n + BigInt(m[3] ?? "0");
  const out = [`emails: ${emails.length}`, ...emails, `orders: ${orders.length}`, ...orders,
    `total: $${cents / 100n}.${String(cents % 100n).padStart(2, "0")}`];
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = main(process.argv[2]);
