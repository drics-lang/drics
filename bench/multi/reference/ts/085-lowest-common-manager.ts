function chainOf(managers: Map<string, string>, name: string): string[] | null {
  if (!managers.has(name) && ![...managers.values()].includes(name)) return null;
  const chain = [name];
  let cur = name;
  while (managers.has(cur)) {
    cur = managers.get(cur)!;
    if (chain.includes(cur)) return null;
    chain.push(cur);
  }
  return chain;
}

export function lowest_common(managers: Map<string, string>, a: string, b: string): string | null {
  const ca = chainOf(managers, a);
  const cb = chainOf(managers, b);
  if (ca === null || cb === null) return null;
  const inB = new Set(cb);
  return ca.find((p) => inB.has(p)) ?? null;
}
