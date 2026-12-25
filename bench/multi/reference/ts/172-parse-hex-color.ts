export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export function parse_hex_color(s: string): Rgb {
  const t = s.replace(/^ +| +$/g, "");
  if (!t.startsWith("#")) throw new Error("missing #");
  const cs = [...t.slice(1)];
  if (cs.length !== 3 && cs.length !== 6) throw new Error("bad length");
  const v: number[] = [];
  for (const c of cs) {
    const k = "0123456789abcdef".indexOf(c.toLowerCase());
    if (c.length !== 1 || k < 0 || !/^[0-9a-fA-F]$/.test(c)) throw new Error(`bad digit ${c}`);
    v.push(k);
  }
  if (v.length === 3) return { r: v[0] * 17, g: v[1] * 17, b: v[2] * 17 };
  return { r: v[0] * 16 + v[1], g: v[2] * 16 + v[3], b: v[4] * 16 + v[5] };
}
