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

async function main(base: string): Promise<number> {
  const seen = new Map<number, number>();
  let pages = 0;
  let cursor: string | null = null;
  for (;;) {
    const p = new URLSearchParams({ limit: "50" });
    if (cursor !== null) p.append("cursor", cursor);
    const r = await httpRequest("GET", base.replace(/\/+$/, "") + "/items?" + p.toString());
    if (!r) { process.stderr.write("no answer\n"); return 1; }
    if (r.status !== 200) { process.stderr.write(`status ${r.status}\n`); return 1; }
    const page = JSON.parse(r.body.toString("utf8"));
    pages++;
    for (const it of page.items) if (!seen.has(it.id)) seen.set(it.id, it.value);
    cursor = page.next_cursor ?? null;
    if (cursor === null) break;
  }
  let sum = 0;
  let best: [number, number] | null = null;
  for (const [i, v] of seen) {
    sum += v;
    if (!best || v > best[1] || (v === best[1] && i < best[0])) best = [i, v];
  }
  const out = [`pages: ${pages}`, `items: ${seen.size}`, `sum: ${sum}`];
  if (best) out.push(`max: id ${best[0]} (value ${best[1]})`);
  process.stdout.write(out.join("\n") + "\n");
  return 0;
}

process.exitCode = await main(process.argv[2]);
