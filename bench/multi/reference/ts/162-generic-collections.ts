import assert from "node:assert";

export interface Sale {
  region: string;
  product: string;
  units: number;
  price: number;
}

export function group_totals(sales: Sale[], key: (a: Sale) => string, amount: (a: Sale) => number): Map<string, number> {
  const out = new Map<string, number>();
  for (const s of sales) {
    const k = key(s);
    out.set(k, (out.get(k) ?? 0) + amount(s));
  }
  return out;
}

function ranked(totals: Map<string, number>): [string, number][] {
  return [...totals.entries()].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
}

export function top_n(totals: Map<string, number>, n: number): string[] {
  assert(n >= 0);
  return ranked(totals).slice(0, n).map(([k, v]) => `${k}=${v}`);
}

export function sales_report(sales: Sale[], key: (a: Sale) => string, amount: (a: Sale) => number, n: number): string[] {
  assert(n >= 0);
  const totals = group_totals(sales, key, amount);
  const out = top_n(totals, n);
  const rest = ranked(totals).slice(n);
  if (rest.length > 0) out.push(`others=${rest.reduce((s, e) => s + e[1], 0)} groups=${rest.length}`);
  let total = 0;
  for (const v of totals.values()) total += v;
  out.push(`total=${total}`);
  return out;
}
