export interface Version {
  major: number;
  minor: number;
  patch: number;
  pre: string;
}

const isNum = (s: string) => /^[0-9]+$/.test(s);

function parseVersion(text: string): Version {
  const dash = text.indexOf("-");
  const core = dash < 0 ? text : text.slice(0, dash);
  const pre = dash < 0 ? "" : text.slice(dash + 1);
  const parts = core.split(".");
  if (parts.length !== 3) throw new Error(`expected major.minor.patch in ${text}`);
  if (!parts.every(isNum)) throw new Error(`bad number in ${text}`);
  if (parts.some((p) => p.length > 1 && p[0] === "0")) throw new Error(`leading zero in ${text}`);
  if (dash >= 0 && (pre.split(".").some((id) => id === "") || !/^[0-9A-Za-z.-]*$/.test(pre))) {
    throw new Error(`bad pre-release in ${text}`);
  }
  return { major: Number(parts[0]), minor: Number(parts[1]), patch: Number(parts[2]), pre };
}

function cmpIdent(x: string, y: string): number {
  const xn = isNum(x), yn = isNum(y);
  if (xn && yn) return Math.sign(Number(x) - Number(y));
  if (xn) return -1;
  if (yn) return 1;
  return x < y ? -1 : x > y ? 1 : 0;
}

function precedence(a: Version, b: Version): number {
  const core = a.major - b.major || a.minor - b.minor || a.patch - b.patch;
  if (core !== 0) return core;
  if (a.pre === "" || b.pre === "") return (a.pre === "" ? 1 : 0) - (b.pre === "" ? 1 : 0);
  const xs = a.pre.split("."), ys = b.pre.split(".");
  for (let k = 0; k < Math.min(xs.length, ys.length); k++) {
    const c = cmpIdent(xs[k], ys[k]);
    if (c !== 0) return c;
  }
  return xs.length - ys.length;
}

export function sort_versions(texts: string[]): Version[] {
  return texts.map(parseVersion).sort(precedence);
}
