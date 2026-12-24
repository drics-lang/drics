export interface Stock {
  sku: string;
  qty: number;
}

export function merge_inventory(a: Stock[], b: Stock[]): Stock[] {
  const totals = new Map<string, number>();
  for (const s of [...a, ...b]) totals.set(s.sku, (totals.get(s.sku) ?? 0) + s.qty);
  const skus = [...totals.keys()].sort((x, y) => (x < y ? -1 : x > y ? 1 : 0));
  for (const sku of skus) {
    if (totals.get(sku)! < 0) throw new Error(`negative stock for ${sku}`);
  }
  return skus.filter((s) => totals.get(s) !== 0).map((sku) => ({ sku, qty: totals.get(sku)! }));
}
