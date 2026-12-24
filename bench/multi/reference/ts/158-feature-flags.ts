export function eval_rule(flag: string, rule: string, user: string, groups: string[]): boolean {
  const gs = new Set(groups);
  let all = true;
  for (const clause of rule.split(";")) {
    const neg = clause.startsWith("!");
    const body = neg ? clause.slice(1) : clause;
    let holds: boolean;
    if (body === "") throw new Error("empty clause");
    if (body === "on") holds = true;
    else if (body === "off") holds = false;
    else if (body.startsWith("users:") || body.startsWith("groups:")) {
      const kind = body.startsWith("users:") ? "users" : "groups";
      const names = body.slice(kind.length + 1).split("|");
      if (names.some((n) => n === "")) throw new Error("empty name in " + kind);
      holds = kind === "users" ? names.includes(user) : names.some((n) => gs.has(n));
    } else if (body.startsWith("percent:")) {
      const n = body.slice(8);
      if (!/^[0-9]{1,3}$/.test(n) || Number(n) > 100) throw new Error("bad percent " + n);
      let h = 0;
      for (const ch of flag + ":" + user) h = (h * 31 + ch.charCodeAt(0)) % 1000003;
      holds = h % 100 < Number(n);
    } else throw new Error("unknown clause " + body);
    if (neg) holds = !holds;
    all = all && holds;
  }
  return all;
}

export function enabled_flags(flags: string[], user: string, groups: string[]): string[] {
  const out: string[] = [];
  for (const f of flags) {
    if (out.includes(f)) continue;
    const rule = process.env["DRICSBENCH_FLAG_" + f.toUpperCase()];
    if (rule === undefined) continue;
    let on: boolean;
    try {
      on = eval_rule(f, rule, user, groups);
    } catch (e) {
      throw new Error(`${f}: ${(e as Error).message}`);
    }
    if (on) out.push(f);
  }
  return out;
}
