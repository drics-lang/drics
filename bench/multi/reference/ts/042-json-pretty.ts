export interface Member {
  key: string;
  value: Json;
}

export type Json =
  | { kind: "Null" }
  | { kind: "Bool"; value: boolean }
  | { kind: "Num"; value: number }
  | { kind: "Text"; value: string }
  | { kind: "Arr"; items: Json[] }
  | { kind: "Obj"; members: Member[] };

function quote(s: string): string {
  let out = '"';
  for (const c of s) {
    const code = c.charCodeAt(0);
    if (c === '"') out += '\\"';
    else if (c === "\\") out += "\\\\";
    else if (c === "\n") out += "\\n";
    else if (c === "\t") out += "\\t";
    else if (code < 32) out += "\\u00" + code.toString(16).padStart(2, "0");
    else out += c;
  }
  return out + '"';
}

function render(j: Json, depth: number): string {
  const inner = "  ".repeat(depth + 1);
  const close = "  ".repeat(depth);
  switch (j.kind) {
    case "Null": return "null";
    case "Bool": return j.value ? "true" : "false";
    case "Num": return String(j.value);
    case "Text": return quote(j.value);
    case "Arr":
      if (j.items.length === 0) return "[]";
      return "[\n" + j.items.map((x) => inner + render(x, depth + 1)).join(",\n") + "\n" + close + "]";
    case "Obj":
      if (j.members.length === 0) return "{}";
      return "{\n" + j.members.map((m) => inner + quote(m.key) + ": " + render(m.value, depth + 1)).join(",\n") +
        "\n" + close + "}";
  }
}

export function pretty(j: Json): string {
  return render(j, 0);
}
