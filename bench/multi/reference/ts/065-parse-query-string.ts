const HEX = /^[0-9a-fA-F]{2}$/;

function decode(s: string, offset: number): string {
  let out = "";
  for (let i = 0; i < s.length;) {
    const c = s[i];
    if (c === "+") { out += " "; i++; }
    else if (c === "%") {
      const hh = s.slice(i + 1, i + 3);
      const code = HEX.test(hh) ? parseInt(hh, 16) : -1;
      if (code < 32 || code > 126) throw new Error(`bad escape at ${offset + i}`);
      out += String.fromCharCode(code);
      i += 3;
    } else { out += c; i++; }
  }
  return out;
}

export function parse_query(text: string): Map<string, string> {
  const res = new Map<string, string>();
  let pos = 0;
  for (const piece of text.split("&")) {
    const start = pos;
    pos += piece.length + 1;
    if (piece === "") continue;
    const eq = piece.indexOf("=");
    let key: string, val: string;
    if (eq < 0) { key = decode(piece, start); val = ""; }
    else { key = decode(piece.slice(0, eq), start); val = decode(piece.slice(eq + 1), start + eq + 1); }
    if (key === "") throw new Error("empty key");
    res.set(key, val);
  }
  return res;
}
