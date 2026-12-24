import { readFileSync } from "node:fs";
import { request } from "node:http";
import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync, renameSync } from "node:fs";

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


async function main(base: string, name: string, outdir: string): Promise<number> {
  base = base.replace(/\/+$/, "");
  const s = await httpRequest("GET", `${base}/files/${name}.sha256`);
  if (!s || s.status !== 200) { process.stderr.write(`download failed: ${s ? s.status : "no answer"}\n`); return 1; }
  const d = await httpRequest("GET", `${base}/files/${name}`);
  if (!d || d.status !== 200) { process.stderr.write(`download failed: ${d ? d.status : "no answer"}\n`); return 1; }
  const want = s.body.subarray(0, 64).toString("latin1");
  if (!/^[0-9A-Fa-f]{64}$/.test(want) || createHash("sha256").update(d.body).digest("hex") !== want.toLowerCase()) {
    process.stderr.write("checksum mismatch\n");
    return 1;
  }
  mkdirSync(outdir, { recursive: true });
  const tmp = `${outdir}/.${name}.part`;
  writeFileSync(tmp, d.body);
  renameSync(tmp, `${outdir}/${name}`);
  process.stdout.write(`saved ${outdir}/${name} (${d.body.length} bytes)\n`);
  return 0;
}

process.exitCode = await main(process.argv[2], process.argv[3], process.argv[4]);
