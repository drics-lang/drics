import assert from "node:assert";

export interface Job {
  name: string;
  days: number;
  after: string[];
}

export interface Plan {
  finish: number;
  path: string[];
}

function schedule(jobs: Job[]): [Map<string, Job>, Map<string, number>, Map<string, number>] {
  for (const j of jobs) assert(j.days >= 1);
  const by = new Map<string, Job>();
  for (const j of jobs) {
    if (by.has(j.name)) throw new Error(`duplicate job ${j.name}`);
    by.set(j.name, j);
  }
  for (const j of jobs) for (const a of j.after) if (!by.has(a)) throw new Error(`unknown job ${a}`);
  const indeg = new Map<string, number>();
  const users = new Map<string, string[]>();
  for (const j of jobs) users.set(j.name, []);
  for (const j of jobs) {
    const deps = new Set(j.after);
    indeg.set(j.name, deps.size);
    for (const a of deps) users.get(a)!.push(j.name);
  }
  const ready = jobs.filter((j) => indeg.get(j.name) === 0).map((j) => j.name);
  const start = new Map<string, number>(), finish = new Map<string, number>();
  let done = 0;
  while (ready.length > 0) {
    const u = ready.pop()!;
    const j = by.get(u)!;
    let s = 0;
    for (const a of j.after) s = Math.max(s, finish.get(a)!);
    start.set(u, s);
    finish.set(u, s + j.days);
    done++;
    for (const v of users.get(u)!) {
      indeg.set(v, indeg.get(v)! - 1);
      if (indeg.get(v) === 0) ready.push(v);
    }
  }
  if (done !== jobs.length) throw new Error("cycle");
  return [by, start, finish];
}

export function earliest_starts(jobs: Job[]): Map<string, number> {
  const [, start] = schedule(jobs);
  const out = new Map<string, number>();
  for (const j of jobs) out.set(j.name, start.get(j.name)!);
  return out;
}

function latest(names: Iterable<string>, finish: Map<string, number>): string {
  let best = "";
  let bf = -1;
  for (const n of names) {
    const f = finish.get(n)!;
    if (f > bf || (f === bf && n < best)) { best = n; bf = f; }
  }
  return best;
}

export function critical_path(jobs: Job[]): Plan {
  const [by, , finish] = schedule(jobs);
  if (jobs.length === 0) return { finish: 0, path: [] };
  let cur = latest(by.keys(), finish);
  const path = [cur];
  while (by.get(cur)!.after.length > 0) {
    cur = latest(by.get(cur)!.after, finish);
    path.push(cur);
  }
  return { finish: finish.get(path[0])!, path: path.reverse() };
}
