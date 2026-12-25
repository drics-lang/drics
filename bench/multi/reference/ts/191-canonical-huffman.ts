const cmp = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

export function canonical_codes(lengths: Map<string, number>): Map<string, string> {
  if (lengths.size === 0) throw new Error("no symbols");
  const syms = [...lengths.keys()].sort(cmp);
  for (const s of syms) if ([...s].length !== 1) throw new Error(`bad symbol ${s}`);
  for (const s of syms) {
    const n = lengths.get(s)!;
    if (n < 1 || n > 30) throw new Error(`bad length for ${s}`);
  }
  if (syms.reduce((a, s) => a + 2 ** (30 - lengths.get(s)!), 0) > 2 ** 30) throw new Error("over-subscribed");
  const order = [...syms].sort((a, b) => lengths.get(a)! - lengths.get(b)! || cmp(a, b));
  const out = new Map<string, string>();
  let code = 0;
  let prev = lengths.get(order[0])!;
  order.forEach((s, k) => {
    const n = lengths.get(s)!;
    if (k > 0) code = (code + 1) * 2 ** (n - prev);
    prev = n;
    out.set(s, code.toString(2).padStart(n, "0"));
  });
  return out;
}

export function decode_canonical(bits: string, lengths: Map<string, number>): string {
  const codes = canonical_codes(lengths);
  for (let i = 0; i < bits.length; i++) if (bits[i] !== "0" && bits[i] !== "1") throw new Error(`bad bit at ${i}`);
  const back = new Map<string, string>();
  let longest = 0;
  for (const [s, c] of codes) {
    back.set(c, s);
    longest = Math.max(longest, c.length);
  }
  const out: string[] = [];
  let cur = "";
  let start = 0;
  for (let i = 0; i < bits.length; i++) {
    if (cur === "") start = i;
    cur += bits[i];
    const s = back.get(cur);
    if (s !== undefined) {
      out.push(s);
      cur = "";
    } else if (cur.length >= longest) throw new Error(`invalid code at ${start}`);
  }
  if (cur !== "") throw new Error(`truncated at ${start}`);
  return out.join("");
}
