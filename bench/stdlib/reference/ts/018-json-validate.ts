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

const bcmp = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));
const ptr = (parts: (string | number)[]) => parts.map((p) => "/" + String(p).replaceAll("~", "~0").replaceAll("/", "~1")).join("");
const isObj = (v: unknown): v is Record<string, any> => typeof v === "object" && v !== null && !Array.isArray(v);

function check(doc: unknown) {
  const errs: { path: string; message: string }[] = [];
  const e = (p: (string | number)[], m: string) => errs.push({ path: ptr(p), message: m });
  if (!isObj(doc)) { e([], "must be an object"); return errs; }
  for (const k of Object.keys(doc)) if (!["id", "email", "items", "coupon"].includes(k)) e([k], "unknown key");
  if (!("id" in doc)) e(["id"], "required");
  else if (!(typeof doc.id === "string" && /^[A-Z]{3}-[0-9]{4}$/.test(doc.id))) e(["id"], "must look like ABC-1234");
  if (!("email" in doc)) e(["email"], "required");
  else {
    const m = doc.email;
    if (!(typeof m === "string" && m.split("@").length === 2 && !m.startsWith("@") && !m.endsWith("@"))) e(["email"], "bad email");
  }
  if (!("items" in doc)) e(["items"], "required");
  else if (!Array.isArray(doc.items) || doc.items.length === 0) e(["items"], "must be a non-empty array");
  else doc.items.forEach((it: unknown, i: number) => {
    if (!isObj(it)) { e(["items", i], "must be an object"); return; }
    for (const k of Object.keys(it)) if (!["sku", "qty", "price"].includes(k)) e(["items", i, k], "unknown key");
    if (!(typeof it.sku === "string" && it.sku !== "")) e(["items", i, "sku"], "non-empty string");
    if (!(Number.isInteger(it.qty) && it.qty >= 1 && it.qty <= 100)) e(["items", i, "qty"], "integer 1..100");
    if (!(typeof it.price === "number" && it.price >= 0)) e(["items", i, "price"], "number >= 0");
  });
  if ("coupon" in doc && !(doc.coupon === null || typeof doc.coupon === "string")) e(["coupon"], "string or null");
  return errs.sort((a, b) => bcmp(a.path, b.path));
}

let checked = 0, valid = 0;
runService((method, target, _h, body) => {
  const path = new URL(target, "http://x").pathname;
  if (path === "/validate") {
    if (method !== "POST") return jerr(405, "method not allowed");
    let doc: unknown;
    try { doc = JSON.parse(body.toString("utf8")); } catch { return jerr(400, "bad json"); }
    const errs = check(doc);
    checked++;
    if (!errs.length) valid++;
    return jresp(200, { valid: errs.length === 0, errors: errs });
  }
  if (path === "/stats") {
    if (method !== "GET") return jerr(405, "method not allowed");
    return jresp(200, { checked, valid });
  }
  return jerr(404, "not found");
});
