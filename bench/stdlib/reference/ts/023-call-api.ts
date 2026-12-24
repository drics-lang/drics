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

async function main(city: string): Promise<number> {
  const base = process.env.WEATHER_URL, key = process.env.WEATHER_KEY;
  if (!base || !key) { process.stderr.write("WEATHER_URL and WEATHER_KEY must be set\n"); return 1; }
  const url = base.replace(/\/+$/, "") + "/v1/current?" + new URLSearchParams({ city }).toString();
  const r = await httpRequest("GET", url, { authorization: "Bearer " + key });
  if (!r) { process.stderr.write("no answer\n"); return 1; }
  if (r.status === 404) { process.stderr.write(`unknown city: ${city}\n`); return 2; }
  if (r.status === 401) { process.stderr.write("bad key\n"); return 3; }
  if (r.status !== 200) { process.stderr.write(`status ${r.status}\n`); return 1; }
  let w: any;
  try { w = JSON.parse(r.body.toString("utf8")); } catch { process.stderr.write("bad answer\n"); return 1; }
  if (typeof w?.city !== "string" || typeof w.temp_c !== "number" || typeof w.conditions !== "string" || typeof w.wind_kph !== "number") {
    process.stderr.write("bad answer\n");
    return 1;
  }
  process.stdout.write(`${w.city}: ${w.temp_c.toFixed(1)} C, ${w.conditions}, wind ${Math.round(w.wind_kph)} km/h\n`);
  return 0;
}

process.exitCode = await main(process.argv[2]);
