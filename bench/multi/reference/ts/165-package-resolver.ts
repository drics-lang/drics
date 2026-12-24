export interface Release {
  name: string;
  version: string;
  deps: string[];
}

type Ver = [number, number, number];

function parseVer(v: string): Ver {
  const p = v.split(".");
  if (p.length !== 3 || !p.every((x) => /^[0-9]{1,6}$/.test(x))) throw new Error("bad version " + v);
  return [Number(p[0]), Number(p[1]), Number(p[2])];
}

function cmp(a: Ver, b: Ver): number {
  return a[0] - b[0] || a[1] - b[1] || a[2] - b[2];
}

const OPS = [">=", "<=", ">", "<", "=", "^"];

export function satisfies(version: string, constraint: string): boolean {
  const v = parseVer(version);
  if (constraint === "*") return true;
  let ok = true;
  for (const comp of constraint.split(",")) {
    const op = OPS.find((o) => comp.startsWith(o));
    if (op === undefined) throw new Error("bad constraint " + constraint);
    const w = parseVer(comp.slice(op.length));
    const c = cmp(v, w);
    let h: boolean;
    switch (op) {
      case ">=": h = c >= 0; break;
      case "<=": h = c <= 0; break;
      case ">": h = c > 0; break;
      case "<": h = c < 0; break;
      case "=": h = c === 0; break;
      default: {
        const up: Ver = w[0] > 0 ? [w[0] + 1, 0, 0] : w[1] > 0 ? [0, w[1] + 1, 0] : [0, 0, w[2] + 1];
        h = c >= 0 && cmp(v, up) < 0;
      }
    }
    ok = ok && h;
  }
  return ok;
}

export function resolve(releases: Release[], root: string[]): string[] {
  const byName = new Map<string, Release[]>();
  for (const r of releases) {
    if (!byName.has(r.name)) byName.set(r.name, []);
    byName.get(r.name)!.push(r);
  }
  const chosen = new Map<string, { rel: Release; by: string }>();
  const queue: [string, string][] = root.map((r) => [r, "root"]);
  for (let qi = 0; qi < queue.length; qi++) {
    const [req, who] = queue[qi];
    const parts = req.split(" ");
    if (parts.length !== 2 || parts[0] === "") throw new Error("bad requirement " + req);
    const [name, cons] = parts;
    const ch = chosen.get(name);
    if (ch) {
      if (!satisfies(ch.rel.version, cons))
        throw new Error(`conflict: ${name}@${ch.rel.version} chosen by ${ch.by} does not satisfy ${cons} from ${who}`);
      continue;
    }
    const cands = byName.get(name);
    if (!cands) throw new Error(`unknown package ${name} from ${who}`);
    let best: Release | null = null;
    for (const r of cands) {
      if (satisfies(r.version, cons) && (best === null || cmp(parseVer(r.version), parseVer(best.version)) > 0)) best = r;
    }
    if (best === null) throw new Error(`no version of ${name} satisfies ${cons} from ${who}`);
    chosen.set(name, { rel: best, by: who });
    for (const d of best.deps) queue.push([d, `${name}@${best.version}`]);
  }
  return [...chosen.keys()].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0)).map((n) => `${n}@${chosen.get(n)!.rel.version}`);
}
