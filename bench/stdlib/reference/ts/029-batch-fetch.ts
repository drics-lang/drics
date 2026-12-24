import { readFileSync } from "node:fs";
import { request } from "node:http";
import { createHash } from "node:crypto";

type HttpResp = { status: number; headers: Record<string, string>; body: Buffer };

function httpRequest(method: string, url: string, headers: Record<string, string> = {}, body?: Buffer,
  timeoutMs = 10000): Promise<HttpResp | null> {
  return new Promise((resolve) => {
    let done = false;
    const finish = (v: HttpResp | null) => { if (!done) { done = true; clearTimeout(timer); resolve(v); } };
    const h = { ...headers };
    if (body) h["content-length"] = String(body.length);
    const req = request(url, { method, headers: h }, (res) => {
      const chunks: Buffer[] = [];
      res.on("data", (c: Buffer) => chunks.push(c));
      res.on("end", () => {
        const hd: Record<string, string> = {};
        for (const [k, v] of Object.entries(res.headers)) hd[k] = Array.isArray(v) ? v.join(", ") : String(v);
        finish({ status: res.statusCode ?? 0, headers: hd, body: Buffer.concat(chunks) });
      });
      res.on("error", () => finish(null));
    });
    const timer = setTimeout(() => { req.destroy(); finish(null); }, timeoutMs);
    req.on("error", () => finish(null));
    req.end(body);
  });
}


async function main(path: string): Promise<number> {
  let urls: string[];
  try { urls = readFileSync(path, "utf8").split("\n").map((l) => l.trim()).filter((l) => l); }
  catch (e) { process.stderr.write(`${e}\n`); return 1; }
  const res = await Promise.all(urls.map((u) => httpRequest("GET", u, {}, undefined, 2000).catch(() => null)));
  let ok = 0;
  const out = res.map((r, i) => {
    if (!r) return `ERR - - ${urls[i]}`;
    if (r.status >= 200 && r.status <= 299) ok++;
    return `${r.status} ${r.body.length} ${createHash("sha256").update(r.body).digest("hex").slice(0, 12)} ${urls[i]}`;
  });
  out.push(`ok: ${ok}, failed: ${res.length - ok}`);
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = await main(process.argv[2]);
