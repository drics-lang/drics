import { readFileSync } from "node:fs";

function fail(msg: string): never {
  process.stderr.write(msg + "\n");
  process.exit(1);
}

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);

function load(path: string): Record<string, unknown> {
  let v: unknown;
  try { v = JSON.parse(readFileSync(path, "utf8")); } catch (e) { fail(`${path}: ${e}`); }
  if (!isObj(v)) fail(`${path}: not a JSON object`);
  return v;
}

function merge(a: unknown, b: unknown): unknown {
  if (isObj(a) && isObj(b)) {
    const out: Record<string, unknown> = { ...a };
    for (const [k, v] of Object.entries(b)) out[k] = k in out ? merge(out[k], v) : v;
    return out;
  }
  return b;
}

function setPath(obj: Record<string, unknown>, keys: string[], value: unknown) {
  let d = obj;
  for (const k of keys.slice(0, -1)) {
    if (!isObj(d[k])) d[k] = {};
    d = d[k] as Record<string, unknown>;
  }
  d[keys[keys.length - 1]] = value;
}

function parseValue(s: string): unknown {
  try { return JSON.parse(s); } catch { return s; }
}

const argv = process.argv.slice(2);
if (argv.length < 2) fail("usage: PROG DEFAULTS CONFIG [--set KEY=VALUE]...");
const rest = argv.slice(2);
const sets: [string, string][] = [];
while (rest.length) {
  const a = rest.shift()!;
  if (a !== "--set" || !rest.length) fail(`bad argument: ${a}`);
  const kv = rest.shift()!;
  const i = kv.indexOf("=");
  if (i < 0) fail(`bad --set argument (no =): ${kv}`);
  sets.push([kv.slice(0, i), kv.slice(i + 1)]);
}
const cfg = merge(load(argv[0]), load(argv[1])) as Record<string, unknown>;
const names = Object.keys(process.env).filter((n) => n.startsWith("APP_")).sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
for (const n of names) setPath(cfg, n.slice(4).toLowerCase().split("__"), parseValue(process.env[n]!));
for (const [k, v] of sets) setPath(cfg, k.split("."), parseValue(v));
process.stdout.write(JSON.stringify(cfg) + "\n");
