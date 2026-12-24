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

type Todo = { id: number; title: string; done: boolean };
const items = new Map<number, Todo>();
let next = 1;

function parseObj(body: Buffer): Record<string, unknown> | null {
  try {
    const v = JSON.parse(body.toString("utf8"));
    return typeof v === "object" && v !== null && !Array.isArray(v) ? v : null;
  } catch { return null; }
}

const goodTitle = (t: unknown): t is string => typeof t === "string" && t.trim() !== "";

runService((method, target, _h, body) => {
  const u = new URL(target, "http://x");
  const path = u.pathname;
  if (path === "/todos") {
    if (method === "GET") {
      let list = [...items.values()].sort((a, b) => a.id - b.id);
      const d = u.searchParams.get("done");
      if (d !== null) {
        if (d !== "true" && d !== "false") return jerr(400, "done must be true or false");
        list = list.filter((t) => t.done === (d === "true"));
      }
      return jresp(200, list);
    }
    if (method === "POST") {
      const o = parseObj(body);
      if (!o) return jerr(400, "body must be a JSON object");
      const done = "done" in o ? o.done : false;
      if (!goodTitle(o.title) || typeof done !== "boolean") return jerr(400, "bad todo");
      const t = { id: next++, title: o.title.trim(), done };
      items.set(t.id, t);
      return jresp(201, t);
    }
    return jerr(405, "method not allowed");
  }
  const m = /^\/todos\/([^/]+)$/.exec(path);
  if (!m) return jerr(404, "not found");
  if (!["GET", "PATCH", "DELETE"].includes(method)) return jerr(405, "method not allowed");
  const id = /^[0-9]+$/.test(m[1]) ? Number(m[1]) : -1;
  const t = items.get(id);
  if (!t) return jerr(404, "no such todo");
  if (method === "GET") return jresp(200, t);
  if (method === "DELETE") { items.delete(id); return [204, {}, Buffer.alloc(0)]; }
  const o = parseObj(body);
  if (!o) return jerr(400, "body must be a JSON object");
  const n = { ...t };
  if ("title" in o) { if (!goodTitle(o.title)) return jerr(400, "bad title"); n.title = o.title.trim(); }
  if ("done" in o) { if (typeof o.done !== "boolean") return jerr(400, "bad done"); n.done = o.done; }
  items.set(id, n);
  return jresp(200, n);
});
