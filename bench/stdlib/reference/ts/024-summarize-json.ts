import { readFileSync } from "node:fs";

const bcmp = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));

function main(path: string): number {
  let orders: any[];
  try {
    orders = JSON.parse(readFileSync(path, "utf8"));
    if (!Array.isArray(orders)) throw new Error("not an array");
  } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  if (!orders.length) {
    process.stdout.write(JSON.stringify({ orders: 0, by_status: {}, revenue_cents: 0, top_customers: [], skus: [], first: null, last: null, busiest_day: null }) + "\n");
    return 0;
  }
  const by: Record<string, number> = {};
  const spent = new Map<string, number>(), names = new Map<string, string>(), days = new Map<string, number>();
  const skus = new Set<string>();
  let rev = 0, first = Infinity, last = -Infinity;
  for (const o of orders) {
    by[o.status] = (by[o.status] ?? 0) + 1;
    const cid = o.customer.id;
    if (!names.has(cid)) names.set(cid, o.customer.name);
    let total = 0;
    for (const i of o.items) { skus.add(i.sku); total += i.qty * i.price_cents; }
    if (o.status === "paid") { rev += total; spent.set(cid, (spent.get(cid) ?? 0) + total); }
    const t = Date.parse(o.created);
    first = Math.min(first, t);
    last = Math.max(last, t);
    const d = new Date(t).toISOString().slice(0, 10);
    days.set(d, (days.get(d) ?? 0) + 1);
  }
  const fmt = (t: number) => new Date(t).toISOString().slice(0, 19) + "Z";
  const top = [...spent].sort((a, b) => b[1] - a[1] || bcmp(a[0], b[0])).slice(0, 3);
  const busy = [...days].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1))[0][0];
  process.stdout.write(JSON.stringify({ orders: orders.length, by_status: by, revenue_cents: rev,
    top_customers: top.map(([id, s]) => ({ id, name: names.get(id), spent_cents: s })), skus: [...skus].sort(bcmp),
    first: fmt(first), last: fmt(last), busiest_day: busy }) + "\n");
  return 0;
}

process.exitCode = main(process.argv[2]);
