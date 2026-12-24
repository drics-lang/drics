import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { createHmac, timingSafeEqual } from "node:crypto";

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


const secret = process.env.WEBHOOK_SECRET ?? "";
const events: { id: string; type: string }[] = [];
const ids = new Set<string>();

runService((method, target, h, body) => {
  const u = new URL(target, "http://x");
  if (u.pathname === "/webhook") {
    if (method !== "POST") return jerr(405, "method not allowed");
    const want = Buffer.from("sha256=" + createHmac("sha256", secret).update(body).digest("hex"));
    const got = h["x-signature"] ?? "";
    const gotB = Buffer.from(got.startsWith("sha256=") ? "sha256=" + got.slice(7).toLowerCase() : got);
    if (gotB.length !== want.length || !timingSafeEqual(gotB, want)) return jerr(401, "bad signature");
    let ev: any;
    try { ev = JSON.parse(body.toString("utf8")); } catch { return jerr(400, "bad json"); }
    if (typeof ev !== "object" || ev === null || Array.isArray(ev) || typeof ev.id !== "string" || typeof ev.type !== "string" || !("data" in ev))
      return jerr(400, "bad event");
    if (ids.has(ev.id)) return jresp(200, { status: "duplicate" });
    ids.add(ev.id);
    events.push({ id: ev.id, type: ev.type });
    return jresp(202, { status: "accepted" });
  }
  if (u.pathname === "/events") {
    if (method !== "GET") return jerr(405, "method not allowed");
    const t = u.searchParams.get("type");
    return jresp(200, { events: events.filter((e) => t === null || e.type === t) });
  }
  return jerr(404, "not found");
});
