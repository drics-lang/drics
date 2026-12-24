import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { statSync } from "node:fs";
import { join } from "node:path";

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


const TYPES: Record<string, string> = { ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript",
  ".json": "application/json", ".txt": "text/plain; charset=utf-8", ".png": "image/png" };

function decode(s: string): string | null {
  const bytes: number[] = [];
  for (let i = 0; i < s.length;) {
    if (s[i] === "%") {
      const hx = s.slice(i + 1, i + 3);
      if (!/^[0-9A-Fa-f]{2}$/.test(hx)) return null;
      bytes.push(parseInt(hx, 16));
      i += 3;
    } else {
      const cp = s.codePointAt(i)!;
      const ch = String.fromCodePoint(cp);
      bytes.push(...Buffer.from(ch, "utf8"));
      i += ch.length;
    }
  }
  try { return new TextDecoder("utf-8", { fatal: true }).decode(Uint8Array.from(bytes)); } catch { return null; }
}

runService((method, target) => {
  const raw = target.split("?")[0];
  if (!raw.startsWith("/static/")) return jerr(404, "not found");
  if (method !== "GET") return jerr(405, "method not allowed");
  const p = decode(raw.slice(8));
  if (p === null) return jerr(400, "bad escape");
  const parts = p.split("/");
  if (parts.some((x) => x === "" || x === "." || x === ".." || x.includes("\\") || x.includes("\0"))) return jerr(400, "bad path");
  if (parts.some((x) => x.startsWith("."))) return jerr(404, "not found");
  const full = join("public", ...parts);
  try { if (!statSync(full).isFile()) return jerr(404, "not found"); } catch { return jerr(404, "not found"); }
  const name = parts[parts.length - 1];
  const dot = name.lastIndexOf(".");
  const ext = dot > 0 ? name.slice(dot).toLowerCase() : "";
  return [200, { "content-type": TYPES[ext] ?? "application/octet-stream" }, readFileSync(full)];
});
