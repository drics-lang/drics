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

const store = new Map<string, [number, string]>();
const bcmp = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));

runService((method, target, h, body) => {
  const path = target.split("?")[0];
  if (path === "/kv") {
    if (method !== "GET") return jerr(405, "method not allowed");
    return jresp(200, { keys: [...store.keys()].sort(bcmp) });
  }
  if (!path.startsWith("/kv/")) return jerr(404, "not found");
  const key = path.slice(4);
  if (!["GET", "PUT", "DELETE"].includes(method)) return jerr(405, "method not allowed");
  if (!/^[A-Za-z0-9_-]{1,64}$/.test(key)) return jerr(400, "bad key");
  const cur = store.get(key);
  const etag = cur ? `"v${cur[0]}"` : null;
  if (method === "GET") {
    if (!cur) return jerr(404, "no such key");
    if (h["if-none-match"] === etag) return [304, { etag: etag! }, Buffer.alloc(0)];
    return [200, { "content-type": "text/plain; charset=utf-8", etag: etag! }, Buffer.from(cur[1])];
  }
  if (method === "DELETE" && !cur) return jerr(404, "no such key");
  if ("if-match" in h && (!cur || h["if-match"] !== etag)) return jerr(412, "etag does not match");
  if (method === "DELETE") { store.delete(key); return [204, {}, Buffer.alloc(0)]; }
  if (h["if-none-match"] === "*" && cur) return jerr(412, "key exists");
  const v = cur ? cur[0] + 1 : 1;
  store.set(key, [v, body.toString("utf8")]);
  const r = jresp(cur ? 200 : 201, { key, version: v });
  r[1].etag = `"v${v}"`;
  return r;
});
