export type Value =
  | { kind: "Num"; n: number }
  | { kind: "Text"; s: string }
  | { kind: "Arr"; items: Value[] }
  | { kind: "Obj"; entries: Map<string, Value> };

function segIndex(seg: string): number | null {
  if (seg === "" || (seg.length > 1 && seg[0] === "0")) return null;
  for (const c of seg) if (c < "0" || c > "9") return null;
  return Number(seg);
}

export function value_at(v: Value, path: string): Value | null {
  if (path === "") return v;
  let cur: Value = v;
  for (const seg of path.split(".")) {
    if (cur.kind === "Obj") {
      const next = cur.entries.get(seg);
      if (next === undefined) return null;
      cur = next;
    } else if (cur.kind === "Arr") {
      const i = segIndex(seg);
      if (i === null || i >= cur.items.length) return null;
      cur = cur.items[i];
    } else {
      return null;
    }
  }
  return cur;
}
