export interface Setting {
  key: string;
  value: string;
}

export function parse_setting(line: string): Setting {
  const i = line.indexOf("=");
  if (i < 0) throw new Error("missing =");
  const key = line.slice(0, i).trim();
  if (key === "") throw new Error("empty key");
  return { key, value: line.slice(i + 1).trim() };
}
