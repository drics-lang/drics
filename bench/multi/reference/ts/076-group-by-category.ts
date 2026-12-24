export interface Entry {
  category: string;
  amount: number;
}

export function group_by_category(entries: Entry[]): Map<string, number[]> {
  const out = new Map<string, number[]>();
  for (const e of entries) {
    const list = out.get(e.category);
    if (list) list.push(e.amount);
    else out.set(e.category, [e.amount]);
  }
  return out;
}
