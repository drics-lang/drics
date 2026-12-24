import assert from "node:assert";

export interface Event {
  time: number;
  name: string;
}

export type Handler = (e: Event) => Event[];

type Entry = { event: Event; seq: number };

const before = (a: Entry, b: Entry) => a.event.time < b.event.time || (a.event.time === b.event.time && a.seq < b.seq);

class Heap {
  items: Entry[] = [];
  push(e: Entry): void {
    const h = this.items;
    h.push(e);
    let i = h.length - 1;
    while (i > 0) {
      const p = (i - 1) >> 1;
      if (!before(h[i], h[p])) break;
      [h[i], h[p]] = [h[p], h[i]];
      i = p;
    }
  }
  pop(): Entry {
    const h = this.items;
    const top = h[0];
    const last = h.pop()!;
    if (h.length > 0) {
      h[0] = last;
      let i = 0;
      for (;;) {
        const l = 2 * i + 1, r = l + 1;
        let m = i;
        if (l < h.length && before(h[l], h[m])) m = l;
        if (r < h.length && before(h[r], h[m])) m = r;
        if (m === i) break;
        [h[i], h[m]] = [h[m], h[i]];
        i = m;
      }
    }
    return top;
  }
}

export function simulate(start: Event[], handler: Handler, limit: number): string[] {
  assert(limit > 0);
  const heap = new Heap();
  let seq = 0;
  for (const e of start) heap.push({ event: e, seq: seq++ });
  const log: string[] = [];
  let taken = 0;
  while (heap.items.length > 0) {
    if (taken === limit) throw new Error(`stopped after ${limit} events`);
    const { event } = heap.pop();
    taken++;
    log.push(`${event.time} ${event.name}`);
    for (const next of handler(event)) {
      if (next.time < event.time) {
        throw new Error(`${event.name} at ${event.time} schedules ${next.name} at ${next.time} in the past`);
      }
      heap.push({ event: next, seq: seq++ });
    }
  }
  return log;
}
