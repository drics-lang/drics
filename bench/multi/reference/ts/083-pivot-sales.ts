export interface Sale {
  region: string;
  month: number;
  amount: number;
}

export interface PivotRow {
  region: string;
  cells: number[];
  total: number;
}

export function pivot(sales: Sale[], months: number): PivotRow[] {
  if (months < 1) throw new Error("no months");
  sales.forEach((s, i) => {
    if (s.month < 1 || s.month > months) throw new Error(`sale ${i + 1}: bad month`);
    if (s.amount < 0) throw new Error(`sale ${i + 1}: negative amount`);
  });
  const by = new Map<string, number[]>();
  const all: number[] = new Array(months).fill(0);
  for (const s of sales) {
    let cells = by.get(s.region);
    if (!cells) {
      cells = new Array(months).fill(0);
      by.set(s.region, cells);
    }
    cells[s.month - 1] += s.amount;
    all[s.month - 1] += s.amount;
  }
  const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0);
  const rows: PivotRow[] = [...by].map(([region, cells]) => ({ region, cells, total: sum(cells) }));
  rows.sort((x, y) => (x.total !== y.total ? y.total - x.total : x.region < y.region ? -1 : x.region > y.region ? 1 : 0));
  rows.push({ region: "*", cells: all, total: sum(all) });
  return rows;
}
