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

const CAP = 10000, TOKEN = 2000;
const buckets = new Map<string, [number, number]>();
const stats: Record<string, { allowed: number; limited: number }> = {};

runService((method, target, h) => {
  const path = new URL(target, "http://x").pathname;
  if (path === "/stats" && method === "GET") return jresp(200, stats);
  if (!path.startsWith("/api/")) return jerr(404, "not found");
  const key = h["x-api-key"];
  if (key === undefined) return jerr(401, "missing x-api-key");
  const nowS = h["x-now"] ?? "";
  if (!/^[0-9]+$/.test(nowS)) return jerr(400, "bad x-now");
  const now = Number(nowS);
  let [units, last] = buckets.get(key) ?? [CAP, now];
  units = Math.min(CAP, units + Math.max(0, now - last));
  last = Math.max(last, now);
  const st = (stats[key] ??= { allowed: 0, limited: 0 });
  if (units >= TOKEN) {
    units -= TOKEN;
    buckets.set(key, [units, last]);
    st.allowed++;
    return jresp(200, { ok: true, remaining: Math.floor(units / TOKEN) });
  }
  buckets.set(key, [units, last]);
  st.limited++;
  const r = jerr(429, "rate limited");
  r[1]["retry-after"] = String(Math.ceil((TOKEN - units) / 1000));
  return r;
});
