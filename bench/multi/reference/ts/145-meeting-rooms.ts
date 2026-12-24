import assert from "node:assert";

class Heap {
  a: number[][] = [];
  less(x: number[], y: number[]): boolean {
    for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return x[i] < y[i];
    return false;
  }
  push(v: number[]): void {
    const a = this.a;
    a.push(v);
    let i = a.length - 1;
    while (i > 0) {
      const p = (i - 1) >> 1;
      if (!this.less(a[i], a[p])) break;
      [a[i], a[p]] = [a[p], a[i]];
      i = p;
    }
  }
  pop(): number[] {
    const a = this.a;
    const top = a[0];
    const last = a.pop()!;
    if (a.length > 0) {
      a[0] = last;
      let i = 0;
      for (;;) {
        const l = 2 * i + 1, r = l + 1;
        let m = i;
        if (l < a.length && this.less(a[l], a[m])) m = l;
        if (r < a.length && this.less(a[r], a[m])) m = r;
        if (m === i) break;
        [a[i], a[m]] = [a[m], a[i]];
        i = m;
      }
    }
    return top;
  }
}

export function assign_rooms(meetings: number[][]): number[] {
  for (const m of meetings) assert(m.length === 2 && m[0] >= 0 && m[0] < m[1]);
  const order = meetings.map((_, i) => i).sort((x, y) => meetings[x][0] - meetings[y][0] || x - y);
  const free = new Heap(), busy = new Heap();
  const out = new Array<number>(meetings.length).fill(0);
  let rooms = 0;
  for (const i of order) {
    const [s, e] = meetings[i];
    while (busy.a.length > 0 && busy.a[0][0] <= s) free.push([busy.pop()[1]]);
    const r = free.a.length > 0 ? free.pop()[0] : rooms++;
    out[i] = r;
    busy.push([e, r]);
  }
  return out;
}

export function rooms_needed(meetings: number[][]): number {
  const r = assign_rooms(meetings);
  return r.length === 0 ? 0 : Math.max(...r) + 1;
}
