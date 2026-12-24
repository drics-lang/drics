export interface Job {
  name: string;
  deps: string[];
}

export function build_order(jobs: Job[]): string[] {
  const names = new Set<string>();
  for (const j of jobs) {
    if (names.has(j.name)) throw new Error(`duplicate job: ${j.name}`);
    names.add(j.name);
  }
  for (const j of jobs) {
    for (const d of j.deps) {
      if (!names.has(d)) throw new Error(`unknown dependency: ${d} of ${j.name}`);
    }
  }
  const missing = new Map<string, number>();
  const dependents = new Map<string, string[]>();
  for (const j of jobs) {
    const deps = new Set(j.deps);
    missing.set(j.name, deps.size);
    for (const d of deps) {
      if (!dependents.has(d)) dependents.set(d, []);
      dependents.get(d)!.push(j.name);
    }
  }
  const ready = jobs.filter((j) => missing.get(j.name) === 0).map((j) => j.name);
  const order: string[] = [];
  while (ready.length > 0) {
    let best = 0;
    for (let i = 1; i < ready.length; i++) if (ready[i] < ready[best]) best = i;
    const name = ready.splice(best, 1)[0];
    order.push(name);
    for (const d of dependents.get(name) ?? []) {
      const left = missing.get(d)! - 1;
      missing.set(d, left);
      if (left === 0) ready.push(d);
    }
  }
  if (order.length < jobs.length) {
    const placed = new Set(order);
    const rest = jobs.map((j) => j.name).filter((n) => !placed.has(n));
    rest.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    throw new Error(`cannot order: ${rest.join(", ")}`);
  }
  return order;
}
