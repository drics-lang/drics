export interface Event {
  id: string;
  ts: number;
  payload: string;
}

export function keep_latest(events: Event[]): Event[] {
  const latest = new Map<string, Event>();
  for (const e of events) {
    const old = latest.get(e.id);
    if (!old || e.ts >= old.ts) latest.set(e.id, e);
  }
  return [...latest.values()].sort((a, b) => (a.ts !== b.ts ? a.ts - b.ts : a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
}
