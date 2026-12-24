import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { createHash } from "node:crypto";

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


const links = new Map<string, { url: string; visits: number }>();
const view = (c: string) => ({ code: c, url: links.get(c)!.url, visits: links.get(c)!.visits });

runService((method, target, _h, body) => {
  const path = target.split("?")[0];
  if (path === "/links") {
    if (method === "GET") {
      const cs = [...links.keys()].sort((a, b) => links.get(b)!.visits - links.get(a)!.visits || (a < b ? -1 : a > b ? 1 : 0));
      return jresp(200, { links: cs.map(view) });
    }
    if (method !== "POST") return jerr(405, "method not allowed");
    let o: any;
    try { o = JSON.parse(body.toString("utf8")); } catch { return jerr(400, "bad json"); }
    const u = typeof o === "object" && o !== null && !Array.isArray(o) ? o.url : undefined;
    if (typeof u !== "string" || !/^https?:\/\/[^/?#]+/.test(u) || /[ \t\r\n]/.test(u)) return jerr(400, "bad url");
    const c = createHash("sha256").update(u, "utf8").digest("hex").slice(0, 8);
    const isNew = !links.has(c);
    if (isNew) links.set(c, { url: u, visits: 0 });
    return jresp(isNew ? 201 : 200, { code: c, url: u, short: "/r/" + c });
  }
  const m = /^\/(r|links)\/([^/]*)$/.exec(path);
  if (!m) return jerr(404, "not found");
  if (method !== "GET") return jerr(405, "method not allowed");
  const l = links.get(m[2]);
  if (!l) return jerr(404, "no such link");
  if (m[1] === "r") { l.visits++; return [302, { location: l.url }, Buffer.alloc(0)]; }
  return jresp(200, view(m[2]));
});
