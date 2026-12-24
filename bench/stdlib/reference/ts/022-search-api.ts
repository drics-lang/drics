import { readFileSync } from "node:fs";
import { createServer } from "node:http";

// ---- serve / handle (the same handler behind both) ----
type Resp = [number, Record<string, string>, Buffer];
type App = (method: string, target: string, headers: Record<string, string>, body: Buffer) => Resp;

function jresp(status: number, obj: unknown): Resp {
  return [status, { "content-type": "application/json" }, Buffer.from(JSON.stringify(obj))];
}

function jerr(status: number, msg: string): Resp {
  return jresp(status, { error: msg });
}

function runService(app: App) {
  const argv = process.argv.slice(2);
  if (argv[0] === "handle") {
    const out: string[] = [];
    for (const line of readFileSync(0, "utf8").split("\n")) {
      if (!line.trim()) continue;
      const r = JSON.parse(line);
      const h: Record<string, string> = {};
      for (const [k, v] of Object.entries(r.headers ?? {})) h[k.toLowerCase()] = String(v);
      const [st, hd, b] = app(r.method, r.path, h, Buffer.from(r.body ?? "", "utf8"));
      out.push(JSON.stringify({ status: st, headers: hd, body: b.toString("utf8") }));
    }
    process.stdout.write(out.map((l) => l + "\n").join(""));
    return;
  }
  if (argv.length !== 2 || argv[0] !== "serve") {
    process.stderr.write("usage: PROG serve PORT | PROG handle\n");
    process.exitCode = 2;
    return;
  }
  createServer((req, res) => {
    const chunks: Buffer[] = [];
    req.on("data", (c: Buffer) => chunks.push(c));
    req.on("end", () => {
      const h: Record<string, string> = {};
      for (const [k, v] of Object.entries(req.headers)) h[k] = Array.isArray(v) ? v.join(", ") : String(v);
      const [st, hd, b] = app(req.method ?? "GET", req.url ?? "/", h, Buffer.concat(chunks));
      res.writeHead(st, { ...hd, "content-length": String(b.length) });
      res.end(b);
    });
  }).listen(Number(argv[1]), "127.0.0.1");
}
// ---- end of serve / handle ----

type Book = { id: number; title: string; author: string; year: number; tags: string[] };
const BOOKS: Book[] = JSON.parse(readFileSync("books.json", "utf8"));
const low = (s: string) => s.replace(/[A-Z]/g, (c) => c.toLowerCase());

runService((method, target) => {
  const u = new URL(target, "http://x");
  if (u.pathname !== "/search") return jerr(404, "not found");
  if (method !== "GET") return jerr(405, "method not allowed");
  const q: Record<string, string> = {};
  for (const [k, v] of u.searchParams) if (!(k in q)) q[k] = v;
  for (const k of Object.keys(q)) if (q[k] === "") delete q[k];
  const ls = q.limit ?? "10", os = q.offset ?? "0";
  if (!/^[0-9]+$/.test(ls) || Number(ls) < 1 || Number(ls) > 50) return jerr(400, "limit must be 1 to 50");
  if (!/^[0-9]+$/.test(os)) return jerr(400, "offset must be 0 or more");
  const limit = Number(ls), offset = Number(os);
  const hits = BOOKS.filter((b) => (!("q" in q) || low(b.title).includes(low(q.q))) &&
    (!("author" in q) || low(b.author) === low(q.author)) && (!("tag" in q) || b.tags.includes(q.tag)))
    .sort((a, b) => a.year - b.year || a.id - b.id);
  let next: string | null = null;
  if (offset + limit < hits.length) {
    const p = new URLSearchParams();
    for (const k of ["q", "author", "tag"]) if (k in q) p.append(k, q[k]);
    p.append("limit", String(limit));
    p.append("offset", String(offset + limit));
    next = "/search?" + p.toString();
  }
  return jresp(200, { total: hits.length, items: hits.slice(offset, offset + limit).map((b) => ({ id: b.id, title: b.title, year: b.year })), next });
});
