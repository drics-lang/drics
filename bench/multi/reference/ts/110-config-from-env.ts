import process from "node:process";

export interface ServerConf {
  host: string;
  port: number;
  workers: number;
  debug: boolean;
}

function trimSpaces(s: string): string {
  let a = 0;
  let b = s.length;
  while (a < b && s[a] === " ") a++;
  while (b > a && s[b - 1] === " ") b--;
  return s.slice(a, b);
}

function numberVar(name: string, fallback: number, lo: number, hi: number, what: string): number {
  const raw = process.env[name];
  if (raw === undefined) return fallback;
  const v = trimSpaces(raw);
  if (!/^[0-9]+$/.test(v)) throw new Error(`bad ${what}`);
  const n = Number(v);
  if (n < lo || n > hi) throw new Error(`${what} out of range`);
  return n;
}

export function conf_from_env(prefix: string): ServerConf {
  const rawHost = process.env[prefix + "HOST"];
  const host = rawHost === undefined ? "localhost" : trimSpaces(rawHost);
  if (host === "") throw new Error("empty host");
  const port = numberVar(prefix + "PORT", 8080, 1, 65535, "port");
  const workers = numberVar(prefix + "WORKERS", 4, 1, 64, "workers");
  const rawDebug = process.env[prefix + "DEBUG"];
  let debug = false;
  if (rawDebug !== undefined) {
    const d = trimSpaces(rawDebug);
    if (d === "true" || d === "1") debug = true;
    else if (d === "false" || d === "0") debug = false;
    else throw new Error("bad debug");
  }
  return { host, port, workers, debug };
}
