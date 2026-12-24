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


function parseCsv(text: string): string[][] {
  const rows: string[][] = [];
  for (let line of text.split("\n")) {
    if (line.endsWith("\r")) line = line.slice(0, -1);
    if (line === "") continue;
    const f: string[] = [];
    let cur = "", q = false, i = 0;
    for (; i < line.length; i++) {
      const c = line[i];
      if (q) {
        if (c === '"') { if (line[i + 1] === '"') { cur += '"'; i++; } else q = false; }
        else cur += c;
      } else if (c === '"' && cur === "") q = true;
      else if (c === ",") { f.push(cur); cur = ""; }
      else cur += c;
    }
    f.push(cur);
    rows.push(f);
  }
  return rows;
}

async function main(base: string, path: string): Promise<number> {
  const token = process.env.API_TOKEN;
  if (!token) { process.stderr.write("API_TOKEN is not set\n"); return 1; }
  let text: string;
  try { text = readFileSync(path, "utf8"); } catch (e) { process.stderr.write(`${e}\n`); return 1; }
  const c = { created: 0, existing: 0, rejected: 0, failed: 0 };
  const out: string[] = [];
  for (const [name, email, plan] of parseCsv(text).slice(1)) {
    const body = Buffer.from(JSON.stringify({ name, email, plan }));
    const r = await httpRequest("POST", base.replace(/\/+$/, "") + "/users", { "content-type": "application/json",
      authorization: "Bearer " + token, "idempotency-key": createHash("sha256").update(email.toLowerCase()).digest("hex") }, body);
    const js = () => JSON.parse(r!.body.toString("utf8"));
    if (r?.status === 201) { out.push(`created ${email} id=${js().id}`); c.created++; }
    else if (r?.status === 409) { out.push(`exists ${email} id=${js().id}`); c.existing++; }
    else if (r?.status === 422) { out.push(`rejected ${email}: ${js().error}`); c.rejected++; }
    else { out.push(`failed ${email}: ${r ? r.status : "error"}`); c.failed++; break; }
  }
  out.push(`created ${c.created}, existing ${c.existing}, rejected ${c.rejected}, failed ${c.failed}`);
  process.stdout.write(out.join("\n") + "\n");
  return c.rejected === 0 && c.failed === 0 ? 0 : 1;
}

process.exitCode = await main(process.argv[2], process.argv[3]);
