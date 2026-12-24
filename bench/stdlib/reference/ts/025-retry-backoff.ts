import { readFileSync } from "node:fs";
import { request } from "node:http";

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

const DELAYS = [100, 200, 400, 800];
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function main(url: string): Promise<number> {
  const out = (s: string) => process.stdout.write(s);
  for (let n = 1; n <= 5; n++) {
    const r = await httpRequest("GET", url, { "x-attempt": String(n) }, undefined, 2000);
    out(`attempt ${n}: ${r ? r.status : "error"}\n`);
    if (r && r.status >= 200 && r.status <= 299) {
      const t = r.body.toString("utf8");
      out(t.endsWith("\n") ? t : t + "\n");
      return 0;
    }
    if (r && ![429, 500, 502, 503, 504].includes(r.status)) { out(`failed: ${r.status}\n`); return 1; }
    if (n < 5) {
      const ra = r?.headers["retry-after"]?.trim();
      await sleep(r && r.status === 429 && ra && /^[0-9]+$/.test(ra) ? Number(ra) * 1000 : DELAYS[n - 1]);
    }
  }
  out("gave up after 5 attempts\n");
  return 1;
}

process.exitCode = await main(process.argv[2]);
