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

interface Entry {
  value: number;
  count: number;
  last: number;
}

function run(capacity: number, ops: string[]): [number[], number[]] {
  assert(capacity >= 1);
  const cache = new Map<number, Entry>();
  const heap = new Heap(); // [count, last, key]; stale entries are skipped
  const out: number[] = [];
  ops.forEach((op, t) => {
    const w = op.split(" ");
    const k = Number(w[1]);
    let e = cache.get(k);
    if (w[0] === "get") {
      if (e === undefined) { out.push(-1); return; }
      out.push(e.value);
      e.count++;
    } else if (e !== undefined) {
      e.value = Number(w[2]);
      e.count++;
    } else {
      if (cache.size >= capacity) {
        for (;;) {
          const [c, l, old] = heap.pop();
          const o = cache.get(old);
          if (o !== undefined && o.count === c && o.last === l) { cache.delete(old); break; }
        }
      }
      e = { value: Number(w[2]), count: 1, last: t };
      cache.set(k, e);
    }
    e.last = t;
    heap.push([e.count, t, k]);
  });
  const keys = [...cache.keys()];
  keys.sort((x, y) => cache.get(x)!.count - cache.get(y)!.count || cache.get(x)!.last - cache.get(y)!.last);
  return [out, keys];
}

export function lfu_gets(capacity: number, ops: string[]): number[] {
  return run(capacity, ops)[0];
}

export function lfu_order(capacity: number, ops: string[]): number[] {
  return run(capacity, ops)[1];
}
