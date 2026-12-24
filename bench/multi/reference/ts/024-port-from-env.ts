export function port_from_env(name: string): number {
  const raw = process.env[name];
  if (raw === undefined) return 8080;
  const s = raw.trim();
  if (!/^[+-]?[0-9]+$/.test(s)) throw new Error("invalid port");
  const port = Number(s);
  if (port < 1 || port > 65535) throw new Error("port out of range");
  return port;
}
