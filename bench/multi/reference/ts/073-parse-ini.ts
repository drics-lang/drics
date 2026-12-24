const trimSpaces = (s: string) => s.replace(/^ +| +$/g, "");

export function parse_ini(text: string): Map<string, Map<string, string>> {
  const res = new Map<string, Map<string, string>>();
  let section: string | null = null;
  text.split("\n").forEach((raw, i) => {
    const no = i + 1;
    const line = trimSpaces(raw);
    if (line === "" || line[0] === ";" || line[0] === "#") return;
    if (line[0] === "[") {
      if (line.length < 2 || !line.endsWith("]")) throw new Error(`line ${no}: bad section header`);
      const name = trimSpaces(line.slice(1, -1));
      if (name === "") throw new Error(`line ${no}: empty section name`);
      if (!res.has(name)) res.set(name, new Map());
      section = name;
      return;
    }
    const eq = line.indexOf("=");
    if (eq < 0) throw new Error(`line ${no}: expected key = value`);
    const key = trimSpaces(line.slice(0, eq));
    if (key === "") throw new Error(`line ${no}: empty key`);
    if (section === null) throw new Error(`line ${no}: key outside section`);
    const m = res.get(section)!;
    if (m.has(key)) throw new Error(`line ${no}: duplicate key ${key}`);
    m.set(key, trimSpaces(line.slice(eq + 1)));
  });
  return res;
}
