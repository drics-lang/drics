export interface CacheEntry {
  key: string;
  stored_at: number;
  ttl: number;
}

export function fresh_keys(entries: CacheEntry[]): string[] {
  const now = Date.now();
  for (const e of entries) {
    if (e.ttl < 0) throw new Error(`bad ttl for ${e.key}`);
    if (e.stored_at > now) throw new Error(`entry ${e.key} from the future`);
  }
  const latest = new Map<string, CacheEntry>();
  for (const e of entries) {
    const old = latest.get(e.key);
    if (old === undefined || e.stored_at >= old.stored_at) latest.set(e.key, e);
  }
  return [...latest.keys()].filter((k) => now < latest.get(k)!.stored_at + latest.get(k)!.ttl).sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
}
