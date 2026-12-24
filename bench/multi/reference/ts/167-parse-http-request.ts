export interface Pair {
  name: string;
  value: string;
}

export interface Request {
  method: string;
  path: string;
  query: Pair[];
  version: string;
  headers: Pair[];
  body: string;
}

const HEX = /^[0-9a-fA-F]{2}$/;

function decode(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === "+") out += " ";
    else if (c === "%") {
      const h = s.slice(i + 1, i + 3);
      const code = HEX.test(h) ? parseInt(h, 16) : -1;
      if (code < 32 || code > 126) throw new Error("bad escape in query");
      out += String.fromCharCode(code);
      i += 2;
    } else out += c;
  }
  return out;
}

export function parse_query(query: string): Map<string, string> {
  const out = new Map<string, string>();
  for (const piece of query.split("&")) {
    if (piece === "") continue;
    const eq = piece.indexOf("=");
    const k = decode(eq < 0 ? piece : piece.slice(0, eq));
    const v = decode(eq < 0 ? "" : piece.slice(eq + 1));
    if (k === "") throw new Error("empty key in query");
    out.set(k, v);
  }
  return out;
}

function sortedPairs(m: Map<string, string>): Pair[] {
  return [...m.keys()].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0)).map((name) => ({ name, value: m.get(name)! }));
}

export function parse_request(text: string): Request {
  const end = text.indexOf("\r\n\r\n");
  if (end < 0) throw new Error("incomplete headers");
  const lines = text.slice(0, end).split("\r\n");
  const body = text.slice(end + 4);
  const parts = lines[0].split(" ");
  if (parts.length !== 3 || parts.some((p) => p === "")) throw new Error("bad request line");
  const [method, target, version] = parts;
  if (!/^[A-Z]+$/.test(method)) throw new Error("bad method");
  if (!target.startsWith("/")) throw new Error("bad target");
  const q = target.indexOf("?");
  const path = q < 0 ? target : target.slice(0, q);
  const query = q < 0 ? new Map<string, string>() : parse_query(target.slice(q + 1));
  if (version !== "HTTP/1.0" && version !== "HTTP/1.1") throw new Error("bad version");
  const headers = new Map<string, string>();
  for (let i = 1; i < lines.length; i++) {
    const ln = lines[i];
    const c = ln.indexOf(":");
    const name = c < 0 ? "" : ln.slice(0, c);
    if (!/^[A-Za-z0-9-]+$/.test(name)) throw new Error(`bad header at line ${i + 1}`);
    const key = name.toLowerCase();
    const val = ln.slice(c + 1).replace(/^[ \t]+|[ \t]+$/g, "");
    headers.set(key, headers.has(key) ? headers.get(key) + ", " + val : val);
  }
  if (version === "HTTP/1.1" && !headers.has("host")) throw new Error("missing host");
  const cl = headers.get("content-length");
  if (cl !== undefined) {
    if (!/^[0-9]{1,9}$/.test(cl)) throw new Error("bad content-length");
    if (body.length < Number(cl)) throw new Error("body too short");
    if (body.length > Number(cl)) throw new Error("body too long");
  } else if (body !== "") throw new Error("body without content-length");
  return { method, path, query: sortedPairs(query), version, headers: sortedPairs(headers), body };
}
