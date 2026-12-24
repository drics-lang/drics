type Atom =
  | { kind: "any" }
  | { kind: "char"; c: string }
  | { kind: "class"; negated: boolean; ranges: [number, number][] };
type Item = { atom: Atom; q: "" | "*" | "+" | "?" };

function parse(p: string): Item[] {
  const items: Item[] = [];
  let i = 0;
  while (i < p.length) {
    const c = p[i];
    if (c === "*" || c === "+" || c === "?") {
      if (items.length === 0 || items[items.length - 1].q !== "") throw new Error(`bad pattern: nothing to repeat at ${i}`);
      items[items.length - 1].q = c;
      i++;
      continue;
    }
    if (c === "\\") {
      if (i + 1 >= p.length) throw new Error(`bad pattern: trailing \\ at ${i}`);
      items.push({ atom: { kind: "char", c: p[i + 1] }, q: "" });
      i += 2;
    } else if (c === ".") {
      items.push({ atom: { kind: "any" }, q: "" });
      i++;
    } else if (c === "[") {
      const open = i;
      i++;
      let negated = false;
      if (p[i] === "^") { negated = true; i++; }
      const members: { code: number; pos: number }[] = [];
      let closed = false;
      while (i < p.length) {
        if (p[i] === "]") { closed = true; i++; break; }
        if (p[i] === "\\") {
          if (i + 1 >= p.length) throw new Error(`bad pattern: trailing \\ at ${i}`);
          members.push({ code: p.charCodeAt(i + 1), pos: i });
          i += 2;
        } else {
          members.push({ code: p.charCodeAt(i), pos: i });
          i++;
        }
      }
      if (!closed) throw new Error(`bad pattern: unclosed [ at ${open}`);
      if (members.length === 0) throw new Error(`bad pattern: empty class at ${open}`);
      items.push({ atom: { kind: "class", negated, ranges: classRanges(p, members) }, q: "" });
    } else {
      items.push({ atom: { kind: "char", c }, q: "" });
      i++;
    }
  }
  return items;
}

// A member is "-" only if unescaped; the range a-b needs a member, an unescaped "-", and a member.
function classRanges(p: string, members: { code: number; pos: number }[]): [number, number][] {
  const ranges: [number, number][] = [];
  const isDash = (k: number) => p[members[k].pos] === "-";
  let k = 0;
  while (k < members.length) {
    if (k > 0 || !isDash(k)) {
      if (k + 2 < members.length && isDash(k + 1)) {
        const lo = members[k].code, hi = members[k + 2].code;
        if (hi < lo) throw new Error(`bad pattern: bad range at ${members[k].pos}`);
        ranges.push([lo, hi]);
        k += 3;
        continue;
      }
    }
    ranges.push([members[k].code, members[k].code]);
    k++;
  }
  return ranges;
}

function hit(a: Atom, ch: string): boolean {
  if (a.kind === "any") return true;
  if (a.kind === "char") return a.c === ch;
  const code = ch.charCodeAt(0);
  const inside = a.ranges.some(([lo, hi]) => code >= lo && code <= hi);
  return inside !== a.negated;
}

export function matches(pattern: string, text: string): boolean {
  const items = parse(pattern);
  const n = items.length, m = text.length;
  // ok[i][j]: items from i match text from j to the end.
  const ok: boolean[][] = Array.from({ length: n + 1 }, () => new Array(m + 1).fill(false));
  ok[n][m] = true;
  for (let i = n - 1; i >= 0; i--) {
    const { atom, q } = items[i];
    for (let j = m; j >= 0; j--) {
      const one = j < m && hit(atom, text[j]);
      if (q === "") ok[i][j] = one && ok[i + 1][j + 1];
      else if (q === "?") ok[i][j] = ok[i + 1][j] || (one && ok[i + 1][j + 1]);
      else if (q === "*") ok[i][j] = ok[i + 1][j] || (one && ok[i][j + 1]);
      else ok[i][j] = one && (ok[i + 1][j + 1] || ok[i][j + 1]);
    }
  }
  return ok[0][0];
}
